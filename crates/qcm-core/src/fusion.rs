//! Copier, fusionner et diviser des bases. Les bases d'origine ne sont jamais modifiées :
//! chaque opération écrit un nouveau fichier.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OpenFlags};

use crate::base::{Base, FiltreQuestions};
use crate::modele::Question;
use crate::{Erreur, Resultat};

/// Paramètres repris de la première base qui les a, lors d'une fusion.
const PARAMETRES_REPRIS: [&str; 2] = ["pdf_en_tete", "titre_paquet"];

/// Une question écartée ou signalée lors d'une fusion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionSignalee {
    /// Nom du fichier de la base d'où elle vient.
    pub base: String,
    pub domaine: String,
    pub enonce: String,
}

/// Résultat d'une fusion.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RapportFusion {
    /// Questions copiées dans la nouvelle base.
    pub questions: usize,
    pub domaines: usize,
    /// Copies exactes d'une question déjà reprise (même domaine, même énoncé, mêmes
    /// propositions) : elles ne sont pas copiées une seconde fois.
    pub doublons: Vec<QuestionSignalee>,
    /// Même domaine et même énoncé qu'une question déjà reprise, mais propositions ou
    /// niveau différents : elles sont copiées, à vérifier.
    pub a_verifier: Vec<QuestionSignalee>,
}

/// Ce qu'on garde d'une base pour en faire une plus petite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    /// Domaines à garder ; vide : tous.
    pub domaines: Vec<i64>,
    pub niveau_min: u32,
    pub niveau_max: u32,
}

/// Une base produite par une division.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseProduite {
    pub domaine: String,
    pub chemin: PathBuf,
    pub questions: usize,
}

fn verifier_absent(chemin: &Path) -> Resultat<()> {
    if chemin.exists() {
        return Err(Erreur::FichierExiste(chemin.display().to_string()));
    }
    Ok(())
}

fn nom_fichier(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| chemin.display().to_string())
}

/// Texte comparé pour reconnaître un doublon : casse et espaces ignorés.
fn normaliser(texte: &str) -> String {
    texte
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn empreinte_contenu(q: &Question) -> String {
    let mut propositions: Vec<String> = q
        .reponses
        .iter()
        .map(|r| format!("{}|{}", r.correcte, normaliser(&r.texte)))
        .collect();
    propositions.sort();
    format!(
        "{}#{}#{}#{}",
        q.niveau,
        q.type_question.code(),
        propositions.join("\n"),
        q.signature_fichiers()
    )
}

/// Une copie d'une base, faite sans la modifier ni la verrouiller, et ouverte. La copie
/// temporaire est effacée à la fin.
struct CopieTemporaire {
    base: Option<Base>,
    chemin: PathBuf,
}

impl CopieTemporaire {
    fn de(source: &Path) -> Resultat<Self> {
        let chemin = std::env::temp_dir().join(format!(
            "qcm-copie-{}-{}.db",
            std::process::id(),
            rand::random::<u64>()
        ));
        let conn = Connection::open_with_flags(source, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.execute("VACUUM INTO ?1", [chemin.to_string_lossy()])?;
        drop(conn);
        // L'ouverture met à jour le schéma de la copie si la base d'origine est ancienne.
        let base = Base::ouvrir(&chemin)?;
        Ok(CopieTemporaire {
            base: Some(base),
            chemin,
        })
    }

    fn base(&mut self) -> &mut Base {
        self.base.as_mut().expect("copie ouverte")
    }
}

impl Drop for CopieTemporaire {
    fn drop(&mut self) {
        self.base = None;
        let _ = std::fs::remove_file(&self.chemin);
    }
}

impl Base {
    /// Écrit une copie complète et cohérente de la base dans un nouveau fichier.
    pub fn copier_vers(&self, destination: &Path) -> Resultat<()> {
        verifier_absent(destination)?;
        self.conn()
            .execute("VACUUM INTO ?1", [destination.to_string_lossy()])?;
        Ok(())
    }

    /// Crée une nouvelle base qui ne garde que les questions choisies. Les identifiants
    /// sont conservés : les copies d'examen et les PDF déjà produits restent corrigeables.
    pub fn extraire(&self, destination: &Path, selection: &Selection) -> Resultat<usize> {
        self.copier_vers(destination)?;
        let resultat = (|| {
            let nouvelle = Base::ouvrir(destination)?;
            let conn = nouvelle.conn();
            let tous = selection.domaines.is_empty();
            let gardes: Vec<i64> = selection.domaines.clone();
            let mut supprimer = Vec::new();
            for id in nouvelle.ids_questions(&FiltreQuestions::default())? {
                let (domaine, niveau): (i64, u32) = conn.query_row(
                    "SELECT domaine_id, niveau FROM question WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                let garde = (tous || gardes.contains(&domaine))
                    && (selection.niveau_min..=selection.niveau_max).contains(&niveau);
                if !garde {
                    supprimer.push(id);
                }
            }
            conn.execute_batch("BEGIN")?;
            nouvelle.retenir_dernier_id()?;
            for id in &supprimer {
                conn.execute("DELETE FROM question WHERE id = ?1", [id])?;
            }
            conn.execute(
                "DELETE FROM domaine WHERE id NOT IN (SELECT DISTINCT domaine_id FROM question)",
                [],
            )?;
            conn.execute_batch("COMMIT")?;
            conn.execute_batch("VACUUM")?;
            let restantes: i64 =
                conn.query_row("SELECT COUNT(*) FROM question", [], |r| r.get(0))?;
            Ok(restantes as usize)
        })();
        if resultat.is_err() {
            let _ = std::fs::remove_file(destination);
        }
        resultat
    }

    /// Une nouvelle base par domaine, dans `dossier`, nommée `<prefixe>-<domaine>.db`.
    /// Aucun fichier n'est écrit si l'un d'eux existe déjà.
    pub fn diviser_par_domaine(
        &self,
        dossier: &Path,
        prefixe: &str,
    ) -> Resultat<Vec<BaseProduite>> {
        let domaines = self.domaines()?;
        let cibles: Vec<(i64, String, PathBuf)> = domaines
            .into_iter()
            .map(|d| {
                let chemin = dossier.join(format!("{prefixe}-{}.db", nom_de_fichier_sur(&d.nom)));
                (d.id, d.nom, chemin)
            })
            .collect();
        for (_, _, chemin) in &cibles {
            verifier_absent(chemin)?;
        }
        let mut produites = Vec::new();
        for (id, nom, chemin) in cibles {
            let questions = self.extraire(
                &chemin,
                &Selection {
                    domaines: vec![id],
                    niveau_min: 1,
                    niveau_max: u32::MAX,
                },
            )?;
            produites.push(BaseProduite {
                domaine: nom,
                chemin,
                questions,
            });
        }
        Ok(produites)
    }
}

/// Nom de fichier sans caractère gênant sous Windows.
fn nom_de_fichier_sur(nom: &str) -> String {
    let propre: String = nom
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let propre = propre.trim_matches('_').to_owned();
    if propre.is_empty() {
        "domaine".to_owned()
    } else {
        propre
    }
}

/// Réunit plusieurs bases dans une nouvelle. Les domaines de même nom sont regroupés ; une
/// question identique à une question déjà reprise n'est pas copiée une seconde fois.
/// L'historique des paquets n'est pas repris : les copies d'examen d'un ancien paquet se
/// corrigent avec la base qui l'a exporté.
pub fn fusionner(sources: &[PathBuf], destination: &Path) -> Resultat<RapportFusion> {
    verifier_absent(destination)?;
    let resultat = (|| {
        let mut cible = Base::ouvrir(destination)?;
        let mut rapport = RapportFusion::default();
        // nom de domaine (minuscules) → identifiant dans la nouvelle base
        let mut domaines: HashMap<String, i64> = HashMap::new();
        // (domaine, énoncé normalisé) → empreintes du contenu déjà repris
        let mut vues: HashMap<(i64, String), Vec<String>> = HashMap::new();
        for source in sources {
            let mut copie = CopieTemporaire::de(source)?;
            let base = copie.base();
            let nom_base = nom_fichier(source);
            for cle in PARAMETRES_REPRIS {
                if cible.parametre(cle)?.is_none() {
                    if let Some(valeur) = base.parametre(cle)? {
                        cible.definir_parametre(cle, &valeur)?;
                    }
                }
            }
            let mut correspondance: BTreeMap<i64, (i64, String)> = BTreeMap::new();
            for d in base.domaines()? {
                let cle = d.nom.to_lowercase();
                let id = match domaines.get(&cle) {
                    Some(&id) => id,
                    None => {
                        let id = cible.creer_domaine(&d.nom, &d.description)?.id;
                        domaines.insert(cle, id);
                        id
                    }
                };
                correspondance.insert(d.id, (id, d.nom));
            }
            for mut q in base.questions(&FiltreQuestions::default())? {
                let (domaine, nom_domaine) = correspondance[&q.domaine_id].clone();
                let signalee = QuestionSignalee {
                    base: nom_base.clone(),
                    domaine: nom_domaine,
                    enonce: q.enonce.clone(),
                };
                let contenu = empreinte_contenu(&q);
                let deja = vues.entry((domaine, normaliser(&q.enonce))).or_default();
                if deja.contains(&contenu) {
                    rapport.doublons.push(signalee);
                    continue;
                }
                if !deja.is_empty() {
                    rapport.a_verifier.push(signalee);
                }
                deja.push(contenu);
                q.id = None;
                for m in q
                    .medias
                    .iter_mut()
                    .chain(q.reponses.iter_mut().flat_map(|r| &mut r.medias))
                {
                    m.donnees = Some(base.contenu_media(m.id.unwrap_or_default())?);
                }
                q.domaine_id = domaine;
                cible.creer_question(&q)?;
                rapport.questions += 1;
            }
        }
        rapport.domaines = domaines.len();
        Ok(rapport)
    })();
    if resultat.is_err() {
        let _ = std::fs::remove_file(destination);
    }
    resultat
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Reponse, TypeQuestion};

    fn question(domaine: i64, niveau: u32, enonce: &str, bonne: &str) -> Question {
        Question::nouvelle(
            domaine,
            niveau,
            TypeQuestion::Unique,
            enonce,
            vec![Reponse::texte(bonne, true), Reponse::texte("faux", false)],
        )
    }

    fn dossier() -> PathBuf {
        let d = std::env::temp_dir().join(format!("qcm-fusion-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn fusion_de_deux_bases() {
        let d = dossier();
        let (a, b) = (d.join("a.db"), d.join("b.db"));
        {
            let mut base = Base::ouvrir(&a).unwrap();
            let s = base.creer_domaine("Sécurité", "").unwrap().id;
            base.creer_question(&question(s, 1, "Port HTTPS ?", "443"))
                .unwrap();
            base.creer_question(&question(s, 2, "MFA ?", "Multi-facteur"))
                .unwrap();
            base.definir_parametre("pdf_en_tete", "{}").unwrap();
        }
        {
            let mut base = Base::ouvrir(&b).unwrap();
            let s = base.creer_domaine("sécurité", "").unwrap().id;
            let r = base.creer_domaine("Réseaux", "").unwrap().id;
            // Doublon exact (espaces et casse différents).
            base.creer_question(&question(s, 1, "port  https ?", "443"))
                .unwrap();
            // Même énoncé, autre réponse : copiée mais signalée.
            base.creer_question(&question(s, 2, "MFA ?", "Authentification forte"))
                .unwrap();
            base.creer_question(&question(r, 1, "Masque /24 ?", "255.255.255.0"))
                .unwrap();
        }
        let avant = std::fs::read(&a).unwrap();
        let sortie = d.join("fusion.db");
        let rapport = fusionner(&[a.clone(), b.clone()], &sortie).unwrap();
        assert_eq!(rapport.questions, 4);
        assert_eq!(rapport.domaines, 2);
        assert_eq!(rapport.doublons.len(), 1);
        assert_eq!(rapport.doublons[0].base, "b.db");
        assert_eq!(rapport.a_verifier.len(), 1);
        assert_eq!(rapport.a_verifier[0].enonce, "MFA ?");
        assert_eq!(std::fs::read(&a).unwrap(), avant, "base d'origine intacte");

        let base = Base::ouvrir(&sortie).unwrap();
        assert_eq!(base.domaines().unwrap().len(), 2);
        assert_eq!(
            base.parametre("pdf_en_tete").unwrap().as_deref(),
            Some("{}")
        );
        assert!(matches!(
            fusionner(&[a], &sortie),
            Err(Erreur::FichierExiste(_))
        ));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn extraction_et_division() {
        let d = dossier();
        let source = d.join("source.db");
        let mut base = Base::ouvrir(&source).unwrap();
        let s = base.creer_domaine("Sécurité", "").unwrap().id;
        let r = base.creer_domaine("Réseaux / IP", "").unwrap().id;
        for niveau in 1..=3 {
            base.creer_question(&question(s, niveau, &format!("S{niveau}"), "oui"))
                .unwrap();
            base.creer_question(&question(r, niveau, &format!("R{niveau}"), "oui"))
                .unwrap();
        }
        let extrait = d.join("niveaux-1-2.db");
        let n = base
            .extraire(
                &extrait,
                &Selection {
                    domaines: vec![s],
                    niveau_min: 1,
                    niveau_max: 2,
                },
            )
            .unwrap();
        assert_eq!(n, 2);
        let e = Base::ouvrir(&extrait).unwrap();
        assert_eq!(e.domaines().unwrap().len(), 1);
        assert_eq!(
            base.ids_questions(&FiltreQuestions::default())
                .unwrap()
                .len(),
            6
        );

        let produites = base.diviser_par_domaine(&d, "banque").unwrap();
        assert_eq!(produites.len(), 2);
        assert!(produites
            .iter()
            .any(|p| p.chemin.ends_with("banque-Réseaux___IP.db") && p.questions == 3));
        // Une seconde division n'écrase rien.
        assert!(matches!(
            base.diviser_par_domaine(&d, "banque"),
            Err(Erreur::FichierExiste(_))
        ));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn la_fusion_garde_les_sons_et_distingue_les_questions_par_leurs_sons() {
        use crate::{FormatMedia, Media};
        let d = dossier();
        let mut sources = Vec::new();
        for (fichier, contenus) in [("a.db", vec!["un"]), ("b.db", vec!["un", "deux"])] {
            let chemin = d.join(fichier);
            let mut base = Base::ouvrir(&chemin).unwrap();
            let s = base.creer_domaine("Langues", "").unwrap().id;
            for c in contenus {
                let mut q = question(s, 1, "Que dit cette personne ?", "Bonjour");
                q.medias.push(Media::nouveau(
                    format!("{c}.mp3"),
                    FormatMedia::Mp3,
                    format!("ID3{c}").into_bytes(),
                ));
                base.creer_question(&q).unwrap();
            }
            sources.push(chemin);
        }
        let sortie = d.join("fusion.db");
        let rapport = fusionner(&sources, &sortie).unwrap();
        assert_eq!((rapport.questions, rapport.doublons.len()), (2, 1));
        let base = Base::ouvrir(&sortie).unwrap();
        let contenus: Vec<_> = base
            .questions(&FiltreQuestions::default())
            .unwrap()
            .iter()
            .map(|q| base.contenu_media(q.medias[0].id.unwrap()).unwrap())
            .collect();
        assert_eq!(contenus, [b"ID3un".to_vec(), b"ID3deux".to_vec()]);
        let _ = std::fs::remove_dir_all(d);
    }
}
