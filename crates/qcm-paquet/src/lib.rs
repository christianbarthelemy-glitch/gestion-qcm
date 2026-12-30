//! Paquet `.qcmp` : les questions transmises du Concepteur au logiciel Candidat, protégées
//! par un mot de passe.
//!
//! Structure du fichier :
//!
//! ```text
//! "QCMP" | enveloppe (postcard) : format, sel, coût, témoin, contenu, sceau
//! ```
//!
//! Le mot de passe donne une clé maîtresse (Argon2id, avec le sel du paquet). Le témoin
//! permet de dire « mot de passe incorrect » ; le sceau (HMAC-SHA256) refuse tout fichier
//! modifié. Le contenu garde en clair ce qu'il faut pour tirer une série (domaines, niveau de
//! chaque question, réglages). Chaque énoncé et chaque correction est chiffré séparément en
//! AES-256-GCM. Un paquet « examen » ne contient aucune correction.
//!
//! Avec des sons ou des vidéos (format 4), la taille de l'enveloppe la précède et les médias,
//! chiffrés chacun à part, la suivent :
//!
//! ```text
//! "QCMP" | 4 | taille de l'enveloppe (u64) | enveloppe | média | média | …
//! ```
//!
//! Le Candidat ne garde en mémoire que le début du fichier et lit chaque média à la demande.
//! Un paquet sans média reste au format 3, que la version 0.7 du Candidat sait lire.

mod crypto;
mod resultats;

use std::collections::BTreeSet;
use std::io::{Read, Seek, SeekFrom, Write};
use std::time::Duration;

use rand::seq::SliceRandom;
use rand::Rng;
use rand_core::{OsRng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use qcm_core::{
    tirage, valider, CritereSerie, Domaine, ErreurTirage, FormatImage, FormatMedia, Image, Media,
    ModeCorrection, PropositionCandidat, Question, QuestionCandidat, Reglages, TypeQuestion,
};

pub use resultats::{corriger, Copie, ReponseCopie, ResultatCorrige};

const MAGIQUE: &[u8; 4] = b"QCMP";
/// Format des paquets sans média.
const FORMAT: u16 = 3;
/// Format des paquets avec médias.
const FORMAT_MEDIAS: u16 = 4;
/// « QCMP », le numéro de format (un octet) et la taille de l'enveloppe.
const PREAMBULE_MEDIAS: usize = 4 + 1 + 8;
/// Longueur minimale d'un mot de passe de paquet.
pub const MOT_DE_PASSE_MIN: usize = 8;

/// Clé maîtresse d'un paquet, tirée de son mot de passe. Le logiciel Candidat la conserve
/// pour rouvrir le paquet sans redemander le mot de passe ; le Concepteur, pour lire les
/// copies d'examen.
#[derive(Clone, PartialEq, Eq)]
pub struct CleSecrete(Zeroizing<[u8; 32]>);

impl CleSecrete {
    pub fn octets(&self) -> &[u8; 32] {
        &self.0
    }

    pub fn depuis_octets(octets: &[u8]) -> Option<Self> {
        let octets: [u8; 32] = octets.try_into().ok()?;
        Some(CleSecrete(Zeroizing::new(octets)))
    }
}

impl std::fmt::Debug for CleSecrete {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CleSecrete(…)")
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErreurPaquet {
    #[error("ce fichier n'est pas un paquet de QCM")]
    PasUnPaquet,
    #[error("ce paquet a été produit par une version plus récente du Concepteur (format {0})")]
    FormatInconnu(u16),
    #[error("ce paquet a été produit par une version plus ancienne du Concepteur : exportez-le à nouveau")]
    FormatAncien(u16),
    #[error("le paquet est illisible ou incomplet")]
    Illisible,
    #[error("mot de passe incorrect")]
    MotDePasseIncorrect,
    #[error("le mot de passe doit compter au moins {MOT_DE_PASSE_MIN} caractères")]
    MotDePasseTropCourt,
    #[error("le fichier a été modifié ou endommagé")]
    Altere,
    #[error("la question n° {0} n'existe pas dans ce paquet")]
    QuestionInconnue(usize),
    #[error("aucune question active à exporter")]
    Vide,
    #[error("ce fichier n'est pas une copie d'examen")]
    PasUneCopie,
    #[error("cette copie ne peut pas être ouverte avec la clé de ce paquet")]
    CopieEtrangere,
    #[error("cette copie ne correspond pas à ce paquet")]
    CorrigeIncorrect,
    #[error("la question n° {id} n'est pas valide : {raison}")]
    QuestionInvalide { id: i64, raison: String },
    #[error("le média n° {0} n'existe pas dans ce paquet")]
    MediaInconnu(usize),
    #[error("impossible de lire le média « {nom} » : {raison}")]
    MediaIllisible { nom: String, raison: String },
    #[error("impossible d'écrire le paquet : {0}")]
    Ecriture(String),
    #[error("impossible de lire le paquet : {0}")]
    Lecture(String),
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
    /// Type de questions imposé par le Concepteur (vrai : réponses multiples).
    type_impose: Option<bool>,
}

#[derive(Serialize, Deserialize)]
struct QuestionChiffree {
    domaine_id: i64,
    niveau: u32,
    /// Le type est en clair pour tirer une série d'un seul type sans rien déchiffrer.
    multiple: bool,
    enonce: crypto::Chiffre,
    correction: Option<crypto::Chiffre>,
}

#[derive(Serialize, Deserialize)]
struct Enveloppe {
    format: u16,
    sel: [u8; 16],
    cout: crypto::Cout,
    /// Un petit bloc chiffré qui dit si le mot de passe est le bon.
    temoin: crypto::Chiffre,
    contenu: Vec<u8>,
    sceau: [u8; 32],
}

#[derive(Serialize, Deserialize)]
struct Contenu {
    id_paquet: [u8; 16],
    version: u32,
    type_paquet: TypePaquet,
    titre: String,
    cree_le: String,
    reglages: ReglagesPaquet,
    domaines: Vec<DomainePaquet>,
    questions: Vec<QuestionChiffree>,
}

/// Où trouver un média chiffré, à partir de la fin de l'enveloppe. Rien ici ne dit à quelle
/// question ou proposition il appartient : c'est écrit, chiffré, avec l'énoncé.
#[derive(Serialize, Deserialize)]
struct Bloc {
    nonce: [u8; 12],
    debut: u64,
    longueur: u64,
}

/// Le contenu d'un paquet avec médias.
#[derive(Serialize, Deserialize)]
struct ContenuMedias {
    contenu: Contenu,
    blocs: Vec<Bloc>,
}

/// Un média d'une question. Son nom de fichier n'est pas transmis : il pourrait trahir la
/// bonne réponse.
#[derive(Serialize, Deserialize)]
struct MediaClair {
    /// `None` : il accompagne l'énoncé.
    proposition: Option<i64>,
    mime: String,
    bloc: u32,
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

const USAGE_ENONCES: &str = "qcm enonces v2";
const USAGE_CORRECTIONS: &str = "qcm corrections v2";
const USAGE_MEDIAS: &str = "qcm medias v2";
const USAGE_TEMOIN: &str = "qcm temoin v2";
const USAGE_SCEAU: &str = "qcm sceau v2";
pub(crate) const USAGE_COPIES: &str = "qcm copies v2";
const TEMOIN: &[u8] = b"QCM";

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
    let mut e = Empreinte::default();
    e.ajouter(octets);
    e.fin()
}

/// Empreinte calculée au fil de l'écriture d'un fichier.
#[derive(Default)]
pub struct Empreinte(Sha256);

impl Empreinte {
    pub fn ajouter(&mut self, octets: &[u8]) {
        self.0.update(octets);
    }

    pub fn fin(self) -> String {
        let octets = self.0.finalize();
        octets.iter().map(|o| format!("{o:02x}")).collect()
    }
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
    /// Type de questions imposé dans chaque série ; `None` : au choix du candidat.
    pub type_questions: Option<TypeQuestion>,
}

/// Le corrigé d'un paquet, conservé par le Concepteur pour corriger les copies d'examen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Corrige {
    pub id_paquet: [u8; 16],
    pub version: u32,
    /// Pour chaque question du paquet, dans l'ordre : son identifiant dans la base du
    /// Concepteur et les numéros des bonnes propositions dans le paquet.
    pub questions: Vec<(i64, Vec<i64>)>,
    /// Clé maîtresse du paquet, pour ouvrir les copies d'examen sans le mot de passe.
    pub cle: [u8; 32],
}

impl Corrige {
    pub fn cle_secrete(&self) -> CleSecrete {
        CleSecrete(Zeroizing::new(self.cle))
    }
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

/// Fabrique un paquet en mémoire. Les médias doivent être fournis avec leur contenu.
pub fn exporter(
    questions: &[Question],
    domaines: &[Domaine],
    options: &OptionsExport,
    mot_de_passe: &str,
) -> Result<Export, ErreurPaquet> {
    let mut fichier = Vec::new();
    let corrige = exporter_vers(
        questions,
        domaines,
        options,
        mot_de_passe,
        &mut |m| m.donnees.clone().ok_or_else(|| "contenu absent".to_owned()),
        &mut fichier,
    )?;
    Ok(Export { fichier, corrige })
}

/// Écrit dans `sortie` un paquet chiffré par `mot_de_passe`, à partir de questions lues dans la
/// base. `lire_media` donne le contenu d'un média : ils sont lus et chiffrés un par un.
///
/// Les propositions de chaque question sont mélangées et renumérotées : leur identifiant
/// dans le paquet ne révèle rien de l'ordre de saisie.
pub fn exporter_vers(
    questions: &[Question],
    domaines: &[Domaine],
    options: &OptionsExport,
    mot_de_passe: &str,
    lire_media: &mut dyn FnMut(&Media) -> Result<Vec<u8>, String>,
    sortie: &mut dyn Write,
) -> Result<Corrige, ErreurPaquet> {
    if questions.is_empty() {
        return Err(ErreurPaquet::Vide);
    }
    if mot_de_passe.chars().count() < MOT_DE_PASSE_MIN {
        return Err(ErreurPaquet::MotDePasseTropCourt);
    }
    let mut id_paquet = [0u8; 16];
    OsRng.fill_bytes(&mut id_paquet);
    let mut sel = [0u8; 16];
    OsRng.fill_bytes(&mut sel);
    let maitre = crypto::cle_du_mot_de_passe(mot_de_passe, &sel, crypto::COUT)?;
    let cle_enonces = crypto::deriver(maitre.as_ref(), &sel, USAGE_ENONCES);
    let cle_corrections = crypto::deriver(maitre.as_ref(), &sel, USAGE_CORRECTIONS);
    let mut rng = rand::rng();
    let avec_medias = questions
        .iter()
        .any(|q| !q.medias.is_empty() || q.reponses.iter().any(|r| !r.medias.is_empty()));
    let mut blocs: Vec<Bloc> = Vec::new();
    let mut medias: Vec<&Media> = Vec::new();

    let utilises: BTreeSet<i64> = questions.iter().map(|q| q.domaine_id).collect();
    let mut chiffrees = Vec::with_capacity(questions.len());
    let mut corrige = Corrige {
        id_paquet,
        version: options.version,
        questions: Vec::with_capacity(questions.len()),
        cle: *maitre,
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
        let mut enonce =
            Zeroizing::new(postcard::to_stdvec(&enonce).expect("sérialisation en mémoire"));
        if avec_medias {
            let mut joints = Vec::new();
            let propositions = ordre
                .iter()
                .enumerate()
                .map(|(id, &i)| (Some(id as i64), &q.reponses[i].medias));
            for (proposition, liste) in std::iter::once((None, &q.medias)).chain(propositions) {
                for m in liste {
                    joints.push(MediaClair {
                        proposition,
                        mime: m.format.mime().into(),
                        bloc: blocs.len() as u32,
                    });
                    blocs.push(Bloc {
                        nonce: crypto::nouveau_nonce(),
                        debut: blocs.last().map_or(0, |b| b.debut + b.longueur),
                        longueur: (m.taille + crypto::SURPLUS) as u64,
                    });
                    medias.push(m);
                }
            }
            enonce.extend(postcard::to_stdvec(&joints).expect("sérialisation en mémoire"));
        }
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
            multiple: q.type_question == TypeQuestion::Multiple,
            enonce: crypto::chiffrer(
                &cle_enonces,
                &contexte(&id_paquet, index, "enonce"),
                &enonce,
            ),
            correction,
        });
    }

    let contenu = Contenu {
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
            type_impose: options.type_questions.map(|t| t == TypeQuestion::Multiple),
        },
        domaines: domaines
            .iter()
            .filter(|d| utilises.contains(&d.id))
            .map(|d| DomainePaquet {
                id: d.id,
                nom: d.nom.clone(),
            })
            .collect(),
        questions: chiffrees,
    };
    let nonces: Vec<[u8; 12]> = blocs.iter().map(|b| b.nonce).collect();
    let (format, contenu) = if avec_medias {
        let contenu = ContenuMedias { contenu, blocs };
        (FORMAT_MEDIAS, postcard::to_stdvec(&contenu))
    } else {
        (FORMAT, postcard::to_stdvec(&contenu))
    };
    let contenu = contenu.expect("sérialisation en mémoire");
    let enveloppe = Enveloppe {
        format,
        sel,
        cout: crypto::COUT,
        temoin: crypto::chiffrer(
            &crypto::deriver(maitre.as_ref(), &sel, USAGE_TEMOIN),
            &sel,
            TEMOIN,
        ),
        sceau: crypto::sceau(
            &crypto::deriver(maitre.as_ref(), &sel, USAGE_SCEAU),
            &contenu,
        ),
        contenu,
    };
    let enveloppe = postcard::to_stdvec(&enveloppe).expect("sérialisation en mémoire");
    let mut ecrire = |octets: &[u8]| {
        sortie
            .write_all(octets)
            .map_err(|e| ErreurPaquet::Ecriture(e.to_string()))
    };
    ecrire(MAGIQUE)?;
    if avec_medias {
        ecrire(&[FORMAT_MEDIAS as u8])?;
        ecrire(&(enveloppe.len() as u64).to_le_bytes())?;
    }
    ecrire(&enveloppe)?;
    let cle_medias = crypto::deriver(maitre.as_ref(), &sel, USAGE_MEDIAS);
    for (index, (m, nonce)) in medias.into_iter().zip(nonces).enumerate() {
        let illisible = |raison| ErreurPaquet::MediaIllisible {
            nom: m.nom.clone(),
            raison,
        };
        let clair = lire_media(m).map_err(illisible)?;
        if clair.len() != m.taille {
            return Err(illisible("son contenu a changé".into()));
        }
        let contexte = contexte(&id_paquet, index, "media");
        ecrire(&crypto::chiffrer_avec_nonce(&cle_medias, nonce, &contexte, &clair).donnees)?;
    }
    Ok(corrige)
}

// ---------------------------------------------------------------- ouverture

fn lire_enveloppe(fichier: &[u8]) -> Result<Enveloppe, ErreurPaquet> {
    let corps = fichier
        .strip_prefix(MAGIQUE.as_slice())
        .ok_or(ErreurPaquet::PasUnPaquet)?;
    // Le numéro de format d'abord, pour un message clair si le paquet est trop récent.
    let (format, _) =
        postcard::take_from_bytes::<u16>(corps).map_err(|_| ErreurPaquet::PasUnPaquet)?;
    if format < FORMAT {
        return Err(ErreurPaquet::FormatAncien(format));
    }
    if format > FORMAT_MEDIAS {
        return Err(ErreurPaquet::FormatInconnu(format));
    }
    let enveloppe = if format == FORMAT_MEDIAS {
        taille_enveloppe(fichier)
            .and_then(|t| fichier[PREAMBULE_MEDIAS..].get(..t))
            .ok_or(ErreurPaquet::Illisible)?
    } else {
        corps
    };
    postcard::from_bytes(enveloppe).map_err(|_| ErreurPaquet::Illisible)
}

/// Taille de l'enveloppe annoncée au début d'un paquet avec médias.
fn taille_enveloppe(debut: &[u8]) -> Option<usize> {
    let taille = debut.get(PREAMBULE_MEDIAS - 8..PREAMBULE_MEDIAS)?;
    usize::try_from(u64::from_le_bytes(taille.try_into().ok()?)).ok()
}

/// Lit le début d'un paquet, sans ses médias : de quoi l'ouvrir et tirer des séries.
pub fn lire_tete(source: &mut impl Read) -> std::io::Result<Vec<u8>> {
    let mut tete = Vec::new();
    source
        .take(PREAMBULE_MEDIAS as u64)
        .read_to_end(&mut tete)?;
    let avec_medias =
        tete.starts_with(MAGIQUE) && tete.get(MAGIQUE.len()) == Some(&(FORMAT_MEDIAS as u8));
    match taille_enveloppe(&tete).filter(|_| avec_medias) {
        Some(taille) => source.take(taille as u64).read_to_end(&mut tete)?,
        None => source.read_to_end(&mut tete)?,
    };
    Ok(tete)
}

/// Position des médias dans un paquet dont l'enveloppe a pu être lue.
fn debut_blocs(fichier: &[u8]) -> u64 {
    (PREAMBULE_MEDIAS + taille_enveloppe(fichier).unwrap_or_default()) as u64
}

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
    /// `None` : paquet sans média.
    blocs: Option<Vec<Bloc>>,
    /// Position des médias dans le fichier.
    debut_blocs: u64,
    cle_medias: Zeroizing<[u8; 32]>,
    cle: CleSecrete,
    cle_enonces: Zeroizing<[u8; 32]>,
    cle_corrections: Zeroizing<[u8; 32]>,
}

impl PaquetOuvert {
    /// Ouvre un paquet avec son mot de passe. Le début du fichier suffit (voir [`lire_tete`]) ;
    /// les médias se vérifient à part avec [`PaquetOuvert::verifier_medias`].
    pub fn ouvrir(fichier: &[u8], mot_de_passe: &str) -> Result<Self, ErreurPaquet> {
        let enveloppe = lire_enveloppe(fichier)?;
        let maitre = crypto::cle_du_mot_de_passe(mot_de_passe, &enveloppe.sel, enveloppe.cout)?;
        Self::avec_maitre(enveloppe, debut_blocs(fichier), CleSecrete(maitre))
    }

    /// Rouvre un paquet avec la clé retenue lors d'une première ouverture.
    pub fn ouvrir_avec_cle(fichier: &[u8], cle: &CleSecrete) -> Result<Self, ErreurPaquet> {
        Self::avec_maitre(lire_enveloppe(fichier)?, debut_blocs(fichier), cle.clone())
    }

    fn avec_maitre(
        enveloppe: Enveloppe,
        debut_blocs: u64,
        cle: CleSecrete,
    ) -> Result<Self, ErreurPaquet> {
        let sel = enveloppe.sel;
        let maitre = cle.octets();
        crypto::dechiffrer(
            &crypto::deriver(maitre, &sel, USAGE_TEMOIN),
            &sel,
            &enveloppe.temoin,
        )
        .map_err(|_| ErreurPaquet::MotDePasseIncorrect)?;
        if !crypto::verifier_sceau(
            &crypto::deriver(maitre, &sel, USAGE_SCEAU),
            &enveloppe.contenu,
            &enveloppe.sceau,
        ) {
            return Err(ErreurPaquet::Altere);
        }
        let illisible = |_| ErreurPaquet::Illisible;
        let (contenu, blocs) = if enveloppe.format == FORMAT_MEDIAS {
            let c: ContenuMedias = postcard::from_bytes(&enveloppe.contenu).map_err(illisible)?;
            (c.contenu, Some(c.blocs))
        } else {
            (
                postcard::from_bytes(&enveloppe.contenu).map_err(illisible)?,
                None,
            )
        };
        Ok(PaquetOuvert {
            contenu,
            blocs,
            debut_blocs,
            cle_medias: crypto::deriver(maitre, &sel, USAGE_MEDIAS),
            cle_enonces: crypto::deriver(maitre, &sel, USAGE_ENONCES),
            cle_corrections: crypto::deriver(maitre, &sel, USAGE_CORRECTIONS),
            cle,
        })
    }

    /// Clé à conserver pour rouvrir ce paquet sans son mot de passe.
    pub fn cle(&self) -> &CleSecrete {
        &self.cle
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

    /// Type de questions imposé par le Concepteur dans chaque série, s'il y en a un.
    pub fn type_impose(&self) -> Option<TypeQuestion> {
        self.contenu.reglages.type_impose.map(|m| {
            if m {
                TypeQuestion::Multiple
            } else {
                TypeQuestion::Unique
            }
        })
    }

    /// Rangs des questions d'un domaine dans une tranche de niveaux, d'un type donné s'il est
    /// précisé. Le type imposé par le paquet l'emporte toujours.
    pub fn disponibles(
        &self,
        domaine_id: i64,
        niveau_min: u32,
        niveau_max: u32,
        type_question: Option<TypeQuestion>,
    ) -> Vec<usize> {
        let multiple = self
            .type_impose()
            .or(type_question)
            .map(|t| t == TypeQuestion::Multiple);
        self.contenu
            .questions
            .iter()
            .enumerate()
            .filter(|(_, q)| {
                q.domaine_id == domaine_id
                    && (niveau_min..=niveau_max).contains(&q.niveau)
                    && multiple.map_or(true, |m| q.multiple == m)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// Niveaux présents pour un domaine (avec le type imposé, s'il y en a un), du plus petit au
    /// plus grand.
    pub fn niveaux(&self, domaine_id: i64) -> Vec<u32> {
        let n: BTreeSet<u32> = self
            .contenu
            .questions
            .iter()
            .filter(|q| q.domaine_id == domaine_id)
            .filter(|q| {
                self.type_impose()
                    .map_or(true, |t| q.multiple == (t == TypeQuestion::Multiple))
            })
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
            .disponibles(
                critere.domaine_id,
                critere.niveau_min,
                critere.niveau_max,
                critere.type_question,
            )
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
        let illisible = |_| ErreurPaquet::Illisible;
        let (e, suite): (EnonceClair, _) = postcard::take_from_bytes(&clair).map_err(illisible)?;
        let joints: Vec<MediaClair> = match &self.blocs {
            Some(_) => postcard::from_bytes(suite).map_err(illisible)?,
            None => Vec::new(),
        };
        let medias = |proposition: Option<i64>| -> Result<Vec<Media>, ErreurPaquet> {
            joints
                .iter()
                .filter(|m| m.proposition == proposition)
                .map(|m| self.media_depuis(m))
                .collect()
        };
        Ok(QuestionCandidat {
            medias: medias(None)?,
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
                .map(|p| {
                    Ok(PropositionCandidat {
                        medias: medias(Some(p.id))?,
                        id: p.id,
                        texte: p.texte,
                        images: p.images.into_iter().map(image_depuis).collect(),
                    })
                })
                .collect::<Result<_, ErreurPaquet>>()?,
        })
    }

    /// Description d'un média ; son identifiant est son rang, à donner à [`Self::media`].
    fn media_depuis(&self, m: &MediaClair) -> Result<Media, ErreurPaquet> {
        let bloc = self.bloc_media(m.bloc as usize)?;
        Ok(Media {
            id: Some(i64::from(m.bloc)),
            nom: String::new(),
            format: FormatMedia::depuis_mime(&m.mime).ok_or(ErreurPaquet::Illisible)?,
            taille: (bloc.longueur as usize).saturating_sub(crypto::SURPLUS),
            donnees: None,
        })
    }

    fn bloc_media(&self, rang: usize) -> Result<&Bloc, ErreurPaquet> {
        self.blocs
            .as_ref()
            .and_then(|b| b.get(rang))
            .ok_or(ErreurPaquet::MediaInconnu(rang + 1))
    }

    /// Lit et déchiffre un média dans le fichier du paquet.
    pub fn media(
        &self,
        rang: usize,
        fichier: &mut (impl Read + Seek),
    ) -> Result<Zeroizing<Vec<u8>>, ErreurPaquet> {
        let bloc = self.bloc_media(rang)?;
        let mut donnees = Vec::new();
        fichier
            .seek(SeekFrom::Start(self.debut_blocs + bloc.debut))
            .and_then(|_| fichier.take(bloc.longueur).read_to_end(&mut donnees))
            .map_err(|e| ErreurPaquet::Lecture(e.to_string()))?;
        crypto::dechiffrer(
            &self.cle_medias,
            &contexte(&self.contenu.id_paquet, rang, "media"),
            &crypto::Chiffre {
                nonce: bloc.nonce,
                donnees,
            },
        )
    }

    /// Vérifie que tous les médias sont là et intacts. L'enveloppe, elle, est déjà vérifiée à
    /// l'ouverture.
    pub fn verifier_medias(&self, fichier: &[u8]) -> Result<(), ErreurPaquet> {
        let Some(blocs) = &self.blocs else {
            return Ok(());
        };
        let fin = blocs.last().map_or(0, |b| b.debut + b.longueur);
        if fichier.len() as u64 != self.debut_blocs + fin {
            return Err(ErreurPaquet::Altere);
        }
        let mut source = std::io::Cursor::new(fichier);
        (0..blocs.len()).try_for_each(|rang| self.media(rang, &mut source).map(drop))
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
