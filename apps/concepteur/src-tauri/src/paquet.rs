//! Clés de l'organisation et paquets chiffrés pour le logiciel Candidat.

use std::collections::HashSet;
use std::fs;

use qcm_core::{Base, FiltreQuestions, NouvelExport};
use qcm_paquet::{
    corriger, exporter, id_hex, ClesCandidat, Corrige, Identite, OptionsExport, PaquetOuvert,
    TypePaquet,
};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::dto::{ErreurApi, ReglagesDto};
use crate::{Etat, Reponse};

/// Clé du paramètre qui conserve l'identité dans la base du Concepteur.
const PARAMETRE_IDENTITE: &str = "identite";
/// Titre affiché par le Candidat, retenu d'un export à l'autre.
const PARAMETRE_TITRE: &str = "titre_paquet";

fn erreur_fichier(action: &str, e: std::io::Error) -> ErreurApi {
    ErreurApi::simple(format!("Impossible {action} : {e}"))
}

fn lire_identite(base: &Base) -> qcm_core::Resultat<Option<String>> {
    base.parametre(PARAMETRE_IDENTITE)
}

fn identite(etat: &Etat) -> Reponse<Identite> {
    let texte = etat
        .avec_base(|b| lire_identite(b))?
        .ok_or_else(|| ErreurApi::simple("Cette base n'a pas encore de clés d'organisation."))?;
    Ok(Identite::depuis_texte(&texte)?)
}

#[derive(Serialize)]
pub struct InfoCles {
    /// Empreinte de la clé de signature ; absente si la base n'a pas encore de clés.
    empreinte: Option<String>,
    titre: String,
    prochaine_version: u32,
}

#[tauri::command]
pub fn info_cles(etat: State<'_, Etat>) -> Reponse<InfoCles> {
    let (texte, titre, prochaine_version) = etat.avec_base(|b| {
        Ok((
            lire_identite(b)?,
            b.parametre(PARAMETRE_TITRE)?,
            b.prochaine_version()?,
        ))
    })?;
    let empreinte = match texte {
        Some(t) => Some(Identite::depuis_texte(&t)?.empreinte()),
        None => None,
    };
    Ok(InfoCles {
        empreinte,
        titre: titre.unwrap_or_default(),
        prochaine_version,
    })
}

/// Crée les clés de l'organisation. Refusé si la base en a déjà : les remplacer rendrait
/// inutilisables les logiciels Candidat déjà installés.
#[tauri::command]
pub fn creer_cles(etat: State<'_, Etat>) -> Reponse<String> {
    let identite = Identite::generer();
    etat.avec_base(|b| {
        if lire_identite(b)?.is_none() {
            b.definir_parametre(PARAMETRE_IDENTITE, &identite.vers_texte())?;
        }
        Ok(())
    })?;
    info_cles(etat)?
        .empreinte
        .ok_or_else(|| ErreurApi::simple("Erreur interne : clés non enregistrées."))
}

/// Copie de sauvegarde des clés secrètes, pour les retrouver sur un autre poste Concepteur.
#[tauri::command]
pub fn sauvegarder_cles(etat: State<'_, Etat>, chemin: String) -> Reponse<()> {
    let identite = identite(&etat)?;
    fs::write(&chemin, identite.vers_texte().as_bytes())
        .map_err(|e| erreur_fichier("d'écrire la sauvegarde", e))
}

/// Reprend les clés d'une sauvegarde. Si la base en a déjà d'autres, elles sont remplacées.
#[tauri::command]
pub fn importer_cles(etat: State<'_, Etat>, chemin: String) -> Reponse<String> {
    let texte = fs::read_to_string(&chemin).map_err(|e| erreur_fichier("de lire le fichier", e))?;
    let identite = Identite::depuis_texte(&texte).map_err(|_| {
        ErreurApi::simple("Ce fichier n'est pas une sauvegarde de clés du Concepteur.")
    })?;
    etat.avec_base(|b| b.definir_parametre(PARAMETRE_IDENTITE, &identite.vers_texte()))?;
    Ok(identite.empreinte())
}

/// Écrit le fichier de clés à intégrer au logiciel Candidat lors de sa fabrication.
#[tauri::command]
pub fn enregistrer_cles_candidat(etat: State<'_, Etat>, chemin: String) -> Reponse<()> {
    let cles = identite(&etat)?.cles_candidat();
    fs::write(&chemin, cles.vers_texte().as_bytes())
        .map_err(|e| erreur_fichier("d'écrire le fichier", e))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TypePaquetDto {
    Entrainement,
    Examen,
}

impl From<TypePaquetDto> for TypePaquet {
    fn from(t: TypePaquetDto) -> Self {
        match t {
            TypePaquetDto::Entrainement => TypePaquet::Entrainement,
            TypePaquetDto::Examen => TypePaquet::Examen,
        }
    }
}

impl From<TypePaquet> for TypePaquetDto {
    fn from(t: TypePaquet) -> Self {
        match t {
            TypePaquet::Entrainement => TypePaquetDto::Entrainement,
            TypePaquet::Examen => TypePaquetDto::Examen,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct DemandeExport {
    chemin: String,
    type_paquet: TypePaquetDto,
    titre: String,
    /// Domaines à inclure ; vide : tous.
    domaines: Vec<i64>,
    reglages: ReglagesDto,
}

#[derive(Serialize)]
pub struct LigneExportDto {
    version: u32,
    type_paquet: String,
    cree_le: String,
    nb_questions: usize,
    empreinte: String,
}

impl From<qcm_core::LigneExport> for LigneExportDto {
    fn from(l: qcm_core::LigneExport) -> Self {
        LigneExportDto {
            version: l.version,
            type_paquet: l.type_paquet,
            cree_le: l.cree_le,
            nb_questions: l.nb_questions,
            empreinte: l.empreinte,
        }
    }
}

/// Fabrique le paquet chiffré avec les questions actives des domaines choisis.
#[tauri::command]
pub fn exporter_paquet(etat: State<'_, Etat>, demande: DemandeExport) -> Reponse<LigneExportDto> {
    let identite = identite(&etat)?;
    let type_paquet = TypePaquet::from(demande.type_paquet);
    let choisis: HashSet<i64> = demande.domaines.iter().copied().collect();
    let (questions, domaines, version, cree_le) = etat.avec_base(|b| {
        let questions: Vec<_> = b
            .questions(&FiltreQuestions {
                actives_seulement: true,
                ..FiltreQuestions::default()
            })?
            .into_iter()
            .filter(|q| choisis.is_empty() || choisis.contains(&q.domaine_id))
            .collect();
        b.definir_parametre(PARAMETRE_TITRE, demande.titre.trim())?;
        Ok((
            questions,
            b.domaines()?,
            b.prochaine_version()?,
            b.horodatage()?,
        ))
    })?;
    let options = OptionsExport {
        type_paquet,
        version,
        titre: demande.titre.trim().to_owned(),
        cree_le: cree_le.clone(),
        reglages: demande.reglages.into(),
    };
    let export = exporter(&questions, &domaines, &options, &identite)?;
    fs::write(&demande.chemin, &export.fichier)
        .map_err(|e| erreur_fichier("d'écrire le paquet", e))?;
    let empreinte = qcm_paquet::empreinte(&export.fichier);
    etat.avec_base(|b| {
        b.enregistrer_export(&NouvelExport {
            version,
            type_paquet: type_paquet.code(),
            cree_le: &cree_le,
            nb_questions: questions.len(),
            empreinte: &empreinte,
            id_paquet: &id_hex(&export.corrige.id_paquet),
            corrige: &export.corrige.vers_octets(),
        })
    })?;
    Ok(LigneExportDto {
        version,
        type_paquet: type_paquet.code().into(),
        cree_le,
        nb_questions: questions.len(),
        empreinte,
    })
}

#[tauri::command]
pub fn exports(etat: State<'_, Etat>) -> Reponse<Vec<LigneExportDto>> {
    etat.avec_base(|b| b.exports())
        .map(|l| l.into_iter().map(Into::into).collect())
}

#[derive(Serialize)]
pub struct DomaineVerifie {
    nom: String,
    questions: usize,
}

#[derive(Serialize)]
pub struct PaquetVerifie {
    type_paquet: TypePaquetDto,
    version: u32,
    titre: String,
    cree_le: String,
    nb_questions: usize,
    domaines: Vec<DomaineVerifie>,
    reglages: ReglagesDto,
    empreinte: String,
    /// Vrai si ce paquet figure dans l'historique de cette base.
    connu: bool,
}

/// Ouvre un paquet comme le ferait le logiciel Candidat : signature, clés, chaque question.
#[tauri::command]
pub fn verifier_paquet(etat: State<'_, Etat>, chemin: String) -> Reponse<PaquetVerifie> {
    let octets = fs::read(&chemin).map_err(|e| erreur_fichier("de lire le paquet", e))?;
    let cles: ClesCandidat = identite(&etat)?.cles_candidat();
    let paquet = PaquetOuvert::ouvrir(&octets, &cles)?;
    for rang in 0..paquet.nombre_questions() {
        paquet.question(rang)?;
        paquet.correction(rang)?;
    }
    let empreinte = qcm_paquet::empreinte(&octets);
    let connu = etat
        .avec_base(|b| b.exports())?
        .iter()
        .any(|l| l.empreinte == empreinte);
    let r = paquet.reglages();
    Ok(PaquetVerifie {
        type_paquet: paquet.type_paquet().into(),
        version: paquet.version(),
        titre: paquet.titre().to_owned(),
        cree_le: paquet.cree_le().to_owned(),
        nb_questions: paquet.nombre_questions(),
        domaines: paquet
            .domaines()
            .iter()
            .map(|d| DomaineVerifie {
                nom: d.nom.clone(),
                questions: paquet.disponibles(d.id, 1, u32::MAX).len(),
            })
            .collect(),
        reglages: ReglagesDto::depuis(&r),
        empreinte,
        connu,
    })
}

#[derive(Serialize)]
pub struct CopieCorrigee {
    fichier: String,
    /// Message si la copie n'a pas pu être corrigée ; les autres champs sont alors vides.
    erreur: Option<String>,
    nom: String,
    prenom: String,
    remise_le: String,
    domaine: String,
    niveaux: String,
    version: u32,
    justes: usize,
    total: usize,
    temps_ecoule: bool,
}

fn corriger_copie(identite: &Identite, etat: &Etat, octets: &[u8]) -> Reponse<CopieCorrigee> {
    let copie = identite.ouvrir_copie(octets)?;
    let corrige = etat
        .avec_base(|b| b.corrige_export(&id_hex(&copie.id_paquet)))?
        .ok_or_else(|| {
            ErreurApi::simple(format!(
                "Le paquet n° {} de cette copie n'a pas été exporté depuis cette base.",
                copie.version
            ))
        })?;
    let resultat = corriger(&copie, &Corrige::depuis_octets(&corrige)?)?;
    Ok(CopieCorrigee {
        fichier: String::new(),
        erreur: None,
        nom: copie.nom,
        prenom: copie.prenom,
        remise_le: copie.remise_le,
        domaine: copie.domaine,
        niveaux: if copie.niveau_min == copie.niveau_max {
            copie.niveau_min.to_string()
        } else {
            format!("{} à {}", copie.niveau_min, copie.niveau_max)
        },
        version: copie.version,
        justes: resultat.justes,
        total: resultat.total,
        temps_ecoule: copie.temps_ecoule,
    })
}

/// Déchiffre et corrige des copies d'examen (fichiers `.qcmr` rapportés des postes candidats).
#[tauri::command]
pub fn corriger_copies(etat: State<'_, Etat>, chemins: Vec<String>) -> Reponse<Vec<CopieCorrigee>> {
    let identite = identite(&etat)?;
    Ok(chemins
        .into_iter()
        .map(|chemin| {
            let nom_fichier = std::path::Path::new(&chemin)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| chemin.clone());
            let resultat = fs::read(&chemin)
                .map_err(|e| erreur_fichier("de lire la copie", e))
                .and_then(|octets| corriger_copie(&identite, &etat, &octets));
            match resultat {
                Ok(c) => CopieCorrigee {
                    fichier: nom_fichier,
                    ..c
                },
                Err(e) => CopieCorrigee {
                    fichier: nom_fichier,
                    erreur: Some(e.message),
                    nom: String::new(),
                    prenom: String::new(),
                    remise_le: String::new(),
                    domaine: String::new(),
                    niveaux: String::new(),
                    version: 0,
                    justes: 0,
                    total: 0,
                    temps_ecoule: false,
                },
            }
        })
        .collect())
}
