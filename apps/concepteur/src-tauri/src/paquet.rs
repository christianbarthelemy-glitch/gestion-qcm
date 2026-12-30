//! Paquets chiffrés par mot de passe pour le logiciel Candidat, et copies d'examen.

use std::collections::HashSet;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use qcm_core::NouvelExport;
use qcm_paquet::{
    corriger, exporter_vers, id_hex, Copie, Corrige, OptionsExport, PaquetOuvert, TypePaquet,
    MOT_DE_PASSE_MIN,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State};
use zeroize::Zeroizing;

use crate::dto::{ErreurApi, ReglagesDto, TypeDto};
use crate::fichiers::lire_choisi;
use crate::{Etat, Reponse};

/// Titre affiché par le Candidat, retenu d'un export à l'autre.
const PARAMETRE_TITRE: &str = "titre_paquet";

fn erreur_fichier(action: &str, e: std::io::Error) -> ErreurApi {
    ErreurApi::simple(format!("Impossible {action} : {e}"))
}

#[derive(Serialize)]
pub struct InfoExport {
    titre: String,
    prochaine_version: u32,
    mot_de_passe_min: usize,
}

#[tauri::command]
pub fn info_export(etat: State<'_, Etat>) -> Reponse<InfoExport> {
    let (titre, prochaine_version) =
        etat.avec_base(|b| Ok((b.parametre(PARAMETRE_TITRE)?, b.prochaine_version()?)))?;
    Ok(InfoExport {
        titre: titre.unwrap_or_default(),
        prochaine_version,
        mot_de_passe_min: MOT_DE_PASSE_MIN,
    })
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
    /// Questions choisies ; celles qui sont désactivées ne sont jamais exportées.
    questions: HashSet<i64>,
    reglages: ReglagesDto,
    /// Type de questions imposé dans chaque série ; absent : au choix du candidat.
    #[serde(default)]
    type_questions: Option<TypeDto>,
    mot_de_passe: Zeroizing<String>,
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

/// Écrit un fichier en calculant son empreinte SHA-256 au passage : un paquet avec des vidéos ne
/// tiendrait pas toujours en mémoire.
struct AvecEmpreinte<W> {
    sortie: W,
    empreinte: qcm_paquet::Empreinte,
}

impl<W: Write> Write for AvecEmpreinte<W> {
    fn write(&mut self, octets: &[u8]) -> std::io::Result<usize> {
        let n = self.sortie.write(octets)?;
        self.empreinte.ajouter(&octets[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.sortie.flush()
    }
}

/// Le paquet s'écrit d'abord à côté de sa destination : un export interrompu n'abîme pas un
/// paquet déjà présent.
fn chemin_provisoire(chemin: &Path) -> PathBuf {
    let mut nom = chemin.as_os_str().to_owned();
    nom.push(".partiel");
    nom.into()
}

/// Fabrique le paquet chiffré avec les questions choisies.
#[tauri::command(async)]
pub fn exporter_paquet(etat: State<'_, Etat>, demande: DemandeExport) -> Reponse<LigneExportDto> {
    let type_paquet = TypePaquet::from(demande.type_paquet);
    // Questions de toutes les bases ouvertes ; titre, numéro et historique : base de travail.
    let (questions, domaines, version, cree_le) = etat.avec_bases(|b| {
        let questions = b.questions_actives(Some(&demande.questions))?;
        let domaines = b.domaines_coeur()?;
        let travail = &b.travail()?.base;
        travail.definir_parametre(PARAMETRE_TITRE, demande.titre.trim())?;
        Ok((
            questions,
            domaines,
            travail.prochaine_version()?,
            travail.horodatage()?,
        ))
    })?;
    let options = OptionsExport {
        type_paquet,
        version,
        titre: demande.titre.trim().to_owned(),
        cree_le: cree_le.clone(),
        reglages: demande.reglages.into(),
        type_questions: demande.type_questions.map(Into::into),
    };
    let chemin = PathBuf::from(&demande.chemin);
    let provisoire = chemin_provisoire(&chemin);
    let ecriture = |e| erreur_fichier("d'écrire le paquet", e);
    let resultat = (|| {
        let mut sortie = AvecEmpreinte {
            sortie: BufWriter::new(fs::File::create(&provisoire).map_err(ecriture)?),
            empreinte: qcm_paquet::Empreinte::default(),
        };
        let corrige = exporter_vers(
            &questions,
            &domaines,
            &options,
            &demande.mot_de_passe,
            &mut |m| {
                etat.avec_bases(|b| b.contenu_media(m.id.unwrap_or_default()))
                    .map_err(|e| e.message)
            },
            &mut sortie,
        )?;
        sortie.flush().map_err(ecriture)?;
        fs::rename(&provisoire, &chemin).map_err(ecriture)?;
        Ok::<_, ErreurApi>((corrige, sortie.empreinte.fin()))
    })();
    if resultat.is_err() {
        let _ = fs::remove_file(&provisoire);
    }
    let (corrige, empreinte) = resultat?;
    etat.avec_base(|b| {
        b.enregistrer_export(&NouvelExport {
            version,
            type_paquet: type_paquet.code(),
            cree_le: &cree_le,
            nb_questions: questions.len(),
            empreinte: &empreinte,
            id_paquet: &id_hex(&corrige.id_paquet),
            corrige: &corrige.vers_octets(),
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
    type_impose: Option<TypeDto>,
    empreinte: String,
    /// Vrai si ce paquet figure dans l'historique de cette base.
    connu: bool,
}

/// Ouvre un paquet comme le ferait le logiciel Candidat : mot de passe, intégrité, chaque
/// question.
#[tauri::command(async)]
pub fn verifier_paquet(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: String,
    mot_de_passe: Zeroizing<String>,
) -> Reponse<PaquetVerifie> {
    let octets = lire_choisi(&app, &chemin)
        .1
        .map_err(|e| erreur_fichier("de lire le paquet", e))?;
    let paquet = PaquetOuvert::ouvrir(&octets, &mot_de_passe)?;
    paquet.verifier_medias(&octets)?;
    for rang in 0..paquet.nombre_questions() {
        paquet.question(rang)?;
        paquet.correction(rang)?;
    }
    let empreinte = qcm_paquet::empreinte(&octets);
    let connu = etat.avec_bases(|b| {
        for o in &b.ouvertes {
            if o.base.exports()?.iter().any(|l| l.empreinte == empreinte) {
                return Ok(true);
            }
        }
        Ok(false)
    })?;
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
                questions: paquet.disponibles(d.id, 1, u32::MAX, None).len(),
            })
            .collect(),
        reglages: ReglagesDto::depuis(&r),
        type_impose: paquet.type_impose().map(Into::into),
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

fn corriger_copie(etat: &Etat, octets: &[u8]) -> Reponse<CopieCorrigee> {
    let id_paquet = Copie::paquet_de(octets)?;
    let id = id_hex(&id_paquet);
    let corrige = etat
        .avec_bases(|b| {
            for o in &b.ouvertes {
                if let Some(c) = o.base.corrige_export(&id)? {
                    return Ok(Some(c));
                }
            }
            Ok(None)
        })?
        .ok_or_else(|| {
            ErreurApi::simple(
                "Le paquet de cette copie n'a été exporté depuis aucune des bases ouvertes."
                    .to_owned(),
            )
        })?;
    let corrige = Corrige::depuis_octets(&corrige)?;
    let copie = Copie::ouvrir(octets, &corrige)?;
    let resultat = corriger(&copie, &corrige)?;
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
#[tauri::command(async)]
pub fn corriger_copies(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemins: Vec<String>,
) -> Reponse<Vec<CopieCorrigee>> {
    Ok(chemins
        .into_iter()
        .map(|chemin| {
            let (nom_fichier, octets) = lire_choisi(&app, &chemin);
            let resultat = octets
                .map_err(|e| erreur_fichier("de lire la copie", e))
                .and_then(|octets| corriger_copie(&etat, &octets));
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
