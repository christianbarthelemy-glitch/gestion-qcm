//! Objets échangés avec l'interface (JSON). Les images voyagent encodées en base64.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};

use std::time::Duration;

use qcm_core::{
    Bilan, Correction, CritereSerie, Domaine, FiltreQuestions, FormatImage, Image, LigneBilan,
    ModeCorrection, Question, QuestionCandidat, Reglages, Reponse, ResumeQuestion, TypeQuestion,
};

/// Erreur renvoyée à l'interface : un message principal et, pour une question invalide,
/// la liste de toutes les règles non respectées.
#[derive(Debug, Serialize)]
pub struct ErreurApi {
    pub message: String,
    pub details: Vec<String>,
}

impl From<qcm_core::Erreur> for ErreurApi {
    fn from(erreur: qcm_core::Erreur) -> Self {
        match erreur {
            qcm_core::Erreur::Validation(liste) => ErreurApi {
                message: "La question n'est pas valide.".into(),
                details: liste.iter().map(ToString::to_string).collect(),
            },
            autre => ErreurApi::simple(autre.to_string()),
        }
    }
}

impl ErreurApi {
    pub fn simple(message: impl Into<String>) -> Self {
        let mut message: String = message.into();
        if let Some(premiere) = message.get(..1) {
            message = premiere.to_uppercase() + &message[1..];
        }
        ErreurApi {
            message,
            details: Vec::new(),
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct DomaineDto {
    pub id: i64,
    pub nom: String,
    pub description: String,
}

impl From<Domaine> for DomaineDto {
    fn from(d: Domaine) -> Self {
        DomaineDto {
            id: d.id,
            nom: d.nom,
            description: d.description,
        }
    }
}

impl From<DomaineDto> for Domaine {
    fn from(d: DomaineDto) -> Self {
        Domaine {
            id: d.id,
            nom: d.nom,
            description: d.description,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ImageDto {
    pub id: Option<i64>,
    pub nom: String,
    pub mime: String,
    pub base64: String,
}

impl From<Image> for ImageDto {
    fn from(i: Image) -> Self {
        ImageDto {
            id: i.id,
            nom: i.nom,
            mime: i.format.mime().into(),
            base64: STANDARD.encode(i.donnees),
        }
    }
}

impl TryFrom<ImageDto> for Image {
    type Error = ErreurApi;

    fn try_from(i: ImageDto) -> Result<Self, ErreurApi> {
        let donnees = STANDARD
            .decode(i.base64.as_bytes())
            .map_err(|_| ErreurApi::simple(format!("L'image « {} » est illisible.", i.nom)))?;
        // Le format réel se lit dans le contenu, pas dans le nom ni le type annoncé.
        let format = FormatImage::detecter(&donnees)
            .or_else(|| FormatImage::depuis_mime(&i.mime))
            .ok_or_else(|| {
                ErreurApi::simple(format!(
                    "L'image « {} » n'est pas au format PNG ou JPEG.",
                    i.nom
                ))
            })?;
        Ok(Image {
            id: i.id,
            nom: i.nom,
            format,
            donnees,
        })
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ReponseDto {
    pub id: Option<i64>,
    pub texte: String,
    pub correcte: bool,
    pub images: Vec<ImageDto>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypeDto {
    Unique,
    Multiple,
}

impl From<TypeQuestion> for TypeDto {
    fn from(t: TypeQuestion) -> Self {
        match t {
            TypeQuestion::Unique => TypeDto::Unique,
            TypeQuestion::Multiple => TypeDto::Multiple,
        }
    }
}

impl From<TypeDto> for TypeQuestion {
    fn from(t: TypeDto) -> Self {
        match t {
            TypeDto::Unique => TypeQuestion::Unique,
            TypeDto::Multiple => TypeQuestion::Multiple,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct QuestionDto {
    pub id: Option<i64>,
    pub domaine_id: i64,
    pub niveau: u32,
    pub type_question: TypeDto,
    pub enonce: String,
    pub explication: Option<String>,
    pub active: bool,
    pub reponses: Vec<ReponseDto>,
    pub images: Vec<ImageDto>,
}

impl From<Question> for QuestionDto {
    fn from(q: Question) -> Self {
        QuestionDto {
            id: q.id,
            domaine_id: q.domaine_id,
            niveau: q.niveau,
            type_question: q.type_question.into(),
            enonce: q.enonce,
            explication: q.explication,
            active: q.active,
            reponses: q
                .reponses
                .into_iter()
                .map(|r| ReponseDto {
                    id: r.id,
                    texte: r.texte,
                    correcte: r.correcte,
                    images: r.images.into_iter().map(Into::into).collect(),
                })
                .collect(),
            images: q.images.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<QuestionDto> for Question {
    type Error = ErreurApi;

    fn try_from(q: QuestionDto) -> Result<Self, ErreurApi> {
        let images = |liste: Vec<ImageDto>| -> Result<Vec<Image>, ErreurApi> {
            liste.into_iter().map(Image::try_from).collect()
        };
        let reponses = q
            .reponses
            .into_iter()
            .map(|r| {
                Ok(Reponse {
                    id: r.id,
                    texte: r.texte,
                    correcte: r.correcte,
                    images: images(r.images)?,
                })
            })
            .collect::<Result<_, ErreurApi>>()?;
        let explication = q
            .explication
            .map(|e| e.trim().to_string())
            .filter(|e| !e.is_empty());
        Ok(Question {
            id: q.id,
            domaine_id: q.domaine_id,
            niveau: q.niveau,
            type_question: q.type_question.into(),
            enonce: q.enonce,
            explication,
            active: q.active,
            reponses,
            images: images(q.images)?,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct ResumeDto {
    pub id: i64,
    pub domaine_id: i64,
    pub niveau: u32,
    pub type_question: TypeDto,
    pub enonce: String,
    pub active: bool,
    pub modifie_le: String,
    pub nb_reponses: usize,
    pub nb_images: usize,
}

impl From<ResumeQuestion> for ResumeDto {
    fn from(r: ResumeQuestion) -> Self {
        ResumeDto {
            id: r.id,
            domaine_id: r.domaine_id,
            niveau: r.niveau,
            type_question: r.type_question.into(),
            enonce: r.enonce,
            active: r.active,
            modifie_le: r.modifie_le,
            nb_reponses: r.nb_reponses,
            nb_images: r.nb_images,
        }
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct FiltreDto {
    pub domaine_id: Option<i64>,
    pub niveau_min: Option<u32>,
    pub niveau_max: Option<u32>,
    #[serde(default)]
    pub actives_seulement: bool,
}

impl From<FiltreDto> for FiltreQuestions {
    fn from(f: FiltreDto) -> Self {
        FiltreQuestions {
            domaine_id: f.domaine_id,
            niveau_min: f.niveau_min,
            niveau_max: f.niveau_max,
            actives_seulement: f.actives_seulement,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LigneBilanDto {
    pub domaine_id: i64,
    pub domaine: String,
    pub niveau: u32,
    pub nombre: usize,
}

impl From<LigneBilan> for LigneBilanDto {
    fn from(l: LigneBilan) -> Self {
        LigneBilanDto {
            domaine_id: l.domaine_id,
            domaine: l.domaine,
            niveau: l.niveau,
            nombre: l.nombre,
        }
    }
}

// ------------------------------------------------------------------ passation

#[derive(Debug, Deserialize)]
pub struct CritereDto {
    pub domaine_id: i64,
    pub niveau_min: u32,
    pub niveau_max: u32,
    pub nombre: usize,
}

impl From<CritereDto> for CritereSerie {
    fn from(c: CritereDto) -> Self {
        CritereSerie {
            domaine_id: c.domaine_id,
            niveau_min: c.niveau_min,
            niveau_max: c.niveau_max,
            nombre: c.nombre,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModeDto {
    Immediate,
    Fin,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ReglagesDto {
    pub mode: ModeDto,
    /// Durée de la série en minutes ; absente : pas de chronomètre.
    pub duree_minutes: Option<u32>,
    pub afficher_corrige: bool,
}

impl ReglagesDto {
    pub fn depuis(r: &Reglages) -> Self {
        ReglagesDto {
            mode: match r.mode {
                ModeCorrection::Immediate => ModeDto::Immediate,
                ModeCorrection::AlaFin => ModeDto::Fin,
            },
            duree_minutes: r.duree.map(|d| (d.as_secs() / 60) as u32),
            afficher_corrige: r.afficher_corrige,
        }
    }
}

impl From<ReglagesDto> for Reglages {
    fn from(r: ReglagesDto) -> Self {
        Reglages {
            mode: match r.mode {
                ModeDto::Immediate => ModeCorrection::Immediate,
                ModeDto::Fin => ModeCorrection::AlaFin,
            },
            duree: r
                .duree_minutes
                .filter(|m| *m > 0)
                .map(|m| Duration::from_secs(u64::from(m) * 60)),
            afficher_corrige: r.afficher_corrige,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct PropositionDto {
    pub id: i64,
    pub texte: String,
    pub images: Vec<ImageDto>,
}

#[derive(Debug, Serialize)]
pub struct QuestionCandidatDto {
    pub enonce: String,
    pub type_question: TypeDto,
    pub images: Vec<ImageDto>,
    pub propositions: Vec<PropositionDto>,
}

impl From<QuestionCandidat> for QuestionCandidatDto {
    fn from(q: QuestionCandidat) -> Self {
        QuestionCandidatDto {
            enonce: q.enonce,
            type_question: q.type_question.into(),
            images: q.images.into_iter().map(Into::into).collect(),
            propositions: q
                .propositions
                .into_iter()
                .map(|p| PropositionDto {
                    id: p.id,
                    texte: p.texte,
                    images: p.images.into_iter().map(Into::into).collect(),
                })
                .collect(),
        }
    }
}

/// Ce que l'interface reçoit au début d'une série : jamais les bonnes réponses.
#[derive(Debug, Serialize)]
pub struct SerieDto {
    pub questions: Vec<QuestionCandidatDto>,
    pub reglages: ReglagesDto,
}

#[derive(Debug, Serialize)]
pub struct CorrectionDto {
    pub juste: bool,
    pub bonnes_reponses: Option<Vec<i64>>,
    pub explication: Option<String>,
}

impl From<Correction> for CorrectionDto {
    fn from(c: Correction) -> Self {
        CorrectionDto {
            juste: c.juste,
            bonnes_reponses: c.bonnes_reponses,
            explication: c.explication,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LigneBilanSerieDto {
    pub choix: Option<Vec<i64>>,
    pub correction: CorrectionDto,
}

#[derive(Debug, Serialize)]
pub struct BilanSerieDto {
    pub justes: usize,
    pub total: usize,
    pub pourcentage: u32,
    pub temps_ecoule: bool,
    pub lignes: Vec<LigneBilanSerieDto>,
}

impl From<Bilan> for BilanSerieDto {
    fn from(b: Bilan) -> Self {
        BilanSerieDto {
            justes: b.score.justes,
            total: b.score.total,
            pourcentage: b.score.pourcentage(),
            temps_ecoule: b.temps_ecoule,
            lignes: b
                .corrections
                .into_iter()
                .map(|(choix, correction)| LigneBilanSerieDto {
                    choix,
                    correction: correction.into(),
                })
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PNG: [u8; 9] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0];

    #[test]
    fn une_image_fait_l_aller_retour() {
        let image = Image {
            id: Some(3),
            nom: "a.png".into(),
            format: FormatImage::Png,
            donnees: PNG.to_vec(),
        };
        let dto = ImageDto::from(image.clone());
        assert_eq!(dto.mime, "image/png");
        assert_eq!(Image::try_from(dto).unwrap(), image);
    }

    #[test]
    fn le_format_se_lit_dans_le_contenu() {
        let dto = ImageDto {
            id: None,
            nom: "mal-nommee.jpg".into(),
            mime: "image/jpeg".into(),
            base64: STANDARD.encode(PNG),
        };
        assert_eq!(Image::try_from(dto).unwrap().format, FormatImage::Png);
    }

    #[test]
    fn une_image_inconnue_est_refusee() {
        let dto = ImageDto {
            id: None,
            nom: "x.gif".into(),
            mime: "image/gif".into(),
            base64: STANDARD.encode(b"GIF89a"),
        };
        assert!(Image::try_from(dto).is_err());
    }

    #[test]
    fn explication_vide_ignoree() {
        let dto = QuestionDto {
            id: None,
            domaine_id: 1,
            niveau: 1,
            type_question: TypeDto::Unique,
            enonce: "Q".into(),
            explication: Some("   ".into()),
            active: true,
            reponses: vec![],
            images: vec![],
        };
        assert_eq!(Question::try_from(dto).unwrap().explication, None);
    }

    #[test]
    fn reglages_sans_chronometre() {
        let r = Reglages::from(ReglagesDto {
            mode: ModeDto::Fin,
            duree_minutes: Some(0),
            afficher_corrige: false,
        });
        assert_eq!(r.duree, None);
        assert_eq!(r.mode, ModeCorrection::AlaFin);
        let r = Reglages::from(ReglagesDto {
            mode: ModeDto::Immediate,
            duree_minutes: Some(20),
            afficher_corrige: true,
        });
        assert_eq!(r.duree, Some(Duration::from_secs(1200)));
    }

    #[test]
    fn erreurs_de_validation_detaillees() {
        let erreur = ErreurApi::from(qcm_core::Erreur::Validation(vec![
            qcm_core::ErreurValidation::EnonceVide,
            qcm_core::ErreurValidation::MultipleSansBonneReponse,
        ]));
        assert_eq!(erreur.details.len(), 2);
    }
}
