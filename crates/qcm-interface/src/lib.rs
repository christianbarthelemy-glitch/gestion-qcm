//! Objets échangés entre le cœur Rust et l'interface (JSON), communs au Concepteur et au
//! Candidat. Les images voyagent encodées en base64.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};

use std::time::Duration;

use qcm_core::{
    Bilan, Correction, CritereSerie, FormatImage, FormatMedia, Image, Media, ModeCorrection,
    QuestionCandidat, Reglages, TypeQuestion,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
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

/// Un son ou une vidéo, sans son contenu : l'interface le demande à part (`lire_media`), au
/// moment de le jouer.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaDto {
    /// Négatif : fichier choisi dans l'éditeur, pas encore enregistré.
    pub id: i64,
    pub nom: String,
    pub mime: String,
    pub taille: usize,
    /// Appareils sur lesquels ce fichier risque de ne pas se lire.
    #[serde(default)]
    pub avertissement: Option<String>,
}

impl From<Media> for MediaDto {
    fn from(m: Media) -> Self {
        MediaDto {
            id: m.id.unwrap_or_default(),
            nom: m.nom,
            mime: m.format.mime().into(),
            taille: m.taille,
            avertissement: None,
        }
    }
}

impl TryFrom<MediaDto> for Media {
    type Error = ErreurApi;

    fn try_from(m: MediaDto) -> Result<Self, ErreurApi> {
        Ok(Media {
            id: Some(m.id),
            format: FormatMedia::depuis_mime(&m.mime)
                .ok_or_else(|| ErreurApi::simple(format!("Le média « {} » est inconnu.", m.nom)))?,
            nom: m.nom,
            taille: m.taille,
            donnees: None,
        })
    }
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

#[derive(Debug, Deserialize)]
pub struct CritereDto {
    pub domaine_id: i64,
    pub niveau_min: u32,
    pub niveau_max: u32,
    pub nombre: usize,
    /// Absent ou `null` : les deux types de questions.
    #[serde(default)]
    pub type_question: Option<TypeDto>,
}

impl From<CritereDto> for CritereSerie {
    fn from(c: CritereDto) -> Self {
        CritereSerie {
            domaine_id: c.domaine_id,
            niveau_min: c.niveau_min,
            niveau_max: c.niveau_max,
            nombre: c.nombre,
            type_question: c.type_question.map(Into::into),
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
    pub medias: Vec<MediaDto>,
}

#[derive(Debug, Serialize)]
pub struct QuestionCandidatDto {
    pub enonce: String,
    pub type_question: TypeDto,
    pub images: Vec<ImageDto>,
    pub medias: Vec<MediaDto>,
    pub propositions: Vec<PropositionDto>,
}

impl From<QuestionCandidat> for QuestionCandidatDto {
    fn from(q: QuestionCandidat) -> Self {
        QuestionCandidatDto {
            enonce: q.enonce,
            type_question: q.type_question.into(),
            images: q.images.into_iter().map(Into::into).collect(),
            medias: q.medias.into_iter().map(Into::into).collect(),
            propositions: q
                .propositions
                .into_iter()
                .map(|p| PropositionDto {
                    id: p.id,
                    texte: p.texte,
                    images: p.images.into_iter().map(Into::into).collect(),
                    medias: p.medias.into_iter().map(Into::into).collect(),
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

impl From<qcm_paquet::ErreurPaquet> for ErreurApi {
    fn from(e: qcm_paquet::ErreurPaquet) -> Self {
        ErreurApi::simple(e.to_string())
    }
}

impl From<qcm_core::ErreurPassation> for ErreurApi {
    fn from(e: qcm_core::ErreurPassation) -> Self {
        ErreurApi::simple(e.to_string())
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
}
