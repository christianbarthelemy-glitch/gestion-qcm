//! Logiciel Candidat : séries de questions tirées d'un paquet chiffré.
//!
//! Le paquet n'est jamais déchiffré en entier : seules les questions de la série en cours le
//! sont, en mémoire. Les bonnes réponses ne partent vers l'interface que lorsque les réglages
//! du paquet le permettent ; un paquet « examen » n'en contient aucune.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use qcm_core::{CritereSerie, Passation, Question, Reponse as ReponseQcm};
use qcm_interface::{BilanSerieDto, CorrectionDto, CritereDto, ErreurApi, ReglagesDto, SerieDto};
use qcm_paquet::{ClesCandidat, Copie, PaquetOuvert, ReponseCopie, TypePaquet};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use zeroize::Zeroizing;

mod embarque {
    include!(concat!(env!("OUT_DIR"), "/embarque.rs"));
}

type Reponse<T> = Result<T, ErreurApi>;

/// Les clés intégrées lors de la fabrication.
fn cles() -> ClesCandidat {
    let mut octets = Zeroizing::new([0u8; 64]);
    for (i, o) in octets.iter_mut().enumerate() {
        *o = embarque::CLES[i] ^ embarque::MASQUE[i];
    }
    ClesCandidat::depuis_octets(&octets).expect("clés intégrées valides")
}

struct Actif {
    paquet: PaquetOuvert,
    importe: bool,
}

struct SerieEnCours {
    passation: Passation,
    rangs: Vec<usize>,
    domaine: String,
    niveau_min: u32,
    niveau_max: u32,
    debut: Instant,
    /// Nom et prénom pour un examen.
    candidat: Option<(String, String)>,
}

#[derive(Default)]
struct Etat {
    paquet: Mutex<Option<Actif>>,
    serie: Mutex<Option<SerieEnCours>>,
}

fn verrou<T>(m: &Mutex<T>) -> Reponse<MutexGuard<'_, T>> {
    m.lock()
        .map_err(|_| ErreurApi::simple("Erreur interne : état verrouillé."))
}

fn dossier_donnees(app: &AppHandle) -> Reponse<PathBuf> {
    let dossier = app
        .path()
        .app_data_dir()
        .map_err(|e| ErreurApi::simple(format!("Dossier de données introuvable : {e}")))?;
    fs::create_dir_all(&dossier).map_err(|e| {
        ErreurApi::simple(format!("Impossible de créer {} : {e}", dossier.display()))
    })?;
    Ok(dossier)
}

fn fichier_paquet_importe(app: &AppHandle) -> Reponse<PathBuf> {
    Ok(dossier_donnees(app)?.join("paquet.qcmp"))
}

/// Au démarrage : le plus récent du paquet intégré et du dernier paquet importé.
fn charger_paquet(app: &AppHandle) -> Option<Actif> {
    let cles = cles();
    let integre = embarque::PAQUET
        .and_then(|o| PaquetOuvert::ouvrir(o, &cles).ok())
        .map(|paquet| Actif {
            paquet,
            importe: false,
        });
    let importe = fichier_paquet_importe(app)
        .ok()
        .and_then(|f| fs::read(f).ok())
        .and_then(|o| PaquetOuvert::ouvrir(&o, &cles).ok())
        .map(|paquet| Actif {
            paquet,
            importe: true,
        });
    match (integre, importe) {
        (Some(a), Some(b)) => Some(if b.paquet.version() >= a.paquet.version() {
            b
        } else {
            a
        }),
        (a, b) => a.or(b),
    }
}

// ------------------------------------------------------------- informations

#[derive(Serialize)]
struct DomaineInfo {
    id: i64,
    nom: String,
    niveaux: Vec<u32>,
}

#[derive(Serialize)]
struct InfoPaquet {
    titre: String,
    version: u32,
    examen: bool,
    cree_le: String,
    nb_questions: usize,
    reglages: ReglagesDto,
    domaines: Vec<DomaineInfo>,
    importe: bool,
}

#[derive(Serialize)]
struct Info {
    /// Empreinte de l'organisation, la même que dans le Concepteur.
    empreinte: String,
    demonstration: bool,
    paquet: Option<InfoPaquet>,
}

fn info_paquet(actif: &Actif) -> InfoPaquet {
    let p = &actif.paquet;
    InfoPaquet {
        titre: p.titre().to_owned(),
        version: p.version(),
        examen: p.type_paquet() == TypePaquet::Examen,
        cree_le: p.cree_le().to_owned(),
        nb_questions: p.nombre_questions(),
        reglages: ReglagesDto::depuis(&p.reglages()),
        domaines: p
            .domaines()
            .iter()
            .map(|d| DomaineInfo {
                id: d.id,
                nom: d.nom.clone(),
                niveaux: p.niveaux(d.id),
            })
            .collect(),
        importe: actif.importe,
    }
}

#[tauri::command]
fn info(etat: State<'_, Etat>) -> Reponse<Info> {
    Ok(Info {
        empreinte: cles().empreinte(),
        demonstration: embarque::DEMONSTRATION,
        paquet: verrou(&etat.paquet)?.as_ref().map(info_paquet),
    })
}

/// Remplace le paquet par un paquet plus récent de la même organisation.
#[tauri::command]
fn importer_paquet(app: AppHandle, etat: State<'_, Etat>, chemin: String) -> Reponse<Info> {
    let octets = fs::read(&chemin)
        .map_err(|e| ErreurApi::simple(format!("Impossible de lire le fichier : {e}")))?;
    let paquet = PaquetOuvert::ouvrir(&octets, &cles())?;
    {
        let mut actuel = verrou(&etat.paquet)?;
        if let Some(a) = actuel.as_ref() {
            if paquet.version() < a.paquet.version() {
                return Err(ErreurApi::simple(format!(
                    "Ce paquet (n° {}) est plus ancien que celui déjà installé (n° {}).",
                    paquet.version(),
                    a.paquet.version()
                )));
            }
        }
        fs::write(fichier_paquet_importe(&app)?, &octets)
            .map_err(|e| ErreurApi::simple(format!("Impossible d'installer le paquet : {e}")))?;
        *actuel = Some(Actif {
            paquet,
            importe: true,
        });
    }
    *verrou(&etat.serie)? = None;
    info(etat)
}

// ------------------------------------------------------------------- série

#[tauri::command]
fn disponibles(
    etat: State<'_, Etat>,
    domaine_id: i64,
    niveau_min: u32,
    niveau_max: u32,
) -> Reponse<usize> {
    Ok(verrou(&etat.paquet)?.as_ref().map_or(0, |a| {
        a.paquet
            .disponibles(domaine_id, niveau_min, niveau_max)
            .len()
    }))
}

/// Reconstitue une question à partir du paquet ; sans correction (examen), aucune
/// proposition n'est marquée juste.
fn question(paquet: &PaquetOuvert, rang: usize) -> Reponse<Question> {
    let q = paquet.question(rang)?;
    let correction = paquet.correction(rang)?;
    let bonnes = correction
        .as_ref()
        .map(|c| c.bonnes.as_slice())
        .unwrap_or(&[]);
    let mut reponses: Vec<ReponseQcm> = q
        .propositions
        .into_iter()
        .map(|p| ReponseQcm {
            id: Some(p.id),
            correcte: bonnes.contains(&p.id),
            texte: p.texte,
            images: p.images,
        })
        .collect();
    reponses.shuffle(&mut rand::rng());
    Ok(Question {
        id: Some(rang as i64),
        domaine_id: 0,
        niveau: 0,
        type_question: q.type_question,
        enonce: q.enonce,
        explication: correction.and_then(|c| c.explication),
        active: true,
        reponses,
        images: q.images,
    })
}

#[derive(Deserialize)]
struct Identification {
    nom: String,
    prenom: String,
}

#[tauri::command]
fn demarrer_test(
    etat: State<'_, Etat>,
    critere: CritereDto,
    candidat: Option<Identification>,
) -> Reponse<SerieDto> {
    let critere = CritereSerie::from(critere);
    let actif = verrou(&etat.paquet)?;
    let paquet = &actif
        .as_ref()
        .ok_or_else(|| ErreurApi::simple("Aucun paquet de questions n'est installé."))?
        .paquet;
    let examen = paquet.type_paquet() == TypePaquet::Examen;
    let candidat = match candidat {
        Some(c) if !c.nom.trim().is_empty() && !c.prenom.trim().is_empty() => {
            Some((c.nom.trim().to_owned(), c.prenom.trim().to_owned()))
        }
        _ if examen => {
            return Err(ErreurApi::simple(
                "Indiquez votre nom et votre prénom avant de commencer l'examen.",
            ))
        }
        _ => None,
    };
    let rangs = paquet
        .tirer(&critere, &mut rand::rng())
        .map_err(|e| ErreurApi::simple(e.to_string()))?;
    let questions = rangs
        .iter()
        .map(|&r| question(paquet, r))
        .collect::<Reponse<Vec<_>>>()?;
    let reglages = paquet.reglages();
    let domaine = paquet
        .domaines()
        .iter()
        .find(|d| d.id == critere.domaine_id)
        .map(|d| d.nom.clone())
        .unwrap_or_default();
    let passation = Passation::commencer(questions, reglages, Instant::now());
    let serie = SerieDto {
        questions: passation
            .questions_candidat()
            .into_iter()
            .map(Into::into)
            .collect(),
        reglages: ReglagesDto::depuis(&reglages),
    };
    *verrou(&etat.serie)? = Some(SerieEnCours {
        passation,
        rangs,
        domaine,
        niveau_min: critere.niveau_min,
        niveau_max: critere.niveau_max,
        debut: Instant::now(),
        candidat: if examen { candidat } else { None },
    });
    Ok(serie)
}

fn avec_serie<T>(
    etat: &State<'_, Etat>,
    action: impl FnOnce(&mut SerieEnCours) -> Reponse<T>,
) -> Reponse<T> {
    let mut serie = verrou(&etat.serie)?;
    action(
        serie
            .as_mut()
            .ok_or_else(|| ErreurApi::simple("Aucune série en cours."))?,
    )
}

#[tauri::command]
fn repondre(
    etat: State<'_, Etat>,
    index: usize,
    choix: Vec<i64>,
) -> Reponse<Option<CorrectionDto>> {
    avec_serie(&etat, |s| {
        Ok(s.passation
            .repondre(index, &choix, Instant::now())?
            .map(Into::into))
    })
}

#[tauri::command]
fn effacer_reponse(etat: State<'_, Etat>, index: usize) -> Reponse<()> {
    avec_serie(&etat, |s| Ok(s.passation.effacer(index, Instant::now())?))
}

#[derive(Serialize, Deserialize, Clone)]
struct LigneHistorique {
    date: String,
    paquet: String,
    domaine: String,
    niveaux: String,
    /// Absent pour un examen : seul le formateur connaît le score.
    justes: Option<usize>,
    total: usize,
}

fn fichier_historique(app: &AppHandle) -> Reponse<PathBuf> {
    Ok(dossier_donnees(app)?.join("historique.json"))
}

fn lire_historique(app: &AppHandle) -> Vec<LigneHistorique> {
    fichier_historique(app)
        .ok()
        .and_then(|f| fs::read(f).ok())
        .and_then(|o| serde_json::from_slice(&o).ok())
        .unwrap_or_default()
}

#[derive(Serialize)]
struct Fin {
    #[serde(flatten)]
    bilan: BilanSerieDto,
    /// Examen : chemin de la copie chiffrée à remettre au formateur.
    copie: Option<String>,
}

/// Nom de fichier sans caractères gênants sous Windows.
fn nettoyer(texte: &str) -> String {
    texte
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

#[tauri::command]
fn terminer_test(app: AppHandle, etat: State<'_, Etat>) -> Reponse<Fin> {
    let maintenant = chrono::Local::now();
    let (bilan, copie, ligne) = avec_serie(&etat, |s| {
        let bilan = s.passation.terminer(Instant::now());
        let niveaux = if s.niveau_min == s.niveau_max {
            s.niveau_min.to_string()
        } else {
            format!("{} à {}", s.niveau_min, s.niveau_max)
        };
        let paquet = verrou(&etat.paquet)?;
        let paquet = &paquet
            .as_ref()
            .ok_or_else(|| ErreurApi::simple("Aucun paquet de questions n'est installé."))?
            .paquet;
        let mut ligne = LigneHistorique {
            date: maintenant.format("%Y-%m-%d %H:%M").to_string(),
            paquet: paquet.titre().to_owned(),
            domaine: s.domaine.clone(),
            niveaux,
            justes: Some(bilan.score.justes),
            total: bilan.score.total,
        };
        let copie = match &s.candidat {
            None => None,
            Some((nom, prenom)) => {
                ligne.justes = None;
                let copie = Copie {
                    id_paquet: paquet.id(),
                    version: paquet.version(),
                    nom: nom.clone(),
                    prenom: prenom.clone(),
                    remise_le: maintenant.format("%Y-%m-%d %H:%M:%S").to_string(),
                    domaine: s.domaine.clone(),
                    niveau_min: s.niveau_min,
                    niveau_max: s.niveau_max,
                    duree_secondes: s.debut.elapsed().as_secs(),
                    temps_ecoule: bilan.temps_ecoule,
                    reponses: s
                        .rangs
                        .iter()
                        .zip(&bilan.corrections)
                        .map(|(&rang, (choix, _))| ReponseCopie {
                            rang: rang as u32,
                            choix: choix.clone(),
                        })
                        .collect(),
                };
                let dossier = app
                    .path()
                    .document_dir()
                    .or_else(|_| app.path().home_dir())
                    .map_err(|e| ErreurApi::simple(format!("Dossier Documents introuvable : {e}")))?
                    .join("Copies QCM");
                fs::create_dir_all(&dossier).map_err(|e| {
                    ErreurApi::simple(format!("Impossible de créer {} : {e}", dossier.display()))
                })?;
                let fichier = dossier.join(format!(
                    "{}-{}-{}.qcmr",
                    nettoyer(&nom.to_uppercase()),
                    nettoyer(prenom),
                    maintenant.format("%Y%m%d-%H%M%S")
                ));
                fs::write(&fichier, copie.sceller(paquet)).map_err(|e| {
                    ErreurApi::simple(format!("Impossible d'enregistrer la copie : {e}"))
                })?;
                Some(fichier.display().to_string())
            }
        };
        Ok((bilan, copie, ligne))
    })?;
    *verrou(&etat.serie)? = None;
    let mut historique = lire_historique(&app);
    historique.insert(0, ligne);
    if let Ok(f) = fichier_historique(&app) {
        let _ = fs::write(
            f,
            serde_json::to_vec_pretty(&historique).unwrap_or_default(),
        );
    }
    let mut bilan = BilanSerieDto::from(bilan);
    if copie.is_some() {
        // Sans bonnes réponses dans le paquet, aucun score n'a de sens ici.
        bilan.justes = 0;
        bilan.lignes.clear();
    }
    Ok(Fin { bilan, copie })
}

#[tauri::command]
fn abandonner_test(etat: State<'_, Etat>) -> Reponse<()> {
    *verrou(&etat.serie)? = None;
    Ok(())
}

#[tauri::command]
fn historique(app: AppHandle) -> Vec<LigneHistorique> {
    lire_historique(&app)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Etat::default())
        .setup(|app| {
            let actif = charger_paquet(app.handle());
            *app.state::<Etat>().paquet.lock().expect("état neuf") = actif;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            info,
            importer_paquet,
            disponibles,
            demarrer_test,
            repondre,
            effacer_reponse,
            terminer_test,
            abandonner_test,
            historique,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le logiciel Candidat");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_cles_integrees_sont_valides() {
        assert_eq!(cles().empreinte().len(), 19);
    }

    #[test]
    fn noms_de_fichier_sans_caracteres_genants() {
        assert_eq!(nettoyer("D'Artagnan / Léa"), "D_Artagnan___Léa");
    }
}
