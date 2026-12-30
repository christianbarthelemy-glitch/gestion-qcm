//! Plusieurs bases ouvertes en même temps.
//!
//! Chaque base reçoit un numéro (`uid`), tiré au hasard à sa première ouverture et retenu
//! dans la base elle-même. L'interface ne voit que des identifiants « globaux » :
//! `uid << 32 | identifiant dans la base`. Ils restent valables d'une session à l'autre,
//! ce qui permet de corriger un sujet PDF imprimé plus tôt.
//!
//! Les domaines de même nom (sans tenir compte des majuscules) ne font qu'un : leur
//! identifiant global est celui du premier rencontré, dans l'ordre des bases ouvertes.
//!
//! Une base est la « base de travail » : les nouveaux domaines et, par défaut, les nouvelles
//! questions y sont créés ; l'historique des paquets, le titre des paquets et l'en-tête des
//! PDF y sont retenus.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use qcm_core::{Base, CritereSerie, Domaine, FiltreQuestions, Question};
use rand::seq::SliceRandom;
use rand::Rng;

use crate::dto::ErreurApi;
use crate::Reponse;

/// Paramètre de la base qui retient son numéro.
const PARAMETRE_UID: &str = "uid_base";
/// Les numéros tiennent sur 20 bits : un identifiant global reste un entier exact en
/// JavaScript (53 bits).
const UID_MAX: i64 = 1 << 20;

pub fn global(uid: i64, local: i64) -> i64 {
    (uid << 32) | local
}

pub fn decoder(id: i64) -> (i64, i64) {
    (id >> 32, id & 0xFFFF_FFFF)
}

pub struct BaseOuverte {
    pub chemin: PathBuf,
    pub uid: i64,
    pub base: Base,
}

/// Un domaine tel que l'interface le voit : la réunion des domaines de même nom.
#[derive(Debug, Clone)]
pub struct DomaineUnifie {
    pub id: i64,
    pub nom: String,
    pub description: String,
    /// (rang de la base, identifiant du domaine dans cette base)
    pub membres: Vec<(usize, i64)>,
}

#[derive(Default)]
pub struct Bases {
    pub ouvertes: Vec<BaseOuverte>,
    /// Rang de la base de travail dans `ouvertes`.
    pub travail: usize,
}

fn erreur(message: impl Into<String>) -> ErreurApi {
    ErreurApi::simple(message)
}

/// Énoncé comparé sans tenir compte des blancs ni des majuscules.
fn normaliser(enonce: &str) -> String {
    enonce
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn cle(nom: &str) -> String {
    nom.trim().to_lowercase()
}

impl Bases {
    pub fn rang_de(&self, chemin: &Path) -> Option<usize> {
        self.ouvertes.iter().position(|o| o.chemin == chemin)
    }

    pub fn rang_uid(&self, uid: i64) -> Option<usize> {
        self.ouvertes.iter().position(|o| o.uid == uid)
    }

    /// Ajoute une base déjà ouverte et en fait la base de travail. Si son numéro est déjà
    /// pris par une autre base ouverte (copie d'un même fichier), elle en reçoit un nouveau.
    pub fn ajouter(&mut self, chemin: PathBuf, base: Base) -> Reponse<usize> {
        if let Some(rang) = self.rang_de(&chemin) {
            self.travail = rang;
            return Ok(rang);
        }
        let mut uid = base
            .parametre(PARAMETRE_UID)?
            .and_then(|t| t.parse::<i64>().ok())
            .filter(|u| (1..UID_MAX).contains(u));
        if uid.is_none_or_pris(self) {
            let mut rng = rand::rng();
            let nouveau = loop {
                let u = rng.random_range(1..UID_MAX);
                if self.rang_uid(u).is_none() {
                    break u;
                }
            };
            base.definir_parametre(PARAMETRE_UID, &nouveau.to_string())?;
            uid = Some(nouveau);
        }
        self.ouvertes.push(BaseOuverte {
            chemin,
            uid: uid.unwrap_or(1),
            base,
        });
        self.travail = self.ouvertes.len() - 1;
        Ok(self.travail)
    }

    pub fn fermer(&mut self, uid: i64) -> Reponse<()> {
        let rang = self
            .rang_uid(uid)
            .ok_or_else(|| erreur("Cette base n'est pas ouverte."))?;
        self.ouvertes.remove(rang);
        if self.travail >= rang && self.travail > 0 {
            self.travail -= 1;
        }
        Ok(())
    }

    pub fn travail(&self) -> Reponse<&BaseOuverte> {
        self.ouvertes
            .get(self.travail)
            .ok_or_else(|| erreur("Aucune base n'est ouverte."))
    }

    pub fn travail_mut(&mut self) -> Reponse<&mut BaseOuverte> {
        self.ouvertes
            .get_mut(self.travail)
            .ok_or_else(|| erreur("Aucune base n'est ouverte."))
    }

    /// La base d'un identifiant global. Le numéro 0 désigne la base de travail : ce sont les
    /// identifiants des sujets PDF produits avant l'ouverture de plusieurs bases.
    pub fn rang_id(&self, id: i64) -> Reponse<(usize, i64)> {
        let (uid, local) = decoder(id);
        if uid == 0 {
            self.travail()?;
            return Ok((self.travail, local));
        }
        self.rang_uid(uid)
            .map(|r| (r, local))
            .ok_or_else(|| erreur("La base de cette question n'est pas ouverte."))
    }

    // ------------------------------------------------------------------ domaines

    pub fn domaines(&self) -> Reponse<Vec<DomaineUnifie>> {
        let mut par_nom: BTreeMap<String, DomaineUnifie> = BTreeMap::new();
        for (rang, o) in self.ouvertes.iter().enumerate() {
            for d in o.base.domaines()? {
                par_nom
                    .entry(cle(&d.nom))
                    .or_insert_with(|| DomaineUnifie {
                        id: global(o.uid, d.id),
                        nom: d.nom.clone(),
                        description: d.description.clone(),
                        membres: Vec::new(),
                    })
                    .membres
                    .push((rang, d.id));
            }
        }
        Ok(par_nom.into_values().collect())
    }

    /// Correspondance (rang de la base, domaine local) → identifiant global unifié.
    pub fn carte_domaines(&self) -> Reponse<HashMap<(usize, i64), i64>> {
        Ok(self
            .domaines()?
            .into_iter()
            .flat_map(|d| d.membres.into_iter().map(move |m| (m, d.id)))
            .collect())
    }

    pub fn domaine(&self, id: i64) -> Reponse<DomaineUnifie> {
        let (rang, local) = self.rang_id(id)?;
        let nom = self.ouvertes[rang].base.domaine(local)?.nom;
        self.domaines()?
            .into_iter()
            .find(|d| cle(&d.nom) == cle(&nom))
            .ok_or_else(|| erreur("Domaine introuvable."))
    }

    /// Identifiant, dans la base `rang`, du domaine de ce nom ; il y est créé s'il manque.
    pub fn domaine_local(&self, rang: usize, d: &DomaineUnifie) -> Reponse<i64> {
        if let Some((_, local)) = d.membres.iter().find(|(r, _)| *r == rang) {
            return Ok(*local);
        }
        let base = &self.ouvertes[rang].base;
        Ok(base.creer_domaine(&d.nom, &d.description)?.id)
    }

    // ----------------------------------------------------------------- questions

    /// Remplace les identifiants d'une question lue dans la base `rang` par les identifiants
    /// globaux.
    pub fn globaliser(&self, rang: usize, q: &mut Question, carte: &HashMap<(usize, i64), i64>) {
        let uid = self.ouvertes[rang].uid;
        q.id = q.id.map(|id| global(uid, id));
        q.domaine_id = carte
            .get(&(rang, q.domaine_id))
            .copied()
            .unwrap_or_else(|| global(uid, q.domaine_id));
        for r in &mut q.reponses {
            r.id = r.id.map(|id| global(uid, id));
        }
        for m in q
            .medias
            .iter_mut()
            .chain(q.reponses.iter_mut().flat_map(|r| &mut r.medias))
        {
            m.id = m.id.map(|id| global(uid, id));
        }
    }

    /// Contenu d'un son ou d'une vidéo, d'après son identifiant global.
    pub fn contenu_media(&self, id: i64) -> Reponse<Vec<u8>> {
        let (rang, local) = self.rang_id(id)?;
        Ok(self.ouvertes[rang].base.contenu_media(local)?)
    }

    pub fn question(&self, id: i64) -> Reponse<Question> {
        let (rang, local) = self.rang_id(id)?;
        let mut q = self.ouvertes[rang].base.question(local)?;
        self.globaliser(rang, &mut q, &self.carte_domaines()?);
        Ok(q)
    }

    /// Change le domaine et/ou le niveau de plusieurs questions, chacune dans sa base. Le
    /// domaine est créé dans les bases qui ne l'ont pas encore.
    pub fn classer_questions(
        &mut self,
        ids: &[i64],
        domaine_id: Option<i64>,
        niveau: Option<u32>,
    ) -> Reponse<()> {
        let domaine = domaine_id.map(|id| self.domaine(id)).transpose()?;
        let mut par_base: BTreeMap<usize, Vec<i64>> = BTreeMap::new();
        for &id in ids {
            let (rang, local) = self.rang_id(id)?;
            par_base.entry(rang).or_default().push(local);
        }
        for (rang, locaux) in par_base {
            let local = domaine
                .as_ref()
                .map(|d| self.domaine_local(rang, d))
                .transpose()?;
            self.ouvertes[rang]
                .base
                .classer_questions(&locaux, local, niveau)?;
        }
        Ok(())
    }

    /// Questions actives parmi celles qui sont choisies (`None` : toutes), dans toutes les
    /// bases. Une question présente dans plusieurs bases (même domaine, même énoncé, mêmes
    /// fichiers joints) n'est prise qu'une fois.
    pub fn questions_actives(&self, choisies: Option<&HashSet<i64>>) -> Reponse<Vec<Question>> {
        let carte = self.carte_domaines()?;
        let mut vues = HashSet::new();
        let mut toutes = Vec::new();
        for (rang, o) in self.ouvertes.iter().enumerate() {
            for local in o.base.ids_questions(&FiltreQuestions {
                actives_seulement: true,
                ..FiltreQuestions::default()
            })? {
                if choisies.is_some_and(|c| !c.contains(&global(o.uid, local))) {
                    continue;
                }
                let mut q = o.base.question(local)?;
                self.globaliser(rang, &mut q, &carte);
                let cle_question = (q.domaine_id, normaliser(&q.enonce), q.signature_fichiers());
                if vues.insert(cle_question) {
                    toutes.push(q);
                }
            }
        }
        Ok(toutes)
    }

    /// Identifiants globaux des questions qu'un tirage peut donner. Une question présente
    /// dans plusieurs bases (même énoncé, au blanc et aux majuscules près, et mêmes fichiers
    /// joints) ne compte qu'une
    /// fois : celle de la première base ouverte.
    fn candidates(&self, critere: &CritereSerie) -> Reponse<Vec<i64>> {
        let domaine = self.domaine(critere.domaine_id)?;
        let mut vus = HashSet::new();
        let mut ids = Vec::new();
        let mut membres = domaine.membres.clone();
        membres.sort_unstable();
        for (rang, local) in membres {
            let o = &self.ouvertes[rang];
            let mut fichiers = o.base.signatures_fichiers()?;
            for r in o.base.resumes(&FiltreQuestions {
                domaine_id: Some(local),
                niveau_min: Some(critere.niveau_min),
                niveau_max: Some(critere.niveau_max),
                actives_seulement: true,
                type_question: None,
            })? {
                if critere.type_question.is_some_and(|t| t != r.type_question) {
                    continue;
                }
                if vus.insert((normaliser(&r.enonce), fichiers.remove(&r.id))) {
                    ids.push(global(o.uid, r.id));
                }
            }
        }
        Ok(ids)
    }

    pub fn compter_disponibles(&self, critere: &CritereSerie) -> Reponse<usize> {
        Ok(self.candidates(critere)?.len())
    }

    /// Tire une série parmi les questions de toutes les bases ouvertes, propositions mélangées.
    pub fn tirer_serie<R: Rng + ?Sized>(
        &self,
        critere: &CritereSerie,
        rng: &mut R,
    ) -> Reponse<Vec<Question>> {
        critere.verifier().map_err(qcm_core::Erreur::from)?;
        let ids = qcm_core::tirer(&self.candidates(critere)?, critere.nombre, rng)
            .map_err(qcm_core::Erreur::from)?;
        ids.into_iter()
            .map(|id| {
                let mut q = self.question(id)?;
                q.reponses.shuffle(rng);
                Ok(q)
            })
            .collect()
    }

    /// Domaines unifiés, au format du cœur (pour l'export des paquets).
    pub fn domaines_coeur(&self) -> Reponse<Vec<Domaine>> {
        Ok(self
            .domaines()?
            .into_iter()
            .map(|d| Domaine {
                id: d.id,
                nom: d.nom,
                description: d.description,
            })
            .collect())
    }
}

/// `Option<i64>` : absent, ou déjà utilisé par une base ouverte.
trait UidPris {
    fn is_none_or_pris(&self, bases: &Bases) -> bool;
}

impl UidPris for Option<i64> {
    fn is_none_or_pris(&self, bases: &Bases) -> bool {
        match self {
            None => true,
            Some(u) => bases.rang_uid(*u).is_some(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qcm_core::{Reponse as Prop, TypeQuestion};

    fn base_avec(domaine: &str, enonces: &[&str]) -> Base {
        let mut b = Base::en_memoire().unwrap();
        let d = b.creer_domaine(domaine, "").unwrap();
        for e in enonces {
            b.creer_question(&Question::nouvelle(
                d.id,
                1,
                TypeQuestion::Unique,
                *e,
                vec![Prop::texte("oui", true), Prop::texte("non", false)],
            ))
            .unwrap();
        }
        b
    }

    #[test]
    fn identifiants_globaux() {
        let id = global(123_456, 42);
        assert_eq!(decoder(id), (123_456, 42));
        assert!(global(UID_MAX - 1, u32::MAX as i64) < (1_i64 << 53));
    }

    #[test]
    fn domaines_de_meme_nom_reunis_et_tirage_sur_toutes_les_bases() {
        let mut bases = Bases::default();
        bases
            .ajouter("/a.db".into(), base_avec("Calc", &["A1", "A2"]))
            .unwrap();
        bases
            .ajouter(
                "/b.db".into(),
                base_avec("calc", &["B1", "B2", "B3", " a1 "]),
            )
            .unwrap();
        assert_ne!(bases.ouvertes[0].uid, bases.ouvertes[1].uid);
        let domaines = bases.domaines().unwrap();
        assert_eq!(domaines.len(), 1);
        assert_eq!(domaines[0].membres.len(), 2);
        let critere = CritereSerie {
            domaine_id: domaines[0].id,
            niveau_min: 1,
            niveau_max: 1,
            nombre: 5,
            type_question: None,
        };
        // « a1 » est la même question que « A1 » : elle ne compte qu'une fois.
        assert_eq!(bases.compter_disponibles(&critere).unwrap(), 5);
        let serie = bases.tirer_serie(&critere, &mut rand::rng()).unwrap();
        assert_eq!(serie.len(), 5);
        for q in &serie {
            assert_eq!(q.domaine_id, domaines[0].id);
            let relue = bases.question(q.id.unwrap()).unwrap();
            assert_eq!(relue.enonce, q.enonce);
        }
    }

    #[test]
    fn paquet_avec_les_questions_de_deux_bases() {
        use qcm_core::{ModeCorrection, Reglages};
        use qcm_paquet::{exporter, OptionsExport, PaquetOuvert, TypePaquet};
        let mut bases = Bases::default();
        bases
            .ajouter("/a.db".into(), base_avec("Calc", &["A1", "A2"]))
            .unwrap();
        bases
            .ajouter("/b.db".into(), base_avec("CALC", &["B1", "a2"]))
            .unwrap();
        let options = OptionsExport {
            type_paquet: TypePaquet::Entrainement,
            version: 1,
            titre: "Essai".into(),
            cree_le: "2026-12-22 18:00".into(),
            reglages: Reglages {
                mode: ModeCorrection::AlaFin,
                duree: None,
                afficher_corrige: true,
            },
            type_questions: None,
        };
        let export = exporter(
            &bases.questions_actives(None).unwrap(),
            &bases.domaines_coeur().unwrap(),
            &options,
            "motdepasse",
        )
        .unwrap();
        let paquet = PaquetOuvert::ouvrir(&export.fichier, "motdepasse").unwrap();
        assert_eq!(paquet.domaines().len(), 1);
        assert_eq!(paquet.nombre_questions(), 3);
        let d = paquet.domaines()[0].id;
        assert_eq!(paquet.disponibles(d, 1, 1, None).len(), 3);
    }

    #[test]
    fn classer_des_questions_de_deux_bases() {
        let mut bases = Bases::default();
        bases
            .ajouter("/a.db".into(), base_avec("Calc", &["A1", "A2"]))
            .unwrap();
        bases
            .ajouter("/b.db".into(), base_avec("Writer", &["B1"]))
            .unwrap();
        let ids: Vec<i64> = bases
            .questions_actives(None)
            .unwrap()
            .iter()
            .map(|q| q.id.unwrap())
            .collect();
        let writer = bases.domaines().unwrap()[1].id;
        // « Writer » n'existe que dans la seconde base : il est créé dans la première.
        bases
            .classer_questions(&[ids[0], ids[2]], Some(writer), Some(2))
            .unwrap();
        let domaines = bases.domaines().unwrap();
        assert_eq!(domaines.len(), 2);
        assert_eq!(domaines[1].membres.len(), 2);
        let lues: Vec<(i64, u32)> = ids
            .iter()
            .map(|id| bases.question(*id).unwrap())
            .map(|q| (q.domaine_id, q.niveau))
            .collect();
        let (calc, writer) = (domaines[0].id, domaines[1].id);
        assert_eq!(lues, [(writer, 2), (calc, 1), (writer, 2)]);
    }

    #[test]
    fn seules_les_questions_choisies_sont_exportees() {
        let mut bases = Bases::default();
        bases
            .ajouter("/a.db".into(), base_avec("Calc", &["A1", "A2"]))
            .unwrap();
        bases
            .ajouter("/b.db".into(), base_avec("Calc", &["a2", "B1"]))
            .unwrap();
        let (a, b) = (bases.ouvertes[0].uid, bases.ouvertes[1].uid);
        let enonces = |ids: &[i64]| -> Vec<String> {
            let choisies = ids.iter().copied().collect();
            let questions = bases.questions_actives(Some(&choisies)).unwrap();
            questions.into_iter().map(|q| q.enonce).collect()
        };
        assert_eq!(enonces(&[global(a, 1), global(b, 2)]), ["A1", "B1"]);
        // Choisie dans la seconde base seulement, la question en double en vient.
        assert_eq!(enonces(&[global(b, 1)]), ["a2"]);
        assert_eq!(enonces(&[global(a, 2), global(b, 1)]), ["A2"]);
        assert!(enonces(&[]).is_empty());
    }

    #[test]
    fn meme_enonce_mais_autre_son() {
        use qcm_core::{FormatMedia, Media};
        let mut base = base_avec("Langues", &[]);
        for contenu in ["ID3un", "ID3deux", "ID3un"] {
            let mut q = Question::nouvelle(
                1,
                1,
                TypeQuestion::Unique,
                "Que dit cette personne ?",
                vec![Prop::texte("oui", true), Prop::texte("non", false)],
            );
            q.medias
                .push(Media::nouveau("son.mp3", FormatMedia::Mp3, contenu.into()));
            base.creer_question(&q).unwrap();
        }
        let mut bases = Bases::default();
        bases.ajouter("/a.db".into(), base).unwrap();
        let questions = bases.questions_actives(None).unwrap();
        assert_eq!(questions.len(), 2);
        let son = questions[1].medias[0].id.unwrap();
        assert_eq!(bases.contenu_media(son).unwrap(), b"ID3deux");
        let critere = CritereSerie {
            domaine_id: questions[0].domaine_id,
            niveau_min: 1,
            niveau_max: 1,
            nombre: 2,
            type_question: None,
        };
        assert_eq!(bases.compter_disponibles(&critere).unwrap(), 2);
    }

    #[test]
    fn meme_numero_pour_deux_copies() {
        let mut bases = Bases::default();
        let b1 = base_avec("D", &["Q"]);
        b1.definir_parametre(PARAMETRE_UID, "77").unwrap();
        let b2 = base_avec("D", &["Q"]);
        b2.definir_parametre(PARAMETRE_UID, "77").unwrap();
        bases.ajouter("/1.db".into(), b1).unwrap();
        bases.ajouter("/2.db".into(), b2).unwrap();
        assert_eq!(bases.ouvertes[0].uid, 77);
        assert_ne!(bases.ouvertes[1].uid, 77);
    }

    #[test]
    fn fermer_garde_une_base_de_travail() {
        let mut bases = Bases::default();
        bases.ajouter("/a.db".into(), base_avec("D", &[])).unwrap();
        bases.ajouter("/b.db".into(), base_avec("D", &[])).unwrap();
        assert_eq!(bases.travail, 1);
        let uid = bases.ouvertes[1].uid;
        bases.fermer(uid).unwrap();
        assert_eq!(bases.travail, 0);
        assert_eq!(bases.travail().unwrap().chemin, PathBuf::from("/a.db"));
    }
}
