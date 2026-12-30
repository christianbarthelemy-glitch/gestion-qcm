//! Logiciel Concepteur : commandes appelées par l'interface.

#[cfg(target_os = "android")]
mod android;
mod bases;
mod dto;
mod fichiers;
#[cfg(target_os = "ios")]
mod ios;
mod medias;
mod paquet;
mod pdf;
mod reglages;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use qcm_core::{Base, CritereSerie, FiltreQuestions, Passation, Question};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use bases::{global, Bases};
use dto::{
    BilanSerieDto, CorrectionDto, CritereDto, DomaineDto, ErreurApi, FiltreDto, LigneBilanDto,
    QuestionDto, ReglagesDto, ResumeDto, SerieDto, TypeDto,
};

/// Les bases ouvertes.
#[derive(Default)]
struct Etat(pub(crate) Mutex<Bases>);

/// La série en cours dans le mode « Tester comme un candidat ».
#[derive(Default)]
struct EtatTest(Mutex<Option<Passation>>);

type Reponse<T> = Result<T, ErreurApi>;

impl Etat {
    pub(crate) fn bases(&self) -> Reponse<std::sync::MutexGuard<'_, Bases>> {
        self.0
            .lock()
            .map_err(|_| ErreurApi::simple("Erreur interne : bases verrouillées."))
    }

    /// Action sur toutes les bases ouvertes.
    pub(crate) fn avec_bases<T>(
        &self,
        action: impl FnOnce(&mut Bases) -> Reponse<T>,
    ) -> Reponse<T> {
        let mut bases = self.bases()?;
        action(&mut bases)
    }

    /// Action sur la base de travail.
    fn avec_base<T>(&self, action: impl FnOnce(&mut Base) -> qcm_core::Resultat<T>) -> Reponse<T> {
        let mut bases = self.bases()?;
        Ok(action(&mut bases.travail_mut()?.base)?)
    }
}

#[derive(Serialize)]
pub(crate) struct InfoBase {
    chemin: String,
    nom: String,
    uid: i64,
    travail: bool,
    questions: usize,
}

pub(crate) fn nom_fichier(chemin: &Path) -> String {
    chemin
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

pub(crate) fn infos(bases: &Bases) -> Reponse<Vec<InfoBase>> {
    bases
        .ouvertes
        .iter()
        .enumerate()
        .map(|(rang, o)| {
            Ok(InfoBase {
                chemin: o.chemin.display().to_string(),
                nom: nom_fichier(&o.chemin),
                uid: o.uid,
                travail: rang == bases.travail,
                questions: o.base.ids_questions(&FiltreQuestions::default())?.len(),
            })
        })
        .collect()
}

/// Fichier qui retient les bases ouvertes, pour les rouvrir au démarrage.
fn fichier_bases_ouvertes(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("bases-ouvertes.json"))
}

/// Ancien fichier (version 0.1) : la dernière base ouverte.
fn fichier_derniere_base(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|d| d.join("derniere-base.txt"))
}

#[derive(Serialize, Deserialize, Default)]
struct Memo {
    chemins: Vec<String>,
    travail: usize,
}

pub(crate) fn retenir(app: &AppHandle, bases: &Bases) {
    let memo = Memo {
        chemins: bases
            .ouvertes
            .iter()
            .map(|o| o.chemin.display().to_string())
            .collect(),
        travail: bases.travail,
    };
    if let Some(fichier) = fichier_bases_ouvertes(app) {
        if let Some(dossier) = fichier.parent() {
            let _ = fs::create_dir_all(dossier);
        }
        let _ = fs::write(
            fichier,
            serde_json::to_string_pretty(&memo).unwrap_or_default(),
        );
    }
}

/// Ouvre (ou crée) une base et en fait la base de travail.
pub(crate) fn ouvrir(app: &AppHandle, etat: &Etat, chemin: PathBuf) -> Reponse<Vec<InfoBase>> {
    if let Some(dossier) = chemin.parent() {
        fs::create_dir_all(dossier).map_err(|e| {
            ErreurApi::simple(format!("Impossible de créer le dossier de la base : {e}"))
        })?;
    }
    let mut bases = etat.bases()?;
    if let Some(rang) = bases.rang_de(&chemin) {
        bases.travail = rang;
    } else {
        let base = Base::ouvrir(&chemin)?;
        bases.ajouter(chemin, base)?;
    }
    retenir(app, &bases);
    infos(&bases)
}

/// Au démarrage : les bases ouvertes lors de la dernière session, sinon la base par défaut.
fn chemins_de_demarrage(app: &AppHandle) -> (Vec<PathBuf>, usize) {
    let memo: Option<Memo> = fichier_bases_ouvertes(app)
        .and_then(|f| fs::read_to_string(f).ok())
        .and_then(|t| serde_json::from_str(&t).ok());
    if let Some(memo) = memo {
        let chemins: Vec<PathBuf> = memo
            .chemins
            .iter()
            .map(|c| fichiers::retrouver(app, PathBuf::from(c)))
            .collect();
        let travail = chemins.get(memo.travail).cloned();
        let existants: Vec<PathBuf> = chemins.into_iter().filter(|p| p.is_file()).collect();
        let rang = travail
            .and_then(|t| existants.iter().position(|p| *p == t))
            .unwrap_or(0);
        if !existants.is_empty() {
            return (existants, rang);
        }
    }
    if cfg!(mobile) {
        return (fichiers::base_par_defaut(app).into_iter().collect(), 0);
    }
    let derniere = fichier_derniere_base(app)
        .and_then(|f| fs::read_to_string(f).ok())
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_file());
    let defaut = derniere.or_else(|| {
        app.path()
            .app_data_dir()
            .ok()
            .map(|d| d.join("banque-qcm.db"))
    });
    (defaut.into_iter().collect(), 0)
}

// ------------------------------------------------------------------- commandes

#[tauri::command]
fn bases_ouvertes(etat: State<'_, Etat>) -> Reponse<Vec<InfoBase>> {
    infos(&*etat.bases()?)
}

/// Ouvre une base existante ou en crée une nouvelle à l'emplacement choisi. Elle devient la
/// base de travail ; les autres restent ouvertes.
#[tauri::command]
fn ouvrir_base(app: AppHandle, etat: State<'_, Etat>, chemin: String) -> Reponse<Vec<InfoBase>> {
    ouvrir(&app, &etat, PathBuf::from(chemin))
}

#[tauri::command]
fn fermer_base(app: AppHandle, etat: State<'_, Etat>, uid: i64) -> Reponse<Vec<InfoBase>> {
    let mut bases = etat.bases()?;
    bases.fermer(uid)?;
    retenir(&app, &bases);
    infos(&bases)
}

#[tauri::command]
fn choisir_base_travail(app: AppHandle, etat: State<'_, Etat>, uid: i64) -> Reponse<Vec<InfoBase>> {
    let mut bases = etat.bases()?;
    bases.travail = bases
        .rang_uid(uid)
        .ok_or_else(|| ErreurApi::simple("Cette base n'est pas ouverte."))?;
    retenir(&app, &bases);
    infos(&bases)
}

#[tauri::command]
fn domaines(etat: State<'_, Etat>) -> Reponse<Vec<DomaineDto>> {
    etat.avec_bases(|b| {
        Ok(b.domaines()?
            .into_iter()
            .map(|d| DomaineDto {
                id: d.id,
                nom: d.nom,
                description: d.description,
            })
            .collect())
    })
}

/// Crée le domaine dans la base de travail.
#[tauri::command]
fn creer_domaine(etat: State<'_, Etat>, nom: String, description: String) -> Reponse<DomaineDto> {
    etat.avec_bases(|b| {
        let o = b.travail()?;
        let d = o.base.creer_domaine(&nom, &description)?;
        let id = global(o.uid, d.id);
        let unifie = b.domaine(id)?;
        Ok(DomaineDto {
            id: unifie.id,
            nom: unifie.nom,
            description: unifie.description,
        })
    })
}

/// Renomme le domaine dans toutes les bases ouvertes qui l'ont.
#[tauri::command]
fn modifier_domaine(etat: State<'_, Etat>, domaine: DomaineDto) -> Reponse<()> {
    etat.avec_bases(|b| {
        let unifie = b.domaine(domaine.id)?;
        for (rang, local) in unifie.membres {
            b.ouvertes[rang].base.modifier_domaine(&qcm_core::Domaine {
                id: local,
                nom: domaine.nom.clone(),
                description: domaine.description.clone(),
            })?;
        }
        Ok(())
    })
}

/// Supprime le domaine de toutes les bases ouvertes, s'il ne contient aucune question.
#[tauri::command]
fn supprimer_domaine(etat: State<'_, Etat>, id: i64) -> Reponse<()> {
    etat.avec_bases(|b| {
        let unifie = b.domaine(id)?;
        let mut questions = 0;
        for (rang, local) in &unifie.membres {
            questions += b.ouvertes[*rang]
                .base
                .ids_questions(&FiltreQuestions {
                    domaine_id: Some(*local),
                    ..FiltreQuestions::default()
                })?
                .len();
        }
        if questions > 0 {
            return Err(qcm_core::Erreur::DomaineNonVide { questions }.into());
        }
        for (rang, local) in unifie.membres {
            b.ouvertes[rang].base.supprimer_domaine(local)?;
        }
        Ok(())
    })
}

#[tauri::command]
fn resumes(etat: State<'_, Etat>, filtre: FiltreDto) -> Reponse<Vec<ResumeDto>> {
    etat.avec_bases(|b| {
        let carte = b.carte_domaines()?;
        let domaine = filtre.domaine_id.map(|id| b.domaine(id)).transpose()?;
        let mut liste = Vec::new();
        for (rang, o) in b.ouvertes.iter().enumerate() {
            let local = match &domaine {
                None => None,
                Some(d) => match d.membres.iter().find(|(r, _)| *r == rang) {
                    Some((_, l)) => Some(*l),
                    None => continue,
                },
            };
            let f = FiltreQuestions {
                domaine_id: local,
                niveau_min: filtre.niveau_min,
                niveau_max: filtre.niveau_max,
                actives_seulement: filtre.actives_seulement,
                type_question: None,
            };
            let mut propositions = o.base.textes_propositions()?;
            for r in o.base.resumes(&f)? {
                let mut dto = ResumeDto::from(r);
                dto.propositions = propositions.remove(&dto.id).unwrap_or_default();
                dto.domaine_id = carte
                    .get(&(rang, dto.domaine_id))
                    .copied()
                    .unwrap_or(dto.domaine_id);
                dto.id = global(o.uid, dto.id);
                dto.base = nom_fichier(&o.chemin);
                dto.base_uid = o.uid;
                liste.push(dto);
            }
        }
        let noms: std::collections::HashMap<i64, String> = b
            .domaines()?
            .into_iter()
            .map(|d| (d.id, d.nom.to_lowercase()))
            .collect();
        // Tri stable : dans un domaine, les questions restent par base puis par numéro.
        liste.sort_by(|x, y| noms.get(&x.domaine_id).cmp(&noms.get(&y.domaine_id)));
        Ok(liste)
    })
}

#[tauri::command]
fn question(etat: State<'_, Etat>, id: i64) -> Reponse<QuestionDto> {
    etat.avec_bases(|b| b.question(id)).map(Into::into)
}

/// Crée la question si elle n'a pas d'identifiant (dans la base `base_uid`, sinon la base
/// de travail), la remplace sinon. Renvoie son identifiant global.
#[tauri::command(async)]
fn enregistrer_question(
    etat: State<'_, Etat>,
    medias: State<'_, medias::EtatMedias>,
    question: QuestionDto,
    base_uid: Option<i64>,
) -> Reponse<i64> {
    let mut question = Question::try_from(question)?;
    etat.avec_bases(|b| {
        let domaine = b.domaine(question.domaine_id)?;
        let (rang, local) = match question.id {
            Some(id) => {
                let (rang, local) = b.rang_id(id)?;
                (rang, Some(local))
            }
            None => (
                match base_uid {
                    Some(uid) => b
                        .rang_uid(uid)
                        .ok_or_else(|| ErreurApi::simple("La base choisie n'est plus ouverte."))?,
                    None => b.travail,
                },
                None,
            ),
        };
        medias::preparer(&mut question, &medias, b, rang)?;
        question.domaine_id = b.domaine_local(rang, &domaine)?;
        question.id = local;
        for r in &mut question.reponses {
            r.id = None;
        }
        let uid = b.ouvertes[rang].uid;
        let base = &mut b.ouvertes[rang].base;
        let id = match local {
            None => base.creer_question(&question)?,
            Some(id) => {
                base.modifier_question(&question)?;
                id
            }
        };
        Ok(global(uid, id))
    })
}

#[tauri::command]
fn supprimer_question(etat: State<'_, Etat>, id: i64) -> Reponse<()> {
    etat.avec_bases(|b| {
        let (rang, local) = b.rang_id(id)?;
        Ok(b.ouvertes[rang].base.supprimer_question(local)?)
    })
}

#[tauri::command]
fn definir_active(etat: State<'_, Etat>, id: i64, active: bool) -> Reponse<()> {
    etat.avec_bases(|b| {
        let (rang, local) = b.rang_id(id)?;
        Ok(b.ouvertes[rang].base.definir_active(local, active)?)
    })
}

/// Change le domaine et/ou le niveau de plusieurs questions à la fois.
#[tauri::command]
fn classer_questions(
    etat: State<'_, Etat>,
    ids: Vec<i64>,
    domaine_id: Option<i64>,
    niveau: Option<u32>,
) -> Reponse<()> {
    etat.avec_bases(|b| b.classer_questions(&ids, domaine_id, niveau))
}

/// Questions actives par domaine et par niveau, toutes bases ouvertes réunies.
#[tauri::command]
fn bilan(etat: State<'_, Etat>) -> Reponse<Vec<LigneBilanDto>> {
    etat.avec_bases(|b| {
        let carte = b.carte_domaines()?;
        let mut lignes: BTreeMap<(String, u32), LigneBilanDto> = BTreeMap::new();
        for (rang, o) in b.ouvertes.iter().enumerate() {
            for l in o.base.bilan()? {
                let id = carte.get(&(rang, l.domaine_id)).copied().unwrap_or(0);
                lignes
                    .entry((l.domaine.to_lowercase(), l.niveau))
                    .or_insert_with(|| LigneBilanDto {
                        domaine_id: id,
                        domaine: l.domaine.clone(),
                        niveau: l.niveau,
                        nombre: 0,
                    })
                    .nombre += l.nombre;
            }
        }
        Ok(lignes.into_values().collect())
    })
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
    etat.avec_bases(|b| {
        b.compter_disponibles(&CritereSerie {
            domaine_id,
            niveau_min,
            niveau_max,
            nombre: 1,
            type_question: type_question.map(Into::into),
        })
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
    let questions = etat.avec_bases(|b| b.tirer_serie(&critere, &mut rand::rng()))?;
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
    let constructeur = tauri::Builder::default().plugin(tauri_plugin_dialog::init());
    #[cfg(mobile)]
    let constructeur = constructeur.plugin(tauri_plugin_fs::init());
    #[cfg(target_os = "android")]
    let constructeur = constructeur.plugin(android::init());
    constructeur
        .manage(Etat::default())
        .manage(EtatTest::default())
        .manage(medias::EtatMedias::default())
        .setup(|app| {
            let handle = app.handle().clone();
            // Android n'a pas de dossier temporaire commun : SQLite et la fusion de bases
            // utilisent celui de l'application.
            #[cfg(mobile)]
            if let Ok(cache) = app.path().app_cache_dir() {
                let _ = fs::create_dir_all(&cache);
                std::env::set_var("TMPDIR", cache);
            }
            let (chemins, travail) = chemins_de_demarrage(&handle);
            let etat = app.state::<Etat>();
            let voulue = chemins.get(travail).cloned();
            for chemin in chemins {
                // Une base qui ne peut pas être ouverte est laissée de côté.
                if let Err(e) = ouvrir(&handle, &etat, chemin) {
                    eprintln!("Base de démarrage non ouverte : {}", e.message);
                }
            }
            if let Ok(mut bases) = etat.bases() {
                if let Some(rang) = voulue.and_then(|c| bases.rang_de(&c)) {
                    bases.travail = rang;
                    // Chaque ouverture ci-dessus a retenu la dernière base comme base de travail :
                    // sans cela, le démarrage suivant en changerait, et avec elle l'en-tête et le
                    // logo des PDF.
                    retenir(&handle, &bases);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bases_ouvertes,
            ouvrir_base,
            fermer_base,
            choisir_base_travail,
            domaines,
            creer_domaine,
            modifier_domaine,
            supprimer_domaine,
            resumes,
            question,
            enregistrer_question,
            supprimer_question,
            definir_active,
            classer_questions,
            bilan,
            disponibles,
            demarrer_test,
            repondre,
            effacer_reponse,
            terminer_test,
            abandonner_test,
            medias::importer_medias,
            medias::oublier_medias,
            medias::lire_media,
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
            pdf::tirer_pdf,
            pdf::generer_pdf,
            pdf::corriger_pdf,
            fichiers::systeme,
            fichiers::nouveau_fichier,
            fichiers::dossier_des_bases,
            fichiers::bases_appareil,
            fichiers::importer_bases,
            fichiers::effacer_base,
            fichiers::renommer_base,
            fichiers::publier_fichiers,
            fichiers::publier_base,
            fichiers::partager,
        ])
        .run(tauri::generate_context!())
        .expect("impossible de démarrer le Concepteur");
}
