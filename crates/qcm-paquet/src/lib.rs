//! Paquet `.qcmp` : les questions transmises du Concepteur au logiciel Candidat.
//!
//! Structure du fichier :
//!
//! ```text
//! "QCMP" | contenu (postcard) | signature Ed25519 (64 octets) de "QCMP" + contenu
//! ```
//!
//! Le contenu garde en clair ce qu'il faut pour tirer une série (domaines, niveau de chaque
//! question, réglages). Chaque énoncé et chaque correction est chiffré séparément en
//! AES-256-GCM, avec des clés dérivées d'une clé de paquet tirée au hasard. Cette clé de
//! paquet est elle-même chiffrée avec la clé de distribution de l'organisation, que seul le
//! logiciel Candidat de cette organisation détient. Un paquet « examen » ne contient aucune
//! correction.

mod cles;
mod crypto;
mod resultats;

use std::collections::BTreeSet;
use std::time::Duration;

use rand::seq::SliceRandom;
use rand::Rng;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use ed25519_dalek::{Signature, Signer};
use qcm_core::{
    tirage, valider, CritereSerie, Domaine, ErreurTirage, FormatImage, Image, ModeCorrection,
    PropositionCandidat, Question, QuestionCandidat, Reglages, TypeQuestion,
};

pub use cles::{ClesCandidat, Identite};
pub use crypto::sceller;
pub use resultats::{corriger, Copie, ReponseCopie, ResultatCorrige};

const MAGIQUE: &[u8; 4] = b"QCMP";
const FORMAT: u16 = 1;
const TAILLE_SIGNATURE: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErreurPaquet {
    #[error("ce fichier n'est pas un paquet de QCM")]
    PasUnPaquet,
    #[error("ce paquet a été produit par une version plus récente du Concepteur (format {0})")]
    FormatInconnu(u16),
    #[error("le paquet est illisible ou incomplet")]
    Illisible,
    #[error("la signature du paquet ne correspond pas à votre organisation, ou le fichier a été modifié")]
    SignatureInvalide,
    #[error("le contenu chiffré du paquet a été modifié ou la clé ne correspond pas")]
    Altere,
    #[error("clé invalide")]
    CleInvalide,
    #[error("la question n° {0} n'existe pas dans ce paquet")]
    QuestionInconnue(usize),
    #[error("aucune question active à exporter")]
    Vide,
    #[error("ce fichier n'est pas une copie d'examen")]
    PasUneCopie,
    #[error("cette copie a été produite pour un autre Concepteur")]
    CopieEtrangere,
    #[error("cette copie ne correspond pas à ce paquet")]
    CorrigeIncorrect,
    #[error("la question n° {id} n'est pas valide : {raison}")]
    QuestionInvalide { id: i64, raison: String },
}

/// « Entraînement » : corrigé sur place. « Examen » : aucune correction dans le paquet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TypePaquet {
    Entrainement,
    Examen,
}

impl TypePaquet {
    pub fn code(self) -> &'static str {
        match self {
            TypePaquet::Entrainement => "entrainement",
            TypePaquet::Examen => "examen",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainePaquet {
    pub id: i64,
    pub nom: String,
}

// ------------------------------------------------------------- format interne

#[derive(Serialize, Deserialize)]
struct ReglagesPaquet {
    correction_immediate: bool,
    duree_minutes: Option<u32>,
    afficher_corrige: bool,
}

#[derive(Serialize, Deserialize)]
struct QuestionChiffree {
    domaine_id: i64,
    niveau: u32,
    enonce: crypto::Chiffre,
    correction: Option<crypto::Chiffre>,
}

#[derive(Serialize, Deserialize)]
struct Contenu {
    format: u16,
    id_paquet: [u8; 16],
    version: u32,
    type_paquet: TypePaquet,
    titre: String,
    cree_le: String,
    reglages: ReglagesPaquet,
    domaines: Vec<DomainePaquet>,
    cle_paquet: crypto::Chiffre,
    /// Clé publique X25519 du Concepteur, pour sceller les résultats d'examen.
    cle_resultats: [u8; 32],
    questions: Vec<QuestionChiffree>,
}

#[derive(Serialize, Deserialize)]
struct ImageClaire {
    nom: String,
    png: bool,
    donnees: Vec<u8>,
}

#[derive(Serialize, Deserialize)]
struct PropositionClaire {
    id: i64,
    texte: String,
    images: Vec<ImageClaire>,
}

#[derive(Serialize, Deserialize)]
struct EnonceClair {
    enonce: String,
    multiple: bool,
    images: Vec<ImageClaire>,
    propositions: Vec<PropositionClaire>,
}

#[derive(Serialize, Deserialize)]
struct CorrectionClaire {
    bonnes: Vec<i64>,
    explication: Option<String>,
}

const USAGE_ENONCES: &str = "qcm enonces v1";
const USAGE_CORRECTIONS: &str = "qcm corrections v1";

/// Données authentifiées d'un bloc : on ne peut pas déplacer un bloc d'une question ou
/// d'un paquet à l'autre.
fn contexte(id_paquet: &[u8; 16], index: usize, quoi: &str) -> Vec<u8> {
    [
        id_paquet.as_slice(),
        &(index as u64).to_le_bytes(),
        quoi.as_bytes(),
    ]
    .concat()
}

fn image_claire(i: &Image) -> ImageClaire {
    ImageClaire {
        nom: i.nom.clone(),
        png: i.format == FormatImage::Png,
        donnees: i.donnees.clone(),
    }
}

fn image_depuis(i: ImageClaire) -> Image {
    Image {
        id: None,
        nom: i.nom,
        format: if i.png {
            FormatImage::Png
        } else {
            FormatImage::Jpeg
        },
        donnees: i.donnees,
    }
}

/// Empreinte SHA-256 d'un fichier, en hexadécimal.
pub fn empreinte(octets: &[u8]) -> String {
    Sha256::digest(octets)
        .iter()
        .map(|o| format!("{o:02x}"))
        .collect()
}

// ------------------------------------------------------------------- export

/// Ce que le Concepteur choisit au moment d'exporter.
#[derive(Debug, Clone)]
pub struct OptionsExport {
    pub type_paquet: TypePaquet,
    pub version: u32,
    pub titre: String,
    /// Date de création affichée par le Candidat (AAAA-MM-JJ HH:MM).
    pub cree_le: String,
    pub reglages: Reglages,
}

/// Le corrigé d'un paquet, conservé par le Concepteur pour corriger les copies d'examen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Corrige {
    pub id_paquet: [u8; 16],
    pub version: u32,
    /// Pour chaque question du paquet, dans l'ordre : son identifiant dans la base du
    /// Concepteur et les numéros des bonnes propositions dans le paquet.
    pub questions: Vec<(i64, Vec<i64>)>,
}

impl Corrige {
    pub fn vers_octets(&self) -> Vec<u8> {
        postcard::to_stdvec(self).expect("sérialisation en mémoire")
    }

    pub fn depuis_octets(octets: &[u8]) -> Result<Self, ErreurPaquet> {
        postcard::from_bytes(octets).map_err(|_| ErreurPaquet::Illisible)
    }
}

/// Identifiant d'un paquet en hexadécimal.
pub fn id_hex(id: &[u8; 16]) -> String {
    id.iter().map(|o| format!("{o:02x}")).collect()
}

/// Le fichier produit et son corrigé.
pub struct Export {
    pub fichier: Vec<u8>,
    pub corrige: Corrige,
}

/// Fabrique un paquet chiffré et signé à partir de questions lues dans la base.
///
/// Les propositions de chaque question sont mélangées et renumérotées : leur identifiant
/// dans le paquet ne révèle rien de l'ordre de saisie.
pub fn exporter(
    questions: &[Question],
    domaines: &[Domaine],
    options: &OptionsExport,
    identite: &Identite,
) -> Result<Export, ErreurPaquet> {
    if questions.is_empty() {
        return Err(ErreurPaquet::Vide);
    }
    let mut id_paquet = [0u8; 16];
    OsRng.fill_bytes(&mut id_paquet);
    let mut cle_paquet = Zeroizing::new([0u8; 32]);
    OsRng.fill_bytes(cle_paquet.as_mut());
    let cle_enonces = crypto::deriver(cle_paquet.as_ref(), &id_paquet, USAGE_ENONCES);
    let cle_corrections = crypto::deriver(cle_paquet.as_ref(), &id_paquet, USAGE_CORRECTIONS);
    let mut rng = rand::rng();

    let utilises: BTreeSet<i64> = questions.iter().map(|q| q.domaine_id).collect();
    let mut chiffrees = Vec::with_capacity(questions.len());
    let mut corrige = Corrige {
        id_paquet,
        version: options.version,
        questions: Vec::with_capacity(questions.len()),
    };
    for (index, q) in questions.iter().enumerate() {
        valider(q).map_err(|e| ErreurPaquet::QuestionInvalide {
            id: q.id.unwrap_or_default(),
            raison: e
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(" "),
        })?;
        let mut ordre: Vec<usize> = (0..q.reponses.len()).collect();
        ordre.shuffle(&mut rng);
        let propositions: Vec<PropositionClaire> = ordre
            .iter()
            .enumerate()
            .map(|(nouvel_id, &i)| PropositionClaire {
                id: nouvel_id as i64,
                texte: q.reponses[i].texte.clone(),
                images: q.reponses[i].images.iter().map(image_claire).collect(),
            })
            .collect();
        let bonnes: Vec<i64> = ordre
            .iter()
            .enumerate()
            .filter(|(_, &i)| q.reponses[i].correcte)
            .map(|(nouvel_id, _)| nouvel_id as i64)
            .collect();
        corrige
            .questions
            .push((q.id.unwrap_or_default(), bonnes.clone()));
        let enonce = EnonceClair {
            enonce: q.enonce.clone(),
            multiple: q.type_question == TypeQuestion::Multiple,
            images: q.images.iter().map(image_claire).collect(),
            propositions,
        };
        let enonce =
            Zeroizing::new(postcard::to_stdvec(&enonce).expect("sérialisation en mémoire"));
        let correction = (options.type_paquet == TypePaquet::Entrainement).then(|| {
            let clair = Zeroizing::new(
                postcard::to_stdvec(&CorrectionClaire {
                    bonnes,
                    explication: q.explication.clone(),
                })
                .expect("sérialisation en mémoire"),
            );
            crypto::chiffrer(
                &cle_corrections,
                &contexte(&id_paquet, index, "correction"),
                &clair,
            )
        });
        chiffrees.push(QuestionChiffree {
            domaine_id: q.domaine_id,
            niveau: q.niveau,
            enonce: crypto::chiffrer(
                &cle_enonces,
                &contexte(&id_paquet, index, "enonce"),
                &enonce,
            ),
            correction,
        });
    }

    let contenu = Contenu {
        format: FORMAT,
        id_paquet,
        version: options.version,
        type_paquet: options.type_paquet,
        titre: options.titre.clone(),
        cree_le: options.cree_le.clone(),
        reglages: ReglagesPaquet {
            correction_immediate: options.reglages.mode == ModeCorrection::Immediate,
            duree_minutes: options
                .reglages
                .duree
                .map(|d| (d.as_secs() / 60).max(1) as u32),
            afficher_corrige: options.reglages.afficher_corrige,
        },
        domaines: domaines
            .iter()
            .filter(|d| utilises.contains(&d.id))
            .map(|d| DomainePaquet {
                id: d.id,
                nom: d.nom.clone(),
            })
            .collect(),
        cle_paquet: crypto::chiffrer(&identite.distribution, &id_paquet, cle_paquet.as_ref()),
        cle_resultats: identite.cle_publique_resultats(),
        questions: chiffrees,
    };

    let mut fichier = MAGIQUE.to_vec();
    fichier.extend(postcard::to_stdvec(&contenu).expect("sérialisation en mémoire"));
    let signature = identite.signature.sign(&fichier);
    fichier.extend_from_slice(&signature.to_bytes());
    Ok(Export { fichier, corrige })
}

// ---------------------------------------------------------------- ouverture

/// Correction d'une question du paquet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CorrectionPaquet {
    pub bonnes: Vec<i64>,
    pub explication: Option<String>,
}

/// Un paquet vérifié, prêt à être utilisé. Rien n'est déchiffré à l'avance :
/// chaque énoncé et chaque correction l'est seulement quand on le demande.
pub struct PaquetOuvert {
    contenu: Contenu,
    cle_enonces: Zeroizing<[u8; 32]>,
    cle_corrections: Zeroizing<[u8; 32]>,
}

impl PaquetOuvert {
    /// Vérifie la signature puis ouvre la clé du paquet avec les clés de l'organisation.
    pub fn ouvrir(fichier: &[u8], cles: &ClesCandidat) -> Result<Self, ErreurPaquet> {
        if fichier.len() < MAGIQUE.len() + TAILLE_SIGNATURE || !fichier.starts_with(MAGIQUE) {
            return Err(ErreurPaquet::PasUnPaquet);
        }
        let (signe, signature) = fichier.split_at(fichier.len() - TAILLE_SIGNATURE);
        let signature =
            Signature::from_slice(signature).map_err(|_| ErreurPaquet::SignatureInvalide)?;
        cles.cle_verification()?
            .verify_strict(signe, &signature)
            .map_err(|_| ErreurPaquet::SignatureInvalide)?;

        let corps = &signe[MAGIQUE.len()..];
        // Lire d'abord le numéro de format, pour un message clair si le paquet est trop récent.
        let format: u16 = postcard::take_from_bytes::<u16>(corps)
            .map_err(|_| ErreurPaquet::Illisible)?
            .0;
        if format != FORMAT {
            return Err(ErreurPaquet::FormatInconnu(format));
        }
        let contenu: Contenu = postcard::from_bytes(corps).map_err(|_| ErreurPaquet::Illisible)?;
        let cle_paquet =
            crypto::dechiffrer(&cles.distribution, &contenu.id_paquet, &contenu.cle_paquet)?;
        let cle_enonces = crypto::deriver(&cle_paquet, &contenu.id_paquet, USAGE_ENONCES);
        let cle_corrections = crypto::deriver(&cle_paquet, &contenu.id_paquet, USAGE_CORRECTIONS);
        Ok(PaquetOuvert {
            contenu,
            cle_enonces,
            cle_corrections,
        })
    }

    pub fn id(&self) -> [u8; 16] {
        self.contenu.id_paquet
    }

    pub fn type_paquet(&self) -> TypePaquet {
        self.contenu.type_paquet
    }

    pub fn version(&self) -> u32 {
        self.contenu.version
    }

    pub fn titre(&self) -> &str {
        &self.contenu.titre
    }

    pub fn cree_le(&self) -> &str {
        &self.contenu.cree_le
    }

    pub fn domaines(&self) -> &[DomainePaquet] {
        &self.contenu.domaines
    }

    pub fn nombre_questions(&self) -> usize {
        self.contenu.questions.len()
    }

    /// Clé publique sur laquelle sceller les résultats d'un examen.
    pub fn cle_resultats(&self) -> [u8; 32] {
        self.contenu.cle_resultats
    }

    /// Réglages décidés par le Concepteur pour ce paquet.
    pub fn reglages(&self) -> Reglages {
        let r = &self.contenu.reglages;
        Reglages {
            mode: if r.correction_immediate && self.type_paquet() == TypePaquet::Entrainement {
                ModeCorrection::Immediate
            } else {
                ModeCorrection::AlaFin
            },
            duree: r
                .duree_minutes
                .map(|m| Duration::from_secs(u64::from(m) * 60)),
            afficher_corrige: r.afficher_corrige && self.type_paquet() == TypePaquet::Entrainement,
        }
    }

    /// Rangs des questions d'un domaine dans une tranche de niveaux.
    pub fn disponibles(&self, domaine_id: i64, niveau_min: u32, niveau_max: u32) -> Vec<usize> {
        self.contenu
            .questions
            .iter()
            .enumerate()
            .filter(|(_, q)| {
                q.domaine_id == domaine_id && (niveau_min..=niveau_max).contains(&q.niveau)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Niveaux présents pour un domaine, du plus petit au plus grand.
    pub fn niveaux(&self, domaine_id: i64) -> Vec<u32> {
        let n: BTreeSet<u32> = self
            .contenu
            .questions
            .iter()
            .filter(|q| q.domaine_id == domaine_id)
            .map(|q| q.niveau)
            .collect();
        n.into_iter().collect()
    }

    /// Tire une série sans doublon ; renvoie les rangs des questions dans le paquet.
    pub fn tirer<R: Rng + ?Sized>(
        &self,
        critere: &CritereSerie,
        rng: &mut R,
    ) -> Result<Vec<usize>, ErreurTirage> {
        critere.verifier()?;
        let rangs: Vec<i64> = self
            .disponibles(critere.domaine_id, critere.niveau_min, critere.niveau_max)
            .into_iter()
            .map(|i| i as i64)
            .collect();
        Ok(tirage::tirer(&rangs, critere.nombre, rng)?
            .into_iter()
            .map(|i| i as usize)
            .collect())
    }

    fn bloc(&self, rang: usize) -> Result<&QuestionChiffree, ErreurPaquet> {
        self.contenu
            .questions
            .get(rang)
            .ok_or(ErreurPaquet::QuestionInconnue(rang + 1))
    }

    /// Déchiffre l'énoncé et les propositions d'une question, sans sa correction.
    pub fn question(&self, rang: usize) -> Result<QuestionCandidat, ErreurPaquet> {
        let bloc = self.bloc(rang)?;
        let clair = crypto::dechiffrer(
            &self.cle_enonces,
            &contexte(&self.contenu.id_paquet, rang, "enonce"),
            &bloc.enonce,
        )?;
        let e: EnonceClair = postcard::from_bytes(&clair).map_err(|_| ErreurPaquet::Illisible)?;
        Ok(QuestionCandidat {
            enonce: e.enonce,
            type_question: if e.multiple {
                TypeQuestion::Multiple
            } else {
                TypeQuestion::Unique
            },
            images: e.images.into_iter().map(image_depuis).collect(),
            propositions: e
                .propositions
                .into_iter()
                .map(|p| PropositionCandidat {
                    id: p.id,
                    texte: p.texte,
                    images: p.images.into_iter().map(image_depuis).collect(),
                })
                .collect(),
        })
    }

    /// Déchiffre la correction d'une question ; `None` pour un paquet « examen ».
    pub fn correction(&self, rang: usize) -> Result<Option<CorrectionPaquet>, ErreurPaquet> {
        let bloc = self.bloc(rang)?;
        let Some(chiffre) = &bloc.correction else {
            return Ok(None);
        };
        let clair = crypto::dechiffrer(
            &self.cle_corrections,
            &contexte(&self.contenu.id_paquet, rang, "correction"),
            chiffre,
        )?;
        let c: CorrectionClaire =
            postcard::from_bytes(&clair).map_err(|_| ErreurPaquet::Illisible)?;
        Ok(Some(CorrectionPaquet {
            bonnes: c.bonnes,
            explication: c.explication,
        }))
    }
}

#[cfg(test)]
mod tests;
