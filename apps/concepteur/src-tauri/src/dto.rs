//! Objets propres au Concepteur échangés avec l'interface (JSON). Les objets communs au
//! Candidat viennent de `qcm-interface`.

use serde::{Deserialize, Serialize};

pub use qcm_interface::*;

use qcm_core::{
    Domaine, FiltreQuestions, Image, LigneBilan, Media, Question, Reponse, ResumeQuestion,
};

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
pub struct ReponseDto {
    pub id: Option<i64>,
    pub texte: String,
    pub correcte: bool,
    pub images: Vec<ImageDto>,
    pub medias: Vec<MediaDto>,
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
    pub medias: Vec<MediaDto>,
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
                    medias: r.medias.into_iter().map(Into::into).collect(),
                })
                .collect(),
            images: q.images.into_iter().map(Into::into).collect(),
            medias: q.medias.into_iter().map(Into::into).collect(),
        }
    }
}

impl TryFrom<QuestionDto> for Question {
    type Error = ErreurApi;

    fn try_from(q: QuestionDto) -> Result<Self, ErreurApi> {
        let images = |liste: Vec<ImageDto>| -> Result<Vec<Image>, ErreurApi> {
            liste.into_iter().map(Image::try_from).collect()
        };
        let medias = |liste: Vec<MediaDto>| -> Result<Vec<Media>, ErreurApi> {
            liste.into_iter().map(Media::try_from).collect()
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
                    medias: medias(r.medias)?,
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
            medias: medias(q.medias)?,
        })
    }
}

#[derive(Debug, Serialize)]
pub struct ResumeDto {
    pub id: i64,
    /// Numéro d'ordre de la question dans sa base.
    pub numero: usize,
    pub domaine_id: i64,
    pub niveau: u32,
    pub type_question: TypeDto,
    pub enonce: String,
    pub active: bool,
    pub modifie_le: String,
    pub nb_reponses: usize,
    pub nb_images: usize,
    pub nb_medias: usize,
    /// Nom du fichier de la base qui contient la question.
    pub base: String,
    /// Numéro de cette base.
    pub base_uid: i64,
    /// Textes des propositions, pour la recherche.
    pub propositions: Vec<String>,
}

impl From<ResumeQuestion> for ResumeDto {
    fn from(r: ResumeQuestion) -> Self {
        ResumeDto {
            id: r.id,
            numero: r.numero,
            domaine_id: r.domaine_id,
            niveau: r.niveau,
            type_question: r.type_question.into(),
            enonce: r.enonce,
            active: r.active,
            modifie_le: r.modifie_le,
            nb_reponses: r.nb_reponses,
            nb_images: r.nb_images,
            nb_medias: r.nb_medias,
            base: String::new(),
            base_uid: 0,
            propositions: Vec::new(),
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
            type_question: None,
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

#[cfg(test)]
mod tests {
    use super::*;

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
            medias: vec![],
        };
        assert_eq!(Question::try_from(dto).unwrap().explication, None);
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
