//! Règles de cohérence vérifiées avant tout enregistrement d'une question.

use std::fmt;

use crate::media::{FormatMedia, Media};
use crate::modele::{FormatImage, Image, Question, TypeQuestion};

pub const REPONSES_MIN: usize = 2;
pub const REPONSES_MAX: usize = 8;
/// Taille maximale d'une image : 5 Mo.
pub const TAILLE_IMAGE_MAX: usize = 5 * 1024 * 1024;
/// Taille maximale d'un son ou d'une vidéo : 100 Mo. Il est lu en entier en mémoire, aussi sur
/// un téléphone.
pub const TAILLE_MEDIA_MAX: usize = 100 * 1024 * 1024;

/// Une règle non respectée. `reponse` est le rang (à partir de 1) de la réponse concernée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErreurValidation {
    EnonceVide,
    NiveauInvalide,
    TropPeuDeReponses { nombre: usize },
    TropDeReponses { nombre: usize },
    ReponseVide { reponse: usize },
    UniqueSansExactementUneBonne { bonnes: usize },
    MultipleSansBonneReponse,
    ImageVide { nom: String },
    ImageTropGrande { nom: String, taille: usize },
    ImageFormatIncoherent { nom: String },
    MediaVide { nom: String },
    MediaTropGrand { nom: String, taille: usize },
    MediaFormatInconnu { nom: String },
}

impl fmt::Display for ErreurValidation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EnonceVide => write!(f, "L'énoncé de la question est vide."),
            Self::NiveauInvalide => write!(f, "Le niveau doit être 1 ou plus."),
            Self::TropPeuDeReponses { nombre } => write!(
                f,
                "La question a {nombre} proposition(s) ; il en faut au moins {REPONSES_MIN}."
            ),
            Self::TropDeReponses { nombre } => write!(
                f,
                "La question a {nombre} propositions ; {REPONSES_MAX} au maximum."
            ),
            Self::ReponseVide { reponse } => write!(
                f,
                "La proposition {} n'a ni texte, ni image, ni média.",
                lettre(*reponse)
            ),
            Self::UniqueSansExactementUneBonne { bonnes } => write!(
                f,
                "Une question à réponse unique doit avoir exactement une bonne réponse (ici : {bonnes})."
            ),
            Self::MultipleSansBonneReponse => write!(
                f,
                "Une question à réponses multiples doit avoir au moins une bonne réponse."
            ),
            Self::ImageVide { nom } => write!(f, "L'image « {nom} » est vide."),
            Self::ImageTropGrande { nom, taille } => write!(
                f,
                "L'image « {nom} » fait {} Ko ; la limite est de {} Ko.",
                taille / 1024,
                TAILLE_IMAGE_MAX / 1024
            ),
            Self::ImageFormatIncoherent { nom } => write!(
                f,
                "Le contenu de l'image « {nom} » n'est pas un PNG ou un JPEG valide."
            ),
            Self::MediaVide { nom } => write!(f, "Le fichier « {nom} » est vide."),
            Self::MediaTropGrand { nom, taille } => write!(
                f,
                "Le fichier « {nom} » fait {} Mo ; la limite est de {} Mo.",
                taille.div_ceil(1024 * 1024),
                TAILLE_MEDIA_MAX / (1024 * 1024)
            ),
            Self::MediaFormatInconnu { nom } => write!(
                f,
                "Le fichier « {nom} » n'est pas un son (MP3, M4A, WAV, Ogg) ou une vidéo (MP4, WebM) que le logiciel sait lire."
            ),
        }
    }
}

/// Lettre affichée pour la proposition de rang `rang` (1 → A, 2 → B…).
fn lettre(rang: usize) -> char {
    (b'A' + (rang.saturating_sub(1) % 26) as u8) as char
}

/// Vérifie toutes les règles et renvoie la liste complète des problèmes trouvés.
pub fn valider(question: &Question) -> Result<(), Vec<ErreurValidation>> {
    let mut erreurs = Vec::new();

    if question.enonce.trim().is_empty() && question.images.is_empty() && question.medias.is_empty()
    {
        erreurs.push(ErreurValidation::EnonceVide);
    }
    if question.niveau < 1 {
        erreurs.push(ErreurValidation::NiveauInvalide);
    }

    let nombre = question.reponses.len();
    if nombre < REPONSES_MIN {
        erreurs.push(ErreurValidation::TropPeuDeReponses { nombre });
    }
    if nombre > REPONSES_MAX {
        erreurs.push(ErreurValidation::TropDeReponses { nombre });
    }

    for (rang, reponse) in question.reponses.iter().enumerate() {
        if reponse.texte.trim().is_empty() && reponse.images.is_empty() && reponse.medias.is_empty()
        {
            erreurs.push(ErreurValidation::ReponseVide { reponse: rang + 1 });
        }
        reponse
            .images
            .iter()
            .for_each(|i| valider_image(i, &mut erreurs));
    }
    question
        .images
        .iter()
        .for_each(|i| valider_image(i, &mut erreurs));

    question
        .medias
        .iter()
        .chain(question.reponses.iter().flat_map(|r| &r.medias))
        .filter_map(|m| valider_media(m).err())
        .for_each(|e| erreurs.push(e));

    let bonnes = question.reponses.iter().filter(|r| r.correcte).count();
    match question.type_question {
        TypeQuestion::Unique if bonnes != 1 => {
            erreurs.push(ErreurValidation::UniqueSansExactementUneBonne { bonnes })
        }
        TypeQuestion::Multiple if bonnes == 0 => {
            erreurs.push(ErreurValidation::MultipleSansBonneReponse)
        }
        _ => {}
    }

    if erreurs.is_empty() {
        Ok(())
    } else {
        Err(erreurs)
    }
}

/// Vérifie un média à enregistrer ; un média déjà dans la base l'a été en y entrant.
pub fn valider_media(media: &Media) -> Result<(), ErreurValidation> {
    let nom = media.nom.clone();
    match &media.donnees {
        None => Ok(()),
        Some(d) if d.is_empty() => Err(ErreurValidation::MediaVide { nom }),
        Some(d) if d.len() > TAILLE_MEDIA_MAX => Err(ErreurValidation::MediaTropGrand {
            nom,
            taille: d.len(),
        }),
        Some(d) if FormatMedia::detecter(d) != Some(media.format) => {
            Err(ErreurValidation::MediaFormatInconnu { nom })
        }
        Some(_) => Ok(()),
    }
}

fn valider_image(image: &Image, erreurs: &mut Vec<ErreurValidation>) {
    let nom = image.nom.clone();
    if image.donnees.is_empty() {
        erreurs.push(ErreurValidation::ImageVide { nom });
        return;
    }
    if image.donnees.len() > TAILLE_IMAGE_MAX {
        erreurs.push(ErreurValidation::ImageTropGrande {
            nom: nom.clone(),
            taille: image.donnees.len(),
        });
    }
    if FormatImage::detecter(&image.donnees) != Some(image.format) {
        erreurs.push(ErreurValidation::ImageFormatIncoherent { nom });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::Reponse;

    fn question(type_question: TypeQuestion, bonnes: &[bool]) -> Question {
        let reponses = bonnes
            .iter()
            .enumerate()
            .map(|(i, b)| Reponse::texte(format!("Choix {i}"), *b))
            .collect();
        Question::nouvelle(1, 1, type_question, "Énoncé", reponses)
    }

    #[test]
    fn question_unique_correcte() {
        assert!(valider(&question(TypeQuestion::Unique, &[false, true, false])).is_ok());
    }

    #[test]
    fn unique_avec_deux_bonnes_refusee() {
        let erreurs = valider(&question(TypeQuestion::Unique, &[true, true])).unwrap_err();
        assert_eq!(
            erreurs,
            vec![ErreurValidation::UniqueSansExactementUneBonne { bonnes: 2 }]
        );
    }

    #[test]
    fn multiple_sans_bonne_refusee() {
        let erreurs = valider(&question(TypeQuestion::Multiple, &[false, false])).unwrap_err();
        assert_eq!(erreurs, vec![ErreurValidation::MultipleSansBonneReponse]);
    }

    #[test]
    fn multiple_avec_plusieurs_bonnes_acceptee() {
        assert!(valider(&question(TypeQuestion::Multiple, &[true, false, true])).is_ok());
    }

    #[test]
    fn nombre_de_reponses_borne() {
        let erreurs = valider(&question(TypeQuestion::Unique, &[true])).unwrap_err();
        assert!(erreurs.contains(&ErreurValidation::TropPeuDeReponses { nombre: 1 }));
        let mut neuf = vec![false; 9];
        neuf[0] = true;
        let erreurs = valider(&question(TypeQuestion::Unique, &neuf)).unwrap_err();
        assert!(erreurs.contains(&ErreurValidation::TropDeReponses { nombre: 9 }));
    }

    #[test]
    fn les_propositions_sont_designees_par_une_lettre() {
        assert_eq!(
            ErreurValidation::ReponseVide { reponse: 2 }.to_string(),
            "La proposition B n'a ni texte, ni image, ni média."
        );
    }

    #[test]
    fn toutes_les_erreurs_sont_signalees() {
        let mut q = question(TypeQuestion::Unique, &[false]);
        q.enonce = "  ".into();
        q.niveau = 0;
        q.reponses[0].texte.clear();
        let erreurs = valider(&q).unwrap_err();
        assert_eq!(erreurs.len(), 5);
    }

    #[test]
    fn reponse_avec_image_sans_texte_acceptee() {
        let mut q = question(TypeQuestion::Unique, &[true, false]);
        q.reponses[0].texte.clear();
        q.reponses[0].images.push(Image {
            id: None,
            nom: "schema.png".into(),
            format: FormatImage::Png,
            donnees: vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0],
        });
        assert!(valider(&q).is_ok());
    }

    #[test]
    fn image_au_contenu_incoherent_refusee() {
        let mut q = question(TypeQuestion::Unique, &[true, false]);
        q.images.push(Image {
            id: None,
            nom: "faux.png".into(),
            format: FormatImage::Png,
            donnees: b"pas une image".to_vec(),
        });
        let erreurs = valider(&q).unwrap_err();
        assert_eq!(
            erreurs,
            vec![ErreurValidation::ImageFormatIncoherent {
                nom: "faux.png".into()
            }]
        );
    }
}
