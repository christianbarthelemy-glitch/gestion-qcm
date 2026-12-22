//! Logiciel Concepteur : commandes appelées par l'interface.

mod dto;
mod paquet;
mod pdf;
mod reglages;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use qcm_core::{Base, CritereSerie, Passation, Question};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};

use dto::{
    BilanSerieDto, CorrectionDto, CritereDto, DomaineDto, ErreurApi, FiltreDto, LigneBilanDto,
    QuestionDto, ReglagesDto, ResumeDto, SerieDto, TypeDto,
};

/// La base ouverte et le chemin de son fichier.
#[derive(Default)]
struct Etat(pub(crate) Mutex<Option<BaseOuverte>>);

struct BaseOuverte {
    pub(crate) chemin: PathBuf,
    base: Base,
}

/// La série en cours dans le mode « Tester comme un candidat ».
#[derive(Default)]
struct EtatTest(Mutex<Option<Passation>>);

type Reponse<T> = Result<T, ErreurApi>;

impl Etat {
    fn avec_base<T>(&self, action: impl FnOnce(&mut Base) -> qcm_core::Resultat<T>) -> Reponse<T> {
        let mut verrou = self
            .0
            .lock()
            .map_err(|_| ErreurApi::simple("Erreur interne : base verrouillée."))?;
        let ouverte = verrou
            .as_mut()
            .ok_or_else(|| ErreurApi::simple("Aucune base n'est ouverte."))?;
        Ok(action(&mut ouverte.base)?)
    }
}

#[derive(Serialize)]
pub(crate) struct InfoBase {
    chemin: String,
    nom: String,
}

pub(crate) fn info(chemin: &Path) -> InfoBase {
    InfoBase {
        chemin: chemin.display().to_string(),
        nom: chemin
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

/// Fichier qui retient la dernière base ouverte, pour la rouvrir au démarrage.
fn fichier_derniere_base(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("derniere-base.txt"))
}

pub(crate) fn ouvrir(app: &AppHandle, etat: &Etat, chemin: PathBuf) -> Reponse<InfoBase> {
    if let Some(dossier) = chemin.parent() {
        fs::create_dir_all(dossier).map_err(|e| {
            ErreurApi::simple(format!("Impossible de créer le dossier de la base : {e}"))
        })?;
    }
    let base = Base::ouvrir(&chemin)?;
    if let Some(memo) = fichier_derniere_base(app) {
        if let Some(dossier) = memo.parent() {
            let _ = fs::create_dir_all(dossier);
        }
        let _ = fs::write(memo, chemin.display().to_string());
    }
    let resultat = info(&chemin);
    *etat
        .0
        .lock()
        .map_err(|_| ErreurApi::simple("Erreur interne : base verrouillée."))? =
        Some(BaseOuverte { chemin, base });
    Ok(resultat)
}

/// Au démarrage : la dernière base ouverte si elle existe encore, sinon la base par défaut.
fn chemin_de_demarrage(app: &AppHandle) -> Option<PathBuf> {
    let derniere = fichier_derniere_base(app)
        .and_then(|f| fs::read_to_string(f).ok())
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_file());
    derniere.or_else(|| {
        app.path()
            .app_data_dir()
            .ok()
            .map(|d| d.join("banque-qcm.db"))
    })
}

// ------------------------------------------------------------------- commandes

#[tauri::command]
fn base_actuelle(etat: State<'_, Etat>) -> Reponse<Option<InfoBase>> {
    let verrou = etat
        .0
        .lock()
        .map_err(|_| ErreurApi::simple("Erreur interne : base verrouillée."))?;
    Ok(verrou.as_ref().map(|o| info(&o.chemin)))
}

/// Ouvre une base existante ou en crée une nouvelle à l'emplacement choisi.
#[tauri::command]
fn ouvrir_base(app: AppHandle, etat: State<'_, Etat>, chemin: String) -> Reponse<InfoBase> {
    ouvrir(&app, &etat, PathBuf::from(chemin))
}

#[tauri::command]
fn domaines(etat: State<'_, Etat>) -> Reponse<Vec<DomaineDto>> {
    etat.avec_base(|b| b.domaines())
        .map(|l| l.into_iter().map(Into::into).collect())
}

#[tauri::command]
fn creer_domaine(etat: State<'_, Etat>, nom: String, description: String) -> Reponse<DomaineDto> {
    etat.avec_base(|b| b.creer_domaine(&nom, &description))
        .map(Into::into)
}

#[tauri::command]
fn modifier_domaine(etat: State<'_, Etat>, domaine: DomaineDto) -> Reponse<()> {
    etat.avec_base(|b| b.modifier_domaine(&domaine.into()))
}

#[tauri::command]
fn supprimer_domaine(etat: State<'_, Etat>, id: i64) -> Reponse<()> {
    etat.avec_base(|b| b.supprimer_domaine(id))
}

#[tauri::command]
fn resumes(etat: State<'_, Etat>, filtre: FiltreDto) -> Reponse<Vec<ResumeDto>> {
    etat.avec_base(|b| b.resumes(&filtre.into()))
        .map(|l| l.into_iter().map(Into::into).collect())
}

#[tauri::command]
fn question(etat: State<'_, Etat>, id: i64) -> Reponse<QuestionDto> {
    etat.avec_base(|b| b.question(id)).map(Into::into)
}

/// Crée la question si elle n'a pas d'identifiant, la remplace sinon. Renvoie son identifiant.
#[tauri::command]
fn enregistrer_question(etat: State<'_, Etat>, question: QuestionDto) -> Reponse<i64> {
    let question = Question::try_from(question)?;
    etat.avec_base(|b| match question.id {
        None => b.creer_question(&question),
        Some(id) => b.modifier_question(&question).map(|()| id),
    })
}

#[tauri::command]
fn supprimer_question(etat: State<'_, Etat>, id: i64) -> Reponse<()> {
    etat.avec_base(|b| b.supprimer_question(id))
}

#[tauri::command]
fn definir_active(etat: State<'_, Etat>, id: i64, active: bool) -> Reponse<()> {
    etat.avec_base(|b| b.definir_active(id, active))
}

#[tauri::command]
fn bilan(etat: State<'_, Etat>) -> Reponse<Vec<LigneBilanDto>> {
    etat.avec_base(|b| b.bilan())
        .map(|l| l.into_iter().map(Into::into).collect())
}

// ------------------------------------------------- tester comme un candidat

#[tauri::command]
fn disponibles(
    etat: State<'_, Etat>,
    domaine_id: i64,
    niveau_min: u32,
    niveau_max: u32,
    type_question: Option<TypeDto>,
) -> Reponse<usize> {
    etat.avec_base(|b| {
        b.compter_disponibles(
            domaine_id,
            niveau_min,
            niveau_max,
            type_question.map(Into::into),
        )
    })
}

#[tauri::command]
fn demarrer_test(
    etat: State<'_, Etat>,
    test: State<'_, EtatTest>,
    critere: CritereDto,
    reglages: ReglagesDto,
) -> Reponse<SerieDto> {
    let critere = CritereSerie::from(critere);
    let questions = etat.avec_base(|b| b.tirer_serie(&critere, &mut rand::rng()))?;
    let passation = Passation::commencer(questions, reglages.into(), Instant::now());
    let serie = SerieDto {
        questions: passation
            .questions_candidat()
            .into_iter()
            .map(Into::into)
            .collect(),
        reglages,
    };
    *verrouiller(&test)? = Some(passation);
    Ok(serie)
}

fn verrouiller<'a>(
    test: &'a State<'_, EtatTest>,
) -> Reponse<std::sync::MutexGuard<'a, Option<Passation>>> {
    test.0
        .lock()
        .map_err(|_| ErreurApi::simple("Erreur interne : série verrouillée."))
}

#[tauri::command]
fn repondre(
    test: State<'_, EtatTest>,
    index: usize,
    choix: Vec<i64>,
) -> Reponse<Option<CorrectionDto>> {
    let mut verrou = verrouiller(&test)?;
    let passation = verrou
        .as_mut()
        .ok_or_else(|| ErreurApi::simple("Aucune série en cours."))?;
    passation
        .repondre(index, &choix, Instant::now())
        .map(|c| c.map(Into::into))
        .map_err(|e| ErreurApi::simple(e.to_string()))
}

#[tauri::command]
fn effacer_reponse(test: State<'_, EtatTest>, index: usize) -> Reponse<()> {
    let mut verrou = verrouiller(&test)?;
    let passation = verrou
        .as_mut()
        .ok_or_else(|| ErreurApi::simple("Aucune série en cours."))?;
    passation
        .effacer(index, Instant::now())
        .map_err(|e| ErreurApi::simple(e.to_string()))
}

#[tauri::command]
fn terminer_test(test: State<'_, EtatTest>) -> Reponse<BilanSerieDto> {
    let mut verrou = verrouiller(&test)?;
    let passation = verrou
        .as_mut()
        .ok_or_else(|| ErreurApi::simple("Aucune série en cours."))?;
    Ok(passation.terminer(Instant::now()).into())
}

#[tauri::command]
fn abandonner_test(test: State<'_, EtatTest>) -> Reponse<()> {
    *verrouiller(&test)? = None;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(Etat::default())
        .manage(EtatTest::default())
        .setup(|app| {
            let handle = app.handle().clone();
            if let Some(chemin) = chemin_de_demarrage(&handle) {
                // Si la base ne peut pas être ouverte, l'interface propose d'en choisir une autre.
                if let Err(e) = ouvrir(&handle, &app.state::<Etat>(), chemin) {
                    eprintln!("Base de démarrage non ouverte : {}", e.message);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            base_actuelle,
            ouvrir_base,
            domaines,
            creer_domaine,
            modifier_domaine,
            supprimer_domaine,
            resumes,
            question,
            enregistrer_question,
            supprimer_question,
            definir_active,
            bilan,
            disponibles,
            demarrer_test,
            repondre,
            effacer_reponse,
            terminer_test,
            abandonner_test,
            paquet::info_export,
            paquet::exporter_paquet,
            paquet::exports,
            paquet::verifier_paquet,
            paquet::corriger_copies,
            pdf::en_tete_pdf,
            pdf::enregistrer_en_tete_pdf,
            reglages::reglages_poste,
            reglages::enregistrer_reglages_poste,
            reglages::deplacer_base,
            reglages::fusionner_bases,
            reglages::extraire_base,
            reglages::diviser_base,
            pdf::generer_pdf,
            pdf::corriger_pdf,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le Concepteur");
}
