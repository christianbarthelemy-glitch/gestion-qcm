//! Fenêtre « Réglages » : dossiers par défaut, emplacement de la base, fusion et division
//! de bases. Les dossiers sont retenus pour ce poste (fichier `reglages.json`), pas dans
//! la base.

use std::fs;
use std::path::{Path, PathBuf};

use qcm_core::{fusionner, Base, Selection};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::dto::ErreurApi;
use crate::{infos, retenir, Etat, InfoBase, Reponse};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ReglagesPoste {
    /// Dossier proposé pour enregistrer les sujets PDF et ouvrir les PDF remplis.
    pub dossier_pdf: Option<String>,
    /// Dossier proposé pour les bases (ouvrir, créer, fusionner, diviser).
    pub dossier_bases: Option<String>,
    /// Dossier proposé pour les paquets et les copies d'examen.
    pub dossier_paquets: Option<String>,
    /// Signe qui relie par OU les mots clés d'une recherche (« | » par défaut).
    pub separateur_recherche: Option<String>,
    /// Présentation : « auto » (par défaut, selon la largeur de l'écran), « petit » ou « grand ».
    pub affichage: Option<String>,
}

fn fichier_reglages(app: &AppHandle) -> Reponse<PathBuf> {
    app.path()
        .app_config_dir()
        .map(|d| d.join("reglages.json"))
        .map_err(|e| ErreurApi::simple(format!("Dossier des réglages introuvable : {e}")))
}

fn erreur_fichier(action: &str, chemin: &Path, e: std::io::Error) -> ErreurApi {
    ErreurApi::simple(format!("Impossible {action} {} : {e}", chemin.display()))
}

#[tauri::command]
pub fn reglages_poste(app: AppHandle) -> Reponse<ReglagesPoste> {
    let fichier = fichier_reglages(&app)?;
    Ok(fs::read_to_string(fichier)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default())
}

#[tauri::command]
pub fn enregistrer_reglages_poste(app: AppHandle, reglages: ReglagesPoste) -> Reponse<()> {
    let fichier = fichier_reglages(&app)?;
    if let Some(dossier) = fichier.parent() {
        fs::create_dir_all(dossier).map_err(|e| erreur_fichier("de créer", dossier, e))?;
    }
    let texte = serde_json::to_string_pretty(&reglages).unwrap_or_default();
    fs::write(&fichier, texte).map_err(|e| erreur_fichier("d'écrire", &fichier, e))
}

fn chemin_base_ouverte(etat: &Etat) -> Reponse<PathBuf> {
    Ok(etat.bases()?.travail()?.chemin.clone())
}

/// Déplace la base de travail : copie complète à l'emplacement choisi, ouverture de la copie
/// à sa place, puis suppression de l'ancien fichier.
#[tauri::command]
pub fn deplacer_base(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: String,
) -> Reponse<Vec<InfoBase>> {
    let nouveau = PathBuf::from(&chemin);
    let mut bases = etat.bases()?;
    let ancien = bases.travail()?.chemin.clone();
    if nouveau == ancien {
        return infos(&bases);
    }
    if bases.rang_de(&nouveau).is_some() {
        return Err(ErreurApi::simple(
            "Une base ouverte occupe déjà cet emplacement.",
        ));
    }
    bases.travail()?.base.copier_vers(&nouveau)?;
    let copie = Base::ouvrir(&nouveau)?;
    {
        let o = bases.travail_mut()?;
        o.base = copie;
        o.chemin = nouveau;
    }
    retenir(&app, &bases);
    if let Err(e) = fs::remove_file(&ancien) {
        return Err(ErreurApi::simple(format!(
            "La base a été copiée et ouverte à son nouvel emplacement, mais l'ancien fichier \
             n'a pas pu être supprimé ({e}) : {}",
            ancien.display()
        )));
    }
    infos(&bases)
}

#[derive(Serialize)]
pub struct QuestionSignaleeDto {
    base: String,
    domaine: String,
    enonce: String,
}

#[derive(Serialize)]
pub struct RapportFusionDto {
    chemin: String,
    questions: usize,
    domaines: usize,
    doublons: Vec<QuestionSignaleeDto>,
    a_verifier: Vec<QuestionSignaleeDto>,
}

/// Réunit plusieurs bases dans une nouvelle, sans modifier les bases d'origine.
#[tauri::command]
pub fn fusionner_bases(sources: Vec<String>, destination: String) -> Reponse<RapportFusionDto> {
    let sources: Vec<PathBuf> = sources.into_iter().map(PathBuf::from).collect();
    let destination = PathBuf::from(destination);
    if sources.len() < 2 {
        return Err(ErreurApi::simple(
            "Choisissez au moins deux bases à fusionner.",
        ));
    }
    if sources.contains(&destination) {
        return Err(ErreurApi::simple(
            "La nouvelle base doit être un nouveau fichier.",
        ));
    }
    let r = fusionner(&sources, &destination)?;
    let dto = |l: Vec<qcm_core::QuestionSignalee>| {
        l.into_iter()
            .map(|q| QuestionSignaleeDto {
                base: q.base,
                domaine: q.domaine,
                enonce: q.enonce,
            })
            .collect()
    };
    Ok(RapportFusionDto {
        chemin: destination.display().to_string(),
        questions: r.questions,
        domaines: r.domaines,
        doublons: dto(r.doublons),
        a_verifier: dto(r.a_verifier),
    })
}

#[derive(Debug, Deserialize)]
pub struct SelectionDto {
    /// Domaines à garder ; vide : tous.
    domaines: Vec<i64>,
    niveau_min: u32,
    niveau_max: u32,
}

/// Écrit une nouvelle base avec une partie des questions de la base ouverte.
#[tauri::command]
pub fn extraire_base(
    etat: State<'_, Etat>,
    destination: String,
    selection: SelectionDto,
) -> Reponse<usize> {
    let destination = PathBuf::from(destination);
    if destination == chemin_base_ouverte(&etat)? {
        return Err(ErreurApi::simple(
            "La nouvelle base doit être un nouveau fichier.",
        ));
    }
    etat.avec_bases(|b| {
        // Domaines choisis dans l'interface (identifiants globaux) → domaines de la base de
        // travail ; un domaine absent de cette base est ignoré.
        let mut locaux = Vec::new();
        for id in &selection.domaines {
            let d = b.domaine(*id)?;
            if let Some((_, l)) = d.membres.iter().find(|(r, _)| *r == b.travail) {
                locaux.push(*l);
            }
        }
        if !selection.domaines.is_empty() && locaux.is_empty() {
            return Err(ErreurApi::simple(
                "Aucun des domaines choisis n'est dans la base de travail.",
            ));
        }
        Ok(b.travail()?.base.extraire(
            &destination,
            &Selection {
                domaines: locaux,
                niveau_min: selection.niveau_min,
                niveau_max: selection.niveau_max,
            },
        )?)
    })
}

#[derive(Serialize)]
pub struct BaseProduiteDto {
    domaine: String,
    chemin: String,
    questions: usize,
}

/// Une nouvelle base par domaine de la base ouverte, dans le dossier choisi.
#[tauri::command]
pub fn diviser_base(etat: State<'_, Etat>, dossier: String) -> Reponse<Vec<BaseProduiteDto>> {
    let ouverte = chemin_base_ouverte(&etat)?;
    let prefixe = ouverte
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "banque".into());
    let produites =
        etat.avec_base(|b: &mut Base| b.diviser_par_domaine(Path::new(&dossier), &prefixe))?;
    Ok(produites
        .into_iter()
        .map(|p| BaseProduiteDto {
            domaine: p.domaine,
            chemin: p.chemin.display().to_string(),
            questions: p.questions,
        })
        .collect())
}
