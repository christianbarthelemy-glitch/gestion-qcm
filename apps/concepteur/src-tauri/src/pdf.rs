//! Sujets PDF à remplir, corrigés, et correction des PDF rendus par les candidats.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use qcm_core::{CritereSerie, Image, Media, Question};
use qcm_interface::{CritereDto, ErreurApi, ImageDto, TypeDto};
use qcm_pdf::{corrige, lire_copie, sujet, CopiePdf, EnTete};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};

use crate::bases::{decoder, global, Bases};
use crate::fichiers::lire_choisi;
use crate::{Etat, Reponse};

const PARAMETRE_EN_TETE: &str = "pdf_en_tete";

fn pdf<T>(r: Result<T, qcm_pdf::ErreurPdf>) -> Reponse<T> {
    r.map_err(|e| ErreurApi::simple(e.to_string()))
}

/// En-tête des sujets, retenu dans la base.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EnTeteDto {
    organisme: String,
    titre: String,
    consignes: String,
    logo: Option<ImageDto>,
}

impl EnTeteDto {
    fn vers_en_tete(&self) -> Reponse<EnTete> {
        Ok(EnTete {
            organisme: self.organisme.clone(),
            titre: self.titre.clone(),
            consignes: self.consignes.clone(),
            logo: self.logo.clone().map(Image::try_from).transpose()?,
        })
    }
}

#[tauri::command]
pub fn en_tete_pdf(etat: State<'_, Etat>) -> Reponse<EnTeteDto> {
    let texte = etat.avec_base(|b| b.parametre(PARAMETRE_EN_TETE))?;
    Ok(texte
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default())
}

/// Enregistre l'en-tête des sujets (fenêtre Réglages).
#[tauri::command]
pub fn enregistrer_en_tete_pdf(etat: State<'_, Etat>, en_tete: EnTeteDto) -> Reponse<()> {
    en_tete.vers_en_tete()?;
    let texte = serde_json::to_string(&en_tete).unwrap_or_default();
    etat.avec_base(|b| b.definir_parametre(PARAMETRE_EN_TETE, &texte))
}

#[derive(Serialize)]
pub struct PdfProduits {
    sujet: String,
    corrige: String,
    questions: usize,
}

/// Le corrigé s'enregistre à côté du sujet : `sujet.pdf` → `sujet-corrige.pdf`.
fn chemin_corrige(sujet: &Path) -> PathBuf {
    let base = sujet
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "sujet".into());
    sujet.with_file_name(format!("{base}-corrige.pdf"))
}

/// Une question tirée pour un sujet, telle que la liste à réordonner l'affiche.
#[derive(Serialize)]
pub struct QuestionTiree {
    id: i64,
    enonce: String,
    niveau: u32,
    type_question: TypeDto,
    base: String,
    /// La question a un son ou une vidéo, que le PDF ne contiendra pas.
    medias: bool,
}

/// Tire les questions d'un sujet, dans toutes les bases ouvertes. Le concepteur peut ensuite
/// les réordonner avant de créer le PDF.
#[tauri::command]
pub fn tirer_pdf(etat: State<'_, Etat>, critere: CritereDto) -> Reponse<Vec<QuestionTiree>> {
    let critere = CritereSerie::from(critere);
    etat.avec_bases(|b| {
        b.tirer_serie(&critere, &mut rand::rng())?
            .into_iter()
            .map(|q| {
                let id = q.id.unwrap_or_default();
                let (rang, _) = b.rang_id(id)?;
                Ok(QuestionTiree {
                    medias: !q.medias.is_empty() || q.reponses.iter().any(|r| !r.medias.is_empty()),
                    id,
                    enonce: q.enonce,
                    niveau: q.niveau,
                    type_question: q.type_question.into(),
                    base: b.ouvertes[rang]
                        .chemin
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                })
            })
            .collect()
    })
}

/// « son », « vidéo » ou les deux, pour remplacer sur le papier ce qui ne s'imprime pas.
fn mention(medias: &[Media]) -> Option<&'static str> {
    let videos = medias.iter().filter(|m| m.format.est_video()).count();
    match (medias.len() - videos, videos) {
        (0, 0) => None,
        (_, 0) => Some("son à écouter"),
        (0, _) => Some("vidéo à regarder"),
        _ => Some("son et vidéo à suivre"),
    }
}

/// Signale les sons et les vidéos dans le sujet : le formateur les passe à part.
fn signaler_medias(q: &mut Question) {
    if let Some(m) = mention(&q.medias) {
        q.enonce = format!("{}\n\n[{m}]", q.enonce).trim_start().to_owned();
    }
    for r in &mut q.reponses {
        if let Some(m) = mention(&r.medias) {
            r.texte = format!("{}\n\n[{m}]", r.texte).trim_start().to_owned();
        }
    }
}

/// Écrit le sujet à remplir et son corrigé, avec les questions dans l'ordre donné et
/// l'en-tête des Réglages. Les propositions de chaque question sont mélangées.
#[tauri::command]
pub fn generer_pdf(
    etat: State<'_, Etat>,
    questions: Vec<i64>,
    chemin: String,
) -> Reponse<PdfProduits> {
    if questions.is_empty() {
        return Err(ErreurApi::simple("Le sujet ne contient aucune question."));
    }
    let entete = en_tete_pdf(etat.clone())?.vers_en_tete()?;
    let mut rng = rand::rng();
    let questions = etat.avec_bases(|b| {
        questions
            .iter()
            .map(|id| {
                let mut q = b.question(*id)?;
                signaler_medias(&mut q);
                q.reponses.shuffle(&mut rng);
                Ok(q)
            })
            .collect::<Reponse<Vec<_>>>()
    })?;
    let sujet_pdf = pdf(sujet(&entete, &questions))?;
    let corrige_pdf = pdf(corrige(&entete, &questions))?;
    let chemin = PathBuf::from(chemin);
    let chemin_corrige = chemin_corrige(&chemin);
    for (fichier, octets) in [(&chemin, sujet_pdf), (&chemin_corrige, corrige_pdf)] {
        fs::write(fichier, octets).map_err(|e| {
            ErreurApi::simple(format!("Impossible d'écrire {} : {e}", fichier.display()))
        })?;
    }
    Ok(PdfProduits {
        sujet: chemin.display().to_string(),
        corrige: chemin_corrige.display().to_string(),
        questions: questions.len(),
    })
}

#[derive(Serialize, Default)]
pub struct PdfCorrige {
    fichier: String,
    erreur: Option<String>,
    nom: String,
    prenom: String,
    date: String,
    justes: usize,
    total: usize,
    /// Numéros des questions modifiées ou supprimées depuis l'impression du sujet.
    modifiees: Vec<usize>,
}

fn corriger_un(etat: &Etat, octets: &[u8]) -> Reponse<PdfCorrige> {
    etat.avec_bases(|b| corriger_copie(b, pdf(lire_copie(octets))?))
}

fn corriger_copie(bases: &Bases, copie: CopiePdf) -> Reponse<PdfCorrige> {
    let mut resultat = PdfCorrige {
        nom: copie.nom,
        prenom: copie.prenom,
        date: copie.date,
        total: copie.reponses.len(),
        ..PdfCorrige::default()
    };
    // Les sujets produits avant l'ouverture de plusieurs bases portent les identifiants de
    // la base de travail ; on les traduit en identifiants globaux.
    let uid_travail = bases.travail().map(|o| o.uid).unwrap_or(0);
    for r in &copie.reponses {
        let ancien = decoder(r.question_id).0 == 0;
        let question = bases.question(r.question_id).ok();
        let choix_globaux: Vec<i64> = if ancien {
            r.choix.iter().map(|c| global(uid_travail, *c)).collect()
        } else {
            r.choix.clone()
        };
        let Some(question) = question else {
            resultat.modifiees.push(r.numero);
            continue;
        };
        let connues: BTreeSet<i64> = question.reponses.iter().filter_map(|p| p.id).collect();
        if choix_globaux.iter().any(|c| !connues.contains(c)) {
            resultat.modifiees.push(r.numero);
            continue;
        }
        let bonnes: Vec<i64> = question
            .reponses
            .iter()
            .filter(|p| p.correcte)
            .filter_map(|p| p.id)
            .collect();
        let mut choix = choix_globaux;
        choix.sort_unstable();
        let mut bonnes = bonnes;
        bonnes.sort_unstable();
        if choix == bonnes {
            resultat.justes += 1;
        }
    }
    Ok(resultat)
}

/// Corrige des sujets PDF remplis par les candidats.
#[tauri::command(async)]
pub fn corriger_pdf(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemins: Vec<String>,
) -> Vec<PdfCorrige> {
    chemins
        .into_iter()
        .map(|chemin| {
            let (fichier, octets) = lire_choisi(&app, &chemin);
            let resultat = octets
                .map_err(|e| ErreurApi::simple(format!("Impossible de lire le fichier : {e}")))
                .and_then(|o| corriger_un(&etat, &o));
            match resultat {
                Ok(r) => PdfCorrige { fichier, ..r },
                Err(e) => PdfCorrige {
                    fichier,
                    erreur: Some(e.message),
                    ..PdfCorrige::default()
                },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corrige_a_cote_du_sujet() {
        assert_eq!(
            chemin_corrige(Path::new("/tmp/serie.pdf")),
            PathBuf::from("/tmp/serie-corrige.pdf")
        );
    }

    #[test]
    fn les_medias_sont_signales_sur_le_papier() {
        use qcm_core::{FormatMedia, Reponse as Prop, TypeQuestion};
        let mut q = Question::nouvelle(
            1,
            1,
            TypeQuestion::Unique,
            "Que dit-il ?",
            vec![Prop::texte("", true), Prop::texte("non", false)],
        );
        q.medias
            .push(Media::nouveau("a.mp3", FormatMedia::Mp3, vec![]));
        q.reponses[0]
            .medias
            .push(Media::nouveau("b.mp4", FormatMedia::Mp4, vec![]));
        signaler_medias(&mut q);
        assert_eq!(q.enonce, "Que dit-il ?\n\n[son à écouter]");
        assert_eq!(q.reponses[0].texte, "[vidéo à regarder]");
        assert_eq!(q.reponses[1].texte, "non");
    }

    #[test]
    fn un_sujet_reste_corrigeable_apres_renumerotation() {
        use qcm_core::{Base, Question, Reponse as Prop, TypeQuestion};
        let mut base = Base::en_memoire().unwrap();
        let d = base.creer_domaine("D", "").unwrap().id;
        let nouvelle = |e: &str| {
            Question::nouvelle(
                d,
                1,
                TypeQuestion::Unique,
                e,
                vec![Prop::texte("oui", true), Prop::texte("non", false)],
            )
        };
        for e in ["A", "B", "C", "D"] {
            base.creer_question(&nouvelle(e)).unwrap();
        }
        let mut bases = Bases::default();
        bases.ajouter("/a.db".into(), base).unwrap();
        let questions = bases.questions_actives(None).unwrap();
        let octets = sujet(&EnTete::default(), &questions).unwrap();

        // Après l'impression : A et D sont supprimées, une autre question est créée.
        for locale in [1, 4] {
            bases.ouvertes[0].base.supprimer_question(locale).unwrap();
        }
        bases.ouvertes[0]
            .base
            .creer_question(&nouvelle("E"))
            .unwrap();

        // Le candidat a tout juste.
        let mut copie = lire_copie(&octets).unwrap();
        for (r, q) in copie.reponses.iter_mut().zip(&questions) {
            assert_eq!(Some(r.question_id), q.id);
            r.choix = vec![q.reponses[0].id.unwrap()];
        }
        let resultat = corriger_copie(&bases, copie).unwrap();
        assert_eq!(resultat.justes, 2);
        assert_eq!(resultat.modifiees, [1, 4]);
    }
}
