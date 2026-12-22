//! Sujets PDF à remplir, corrigés, et correction des PDF rendus par les candidats.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use qcm_core::{CritereSerie, Image};
use qcm_interface::{CritereDto, ErreurApi, ImageDto};
use qcm_pdf::{corrige, lire_copie, sujet, EnTete};
use serde::{Deserialize, Serialize};
use tauri::State;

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

/// Tire une série et écrit le sujet à remplir et son corrigé, avec l'en-tête des Réglages.
#[tauri::command]
pub fn generer_pdf(
    etat: State<'_, Etat>,
    critere: CritereDto,
    chemin: String,
) -> Reponse<PdfProduits> {
    let entete = en_tete_pdf(etat.clone())?.vers_en_tete()?;
    let critere = CritereSerie::from(critere);
    let questions = etat.avec_base(|b| b.tirer_serie(&critere, &mut rand::rng()))?;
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
    let copie = pdf(lire_copie(octets))?;
    let mut resultat = PdfCorrige {
        nom: copie.nom,
        prenom: copie.prenom,
        date: copie.date,
        total: copie.reponses.len(),
        ..PdfCorrige::default()
    };
    for r in &copie.reponses {
        let question = etat.avec_base(|b| b.question(r.question_id)).ok();
        let Some(question) = question else {
            resultat.modifiees.push(r.numero);
            continue;
        };
        let connues: BTreeSet<i64> = question.reponses.iter().filter_map(|p| p.id).collect();
        if r.choix.iter().any(|c| !connues.contains(c)) {
            resultat.modifiees.push(r.numero);
            continue;
        }
        let bonnes: Vec<i64> = question
            .reponses
            .iter()
            .filter(|p| p.correcte)
            .filter_map(|p| p.id)
            .collect();
        let mut choix = r.choix.clone();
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
#[tauri::command]
pub fn corriger_pdf(etat: State<'_, Etat>, chemins: Vec<String>) -> Vec<PdfCorrige> {
    chemins
        .into_iter()
        .map(|chemin| {
            let fichier = Path::new(&chemin)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| chemin.clone());
            let resultat = fs::read(&chemin)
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
}
