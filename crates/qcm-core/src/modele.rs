//! Les objets manipulés par le logiciel : domaines, questions, réponses et images.

use crate::media::Media;

/// Une question attend soit exactement une bonne réponse, soit une ou plusieurs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TypeQuestion {
    Unique,
    Multiple,
}

impl TypeQuestion {
    pub fn code(self) -> &'static str {
        match self {
            TypeQuestion::Unique => "unique",
            TypeQuestion::Multiple => "multiple",
        }
    }

    pub fn depuis_code(code: &str) -> Option<Self> {
        match code {
            "unique" => Some(TypeQuestion::Unique),
            "multiple" => Some(TypeQuestion::Multiple),
            _ => None,
        }
    }
}

/// Un thème regroupant des questions (Réseaux, Sécurité…).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Domaine {
    pub id: i64,
    pub nom: String,
    pub description: String,
}

/// Formats d'image acceptés dans les questions et les réponses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatImage {
    Png,
    Jpeg,
}

impl FormatImage {
    pub fn mime(self) -> &'static str {
        match self {
            FormatImage::Png => "image/png",
            FormatImage::Jpeg => "image/jpeg",
        }
    }

    pub fn depuis_mime(mime: &str) -> Option<Self> {
        match mime {
            "image/png" => Some(FormatImage::Png),
            "image/jpeg" => Some(FormatImage::Jpeg),
            _ => None,
        }
    }

    /// Reconnaît le format à partir des premiers octets du fichier.
    pub fn detecter(donnees: &[u8]) -> Option<Self> {
        if donnees.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
            Some(FormatImage::Png)
        } else if donnees.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(FormatImage::Jpeg)
        } else {
            None
        }
    }
}

/// Une image stockée dans la base, rattachée à une question ou à une réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// `None` tant que l'image n'est pas enregistrée.
    pub id: Option<i64>,
    /// Nom d'origine du fichier, pour l'affichage dans le Concepteur.
    pub nom: String,
    pub format: FormatImage,
    pub donnees: Vec<u8>,
}

/// Une proposition de réponse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reponse {
    pub id: Option<i64>,
    pub texte: String,
    pub correcte: bool,
    pub images: Vec<Image>,
    pub medias: Vec<Media>,
}

impl Reponse {
    pub fn texte(texte: impl Into<String>, correcte: bool) -> Self {
        Reponse {
            id: None,
            texte: texte.into(),
            correcte,
            images: Vec::new(),
            medias: Vec::new(),
        }
    }
}

/// Une question et ses propositions, dans l'ordre où le concepteur les a saisies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub id: Option<i64>,
    pub domaine_id: i64,
    pub niveau: u32,
    pub type_question: TypeQuestion,
    pub enonce: String,
    pub explication: Option<String>,
    /// Une question désactivée reste dans la base mais n'est plus tirée.
    pub active: bool,
    pub reponses: Vec<Reponse>,
    pub images: Vec<Image>,
    pub medias: Vec<Media>,
}

impl Question {
    pub fn nouvelle(
        domaine_id: i64,
        niveau: u32,
        type_question: TypeQuestion,
        enonce: impl Into<String>,
        reponses: Vec<Reponse>,
    ) -> Self {
        Question {
            id: None,
            domaine_id,
            niveau,
            type_question,
            enonce: enonce.into(),
            explication: None,
            active: true,
            reponses,
            images: Vec::new(),
            medias: Vec::new(),
        }
    }

    /// Ce qui distingue deux questions de même texte : « Que dit cette personne ? » avec un
    /// autre son, ou « Quel est ce pays ? » avec une autre carte, est une autre question.
    pub fn signature_fichiers(&self) -> String {
        let mut fichiers = Vec::new();
        for (images, medias) in std::iter::once((&self.images, &self.medias))
            .chain(self.reponses.iter().map(|r| (&r.images, &r.medias)))
        {
            fichiers.extend(images.iter().map(|i| signature(&i.nom, i.donnees.len())));
            fichiers.extend(medias.iter().map(|m| signature(&m.nom, m.taille)));
        }
        fichiers.sort();
        fichiers.join("\n")
    }

    /// Identifiants des bonnes réponses (seulement pour une question lue depuis la base).
    pub fn bonnes_reponses(&self) -> Vec<i64> {
        self.reponses
            .iter()
            .filter(|r| r.correcte)
            .filter_map(|r| r.id)
            .collect()
    }
}

/// Un fichier joint, reconnu à son nom et à sa taille.
pub(crate) fn signature(nom: &str, taille: usize) -> String {
    format!("{nom}:{taille}")
}
