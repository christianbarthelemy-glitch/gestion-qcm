//! Cœur commun aux logiciels Concepteur et Candidat.
//!
//! - [`modele`] : domaines, questions, réponses et images ;
//! - [`media`] : sons et vidéos ;
//! - [`validation`] : règles de cohérence d'une question ;
//! - [`base`] : la base SQLite du Concepteur ;
//! - [`fusion`] : copier, fusionner et diviser des bases ;
//! - [`tirage`] : séries de questions sans doublon ;
//! - [`score`] : correction d'une réponse et calcul du score ;
//! - [`passation`] : déroulement d'une série (modes de correction, chronomètre).

pub mod base;
pub mod fusion;
pub mod media;
pub mod modele;
pub mod passation;
pub mod score;
pub mod tirage;
pub mod validation;

pub use base::{Base, FiltreQuestions, LigneBilan, LigneExport, NouvelExport, ResumeQuestion};
pub use fusion::{fusionner, BaseProduite, QuestionSignalee, RapportFusion, Selection};
pub use media::{avertissement, FormatMedia, Media};
pub use modele::{Domaine, FormatImage, Image, Question, Reponse, TypeQuestion};
pub use passation::{
    Bilan, Correction, ErreurPassation, ModeCorrection, Passation, PropositionCandidat,
    QuestionCandidat, Reglages,
};
pub use score::Score;
pub use tirage::{tirer, CritereSerie, ErreurTirage};
pub use validation::{valider, valider_media, ErreurValidation, TAILLE_MEDIA_MAX};

/// Toutes les erreurs que peut renvoyer le cœur.
#[derive(Debug, thiserror::Error)]
pub enum Erreur {
    #[error("erreur de la base de données : {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("la question n'est pas valide : {}", liste(.0))]
    Validation(Vec<ErreurValidation>),

    #[error("{objet} n° {id} introuvable")]
    Introuvable { objet: &'static str, id: i64 },

    #[error("un domaine nommé « {0} » existe déjà")]
    DomaineExiste(String),

    #[error("le nom du domaine est vide")]
    NomDomaineVide,

    #[error("le domaine contient encore {questions} question(s) ; supprimez-les ou déplacez-les d'abord")]
    DomaineNonVide { questions: usize },

    #[error("cette question n'a pas encore été enregistrée")]
    QuestionNonEnregistree,

    #[error("cette base a été créée par une version plus récente du logiciel (schéma {trouve}, attendu {attendu} au plus)")]
    BasePlusRecente { trouve: i64, attendu: i64 },

    #[error("le fichier {0} existe déjà : choisissez un autre nom")]
    FichierExiste(String),

    #[error(transparent)]
    Tirage(#[from] ErreurTirage),
}

fn liste(erreurs: &[ErreurValidation]) -> String {
    erreurs
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(" ")
}

pub type Resultat<T> = std::result::Result<T, Erreur>;
