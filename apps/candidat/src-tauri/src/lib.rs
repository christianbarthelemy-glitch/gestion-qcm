//! Logiciel Candidat : séries de questions tirées d'un paquet chiffré.
//!
//! Le paquet n'est jamais déchiffré en entier : seules les questions de la série en cours le
//! sont, en mémoire. Les bonnes réponses ne partent vers l'interface que lorsque les réglages
//! du paquet le permettent ; un paquet « examen » n'en contient aucune.

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "ios")]
mod ios;

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Instant;

use qcm_core::{CritereSerie, Passation, Question, Reponse as ReponseQcm};
use qcm_interface::{
    BilanSerieDto, CorrectionDto, CritereDto, ErreurApi, ReglagesDto, SerieDto, TypeDto,
};
use qcm_paquet::{CleSecrete, Copie, PaquetOuvert, ReponseCopie, TypePaquet};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};
use zeroize::Zeroizing;

type Reponse<T> = Result<T, ErreurApi>;

/// La clé du paquet n'est pas écrite telle quelle sur le disque. Ce masque ne la protège pas
/// d'un expert qui lirait ce code source : il évite seulement qu'elle soit lisible d'un coup
/// d'œil.
const MASQUE: [u8; 32] = *b"qcm-candidat:cle-du-paquet:v1:!!";

/// Nom du paquet installé, dans le dossier du logiciel.
const FICHIER_PAQUET: &str = "paquet.qcmp";

/// Copie du paquet choisi sur iPad, le temps de saisir son mot de passe.
const FICHIER_A_INSTALLER: &str = "a-installer.qcmp";

fn masquer(cle: &[u8; 32]) -> Zeroizing<Vec<u8>> {
    Zeroizing::new(cle.iter().zip(MASQUE).map(|(a, b)| a ^ b).collect())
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
    paquet: Mutex<Option<PaquetOuvert>>,
    serie: Mutex<Option<SerieEnCours>>,
    /// Dernière copie enregistrée, pour la partager : adresse `content://` sous Android,
    /// chemin sous iPadOS.
    #[cfg(mobile)]
    derniere_copie: Mutex<Option<String>>,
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

/// Dossier du paquet installé. Sous Windows, il est commun à tous les comptes du poste
/// (`C:\ProgramData\QCM Candidat`) : le formateur l'installe une fois, sous son compte ou
/// sous celui des candidats.
fn dossier_paquet(app: &AppHandle) -> Reponse<PathBuf> {
    let commun = std::env::var_os("PROGRAMDATA")
        .filter(|_| cfg!(windows))
        .map(|d| PathBuf::from(d).join("QCM Candidat"));
    match commun {
        Some(dossier) => {
            fs::create_dir_all(&dossier).map_err(|e| {
                ErreurApi::simple(format!("Impossible de créer {} : {e}", dossier.display()))
            })?;
            Ok(dossier)
        }
        None => dossier_donnees(app),
    }
}

/// Au démarrage : le paquet installé, rouvert avec la clé retenue à l'installation.
fn charger_paquet(app: &AppHandle) -> Option<PaquetOuvert> {
    let dossier = dossier_paquet(app).ok()?;
    // Le début du fichier seulement : les sons et les vidéos se lisent à la demande.
    let mut paquet = fs::File::open(dossier.join(FICHIER_PAQUET)).ok()?;
    let tete = qcm_paquet::lire_tete(&mut paquet).ok()?;
    let masquee = Zeroizing::new(fs::read(dossier.join("paquet.cle")).ok()?);
    let octets: [u8; 32] = masquee.as_slice().try_into().ok()?;
    let cle = CleSecrete::depuis_octets(&masquer(&octets))?;
    PaquetOuvert::ouvrir_avec_cle(&tete, &cle).ok()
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
    /// Type de questions imposé par le Concepteur ; `null` : au choix du candidat.
    type_impose: Option<TypeDto>,
    domaines: Vec<DomaineInfo>,
}

#[derive(Serialize)]
struct Info {
    paquet: Option<InfoPaquet>,
    /// « windows », « linux », « android » (bouton « Retour ») ou « ios » (bords de l'écran).
    systeme: &'static str,
}

fn info_paquet(p: &PaquetOuvert) -> InfoPaquet {
    InfoPaquet {
        titre: p.titre().to_owned(),
        version: p.version(),
        examen: p.type_paquet() == TypePaquet::Examen,
        cree_le: p.cree_le().to_owned(),
        nb_questions: p.nombre_questions(),
        reglages: ReglagesDto::depuis(&p.reglages()),
        type_impose: p.type_impose().map(Into::into),
        domaines: p
            .domaines()
            .iter()
            .map(|d| DomaineInfo {
                id: d.id,
                nom: d.nom.clone(),
                niveaux: p.niveaux(d.id),
            })
            .collect(),
    }
}

#[tauri::command]
fn info(etat: State<'_, Etat>) -> Reponse<Info> {
    Ok(Info {
        paquet: verrou(&etat.paquet)?.as_ref().map(info_paquet),
        systeme: std::env::consts::OS,
    })
}

/// Lit le fichier choisi. Sous Android, le sélecteur renvoie une adresse `content://`, que
/// seul le système sait ouvrir ; sous iPadOS, une adresse `file://`.
fn lire_fichier_choisi(app: &AppHandle, chemin: &str) -> std::io::Result<Vec<u8>> {
    #[cfg(mobile)]
    {
        use tauri_plugin_fs::{FilePath, FsExt};
        let fichier: FilePath = chemin.parse().expect("conversion sans échec");
        app.fs().read(fichier)
    }
    #[cfg(desktop)]
    {
        let _ = app;
        fs::read(chemin)
    }
}

/// Sur iPad, le sélecteur donne une copie provisoire, que le système peut effacer avant que le
/// formateur ait saisi le mot de passe : on la met à l'abri. Renvoie le chemin à installer.
#[tauri::command(async)]
fn garder_fichier(app: AppHandle, chemin: String) -> Reponse<String> {
    if !cfg!(target_os = "ios") {
        return Ok(chemin);
    }
    let octets = lire_fichier_choisi(&app, &chemin)
        .map_err(|e| ErreurApi::simple(format!("Impossible de lire le fichier : {e}")))?;
    let copie = dossier_paquet(&app)?.join(FICHIER_A_INSTALLER);
    fs::write(&copie, octets)
        .map_err(|e| ErreurApi::simple(format!("Impossible de copier le paquet : {e}")))?;
    Ok(copie.to_string_lossy().into_owned())
}

/// Installe un paquet avec son mot de passe, saisi par le formateur. Seule la clé qui en
/// découle est conservée sur le poste, pas le mot de passe.
#[tauri::command(async)]
fn installer_paquet(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: String,
    mot_de_passe: Zeroizing<String>,
) -> Reponse<Info> {
    let octets = lire_fichier_choisi(&app, &chemin)
        .map_err(|e| ErreurApi::simple(format!("Impossible de lire le fichier : {e}")))?;
    let paquet = PaquetOuvert::ouvrir(&octets, &mot_de_passe)?;
    paquet.verifier_medias(&octets)?;
    {
        let mut actuel = verrou(&etat.paquet)?;
        let dossier = dossier_paquet(&app)?;
        let ecrire = |nom: &str, contenu: &[u8]| {
            fs::write(dossier.join(nom), contenu)
                .map_err(|e| ErreurApi::simple(format!("Impossible d'installer le paquet : {e}")))
        };
        ecrire(FICHIER_PAQUET, &octets)?;
        ecrire("paquet.cle", &masquer(paquet.cle().octets()))?;
        *actuel = Some(paquet);
        // Absent ailleurs que sur iPad.
        let _ = fs::remove_file(dossier.join(FICHIER_A_INSTALLER));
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
    type_question: Option<TypeDto>,
) -> Reponse<usize> {
    Ok(verrou(&etat.paquet)?.as_ref().map_or(0, |a| {
        a.disponibles(
            domaine_id,
            niveau_min,
            niveau_max,
            type_question.map(Into::into),
        )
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
            medias: p.medias,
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
        medias: q.medias,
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
    let paquet = actif
        .as_ref()
        .ok_or_else(|| ErreurApi::simple("Aucun paquet de questions n'est installé."))?;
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

/// Déchiffre un son ou une vidéo du paquet, au moment de le jouer. Rien n'est écrit en clair sur
/// le disque.
#[tauri::command(async)]
fn lire_media(app: AppHandle, etat: State<'_, Etat>, id: i64) -> Reponse<tauri::ipc::Response> {
    let paquet = verrou(&etat.paquet)?;
    let paquet = paquet
        .as_ref()
        .ok_or_else(|| ErreurApi::simple("Aucun paquet de questions n'est installé."))?;
    let mut fichier = fs::File::open(dossier_paquet(&app)?.join(FICHIER_PAQUET))
        .map_err(|e| ErreurApi::simple(format!("Impossible de lire le paquet : {e}")))?;
    let rang = usize::try_from(id).map_err(|_| ErreurApi::simple("Média inconnu."))?;
    let contenu = paquet.media(rang, &mut fichier)?.to_vec();
    Ok(tauri::ipc::Response::new(contenu))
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

/// Enregistre la copie chiffrée dans « Documents/Copies QCM » et renvoie l'emplacement à
/// afficher au candidat.
#[cfg(not(target_os = "android"))]
fn enregistrer_copie(app: &AppHandle, nom: &str, contenu: &[u8]) -> Reponse<String> {
    let dossier = app
        .path()
        .document_dir()
        .or_else(|_| app.path().home_dir())
        .map_err(|e| ErreurApi::simple(format!("Dossier Documents introuvable : {e}")))?
        .join("Copies QCM");
    fs::create_dir_all(&dossier).map_err(|e| {
        ErreurApi::simple(format!("Impossible de créer {} : {e}", dossier.display()))
    })?;
    let fichier = dossier.join(nom);
    fs::write(&fichier, contenu)
        .map_err(|e| ErreurApi::simple(format!("Impossible d'enregistrer la copie : {e}")))?;
    // Le vrai chemin ne dirait rien au candidat : il retrouve la copie dans l'app Fichiers.
    #[cfg(target_os = "ios")]
    {
        *verrou(&app.state::<Etat>().derniere_copie)? = Some(fichier.display().to_string());
        Ok(format!(
            "Fichiers › Sur mon iPad › QCM Candidat › Copies QCM › {nom}"
        ))
    }
    #[cfg(not(target_os = "ios"))]
    Ok(fichier.display().to_string())
}

/// Sous Android, le dossier Documents partagé n'est accessible que par le système : c'est le
/// code Kotlin (CopiesPlugin) qui écrit le fichier.
#[cfg(target_os = "android")]
fn enregistrer_copie(app: &AppHandle, nom: &str, contenu: &[u8]) -> Reponse<String> {
    let copie = app
        .state::<android::Copies<tauri::Wry>>()
        .enregistrer(nom, contenu)
        .map_err(|e| ErreurApi::simple(format!("Impossible d'enregistrer la copie : {e}")))?;
    *verrou(&app.state::<Etat>().derniere_copie)? = Some(copie.uri);
    Ok(copie.emplacement)
}

/// Android et iPad : envoie la dernière copie par l'application choisie (messagerie, partage à
/// proximité, AirDrop, clé USB…).
#[tauri::command(async)]
fn partager_copie(app: AppHandle) -> Reponse<()> {
    #[cfg(mobile)]
    {
        let copie = verrou(&app.state::<Etat>().derniere_copie)?
            .clone()
            .ok_or_else(|| ErreurApi::simple("Aucune copie à partager."))?;
        #[cfg(target_os = "android")]
        let partage = app.state::<android::Copies<tauri::Wry>>().partager(&copie);
        #[cfg(target_os = "ios")]
        let partage = ios::partager(&app, copie);
        partage.map_err(|e| ErreurApi::simple(format!("Impossible de partager la copie : {e}")))
    }
    #[cfg(desktop)]
    {
        let _ = app;
        Err(ErreurApi::simple(
            "Le partage n'existe que sous Android et iPad.",
        ))
    }
}

#[tauri::command(async)]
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
        let paquet = paquet
            .as_ref()
            .ok_or_else(|| ErreurApi::simple("Aucun paquet de questions n'est installé."))?;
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
                let nom_fichier = format!(
                    "{}-{}-{}.qcmr",
                    nettoyer(&nom.to_uppercase()),
                    nettoyer(prenom),
                    maintenant.format("%Y%m%d-%H%M%S")
                );
                Some(enregistrer_copie(
                    &app,
                    &nom_fichier,
                    &copie.sceller(paquet),
                )?)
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
    let constructeur = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    #[cfg(mobile)]
    let constructeur = constructeur.plugin(tauri_plugin_fs::init());
    #[cfg(target_os = "android")]
    let constructeur = constructeur.plugin(android::init());
    constructeur
        .manage(Etat::default())
        .setup(|app| {
            #[cfg(target_os = "ios")]
            if let Ok(dossier) = dossier_donnees(app.handle()) {
                ios::exclure_des_sauvegardes(&dossier);
            }
            let actif = charger_paquet(app.handle());
            *app.state::<Etat>().paquet.lock().expect("état neuf") = actif;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            info,
            garder_fichier,
            installer_paquet,
            disponibles,
            demarrer_test,
            repondre,
            effacer_reponse,
            lire_media,
            terminer_test,
            partager_copie,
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
    fn le_masque_est_reversible() {
        let cle = [42u8; 32];
        let masquee = masquer(&cle);
        assert_ne!(masquee.as_slice(), cle);
        let octets: [u8; 32] = masquee.as_slice().try_into().unwrap();
        assert_eq!(masquer(&octets).as_slice(), cle);
    }

    #[test]
    fn noms_de_fichier_sans_caracteres_genants() {
        assert_eq!(nettoyer("D'Artagnan / Léa"), "D_Artagnan___Léa");
    }
}
