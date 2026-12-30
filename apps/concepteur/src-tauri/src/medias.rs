//! Sons et vidéos des questions : choix d'un fichier dans l'éditeur, lecture.
//!
//! Le contenu d'un média ne passe jamais par les objets JSON de l'interface. Un fichier choisi
//! attend ici, sous un identifiant négatif, que sa question soit enregistrée.

use std::collections::HashMap;
use std::sync::Mutex;

use qcm_core::{avertissement, valider_media, FormatMedia, Media, Question};
use qcm_interface::MediaDto;
use serde::Serialize;
use tauri::ipc::Response;
use tauri::{AppHandle, State};

use crate::bases::Bases;
use crate::dto::ErreurApi;
use crate::fichiers::lire_choisi;
use crate::{Etat, Reponse};

/// Les fichiers choisis dans l'éditeur, en attente d'enregistrement.
#[derive(Default)]
pub struct EtatMedias(Mutex<Attente>);

#[derive(Default)]
struct Attente {
    dernier: i64,
    medias: HashMap<i64, Media>,
}

fn verrou<'a>(medias: &'a State<'_, EtatMedias>) -> Reponse<std::sync::MutexGuard<'a, Attente>> {
    medias
        .0
        .lock()
        .map_err(|_| ErreurApi::simple("Erreur interne : médias verrouillés."))
}

#[derive(Serialize)]
pub struct MediasImportes {
    medias: Vec<MediaDto>,
    /// Un message par fichier refusé.
    erreurs: Vec<String>,
}

fn importer(app: &AppHandle, chemin: &str) -> Reponse<(Media, Option<&'static str>)> {
    // Sur ordinateur, inutile de charger un film entier pour le refuser.
    #[cfg(desktop)]
    if let Ok(infos) = std::fs::metadata(chemin) {
        if infos.len() > qcm_core::TAILLE_MEDIA_MAX as u64 {
            let erreur = qcm_core::ErreurValidation::MediaTropGrand {
                nom: crate::nom_fichier(std::path::Path::new(chemin)),
                taille: infos.len() as usize,
            };
            return Err(ErreurApi::simple(erreur.to_string()));
        }
    }
    let (nom, octets) = lire_choisi(app, chemin);
    let octets =
        octets.map_err(|e| ErreurApi::simple(format!("Impossible de lire « {nom} » : {e}")))?;
    // Un format inconnu est refusé par la validation, comme toutes les autres règles.
    let format = FormatMedia::detecter(&octets).unwrap_or(FormatMedia::Mp3);
    let media = Media::nouveau(nom, format, octets);
    valider_media(&media).map_err(|e| ErreurApi::simple(e.to_string()))?;
    let avis = media
        .donnees
        .as_deref()
        .and_then(|d| avertissement(d, format));
    Ok((media, avis))
}

/// Lit les fichiers choisis pour une question et les garde jusqu'à son enregistrement.
#[tauri::command(async)]
pub fn importer_medias(
    app: AppHandle,
    medias: State<'_, EtatMedias>,
    chemins: Vec<String>,
) -> Reponse<MediasImportes> {
    let mut resultat = MediasImportes {
        medias: Vec::new(),
        erreurs: Vec::new(),
    };
    for chemin in chemins {
        match importer(&app, &chemin) {
            Err(e) => resultat.erreurs.push(e.message),
            Ok((mut media, avis)) => {
                let mut attente = verrou(&medias)?;
                attente.dernier -= 1;
                let id = attente.dernier;
                media.id = Some(id);
                resultat.medias.push(MediaDto {
                    avertissement: avis.map(Into::into),
                    ..MediaDto::from(media.clone_sans_contenu())
                });
                attente.medias.insert(id, media);
            }
        }
    }
    Ok(resultat)
}

/// L'éditeur s'ouvre ou se ferme : les fichiers en attente ne serviront plus.
#[tauri::command]
pub fn oublier_medias(medias: State<'_, EtatMedias>) -> Reponse<()> {
    verrou(&medias)?.medias.clear();
    Ok(())
}

/// Contenu d'un média, en attente ou enregistré.
#[tauri::command(async)]
pub fn lire_media(
    etat: State<'_, Etat>,
    medias: State<'_, EtatMedias>,
    id: i64,
) -> Reponse<Response> {
    if id < 0 {
        let contenu = verrou(&medias)?
            .medias
            .get(&id)
            .and_then(|m| m.donnees.clone());
        return contenu
            .map(Response::new)
            .ok_or_else(|| ErreurApi::simple("Ce fichier n'est plus disponible."));
    }
    etat.avec_bases(|b| b.contenu_media(id)).map(Response::new)
}

/// Prépare les médias d'une question reçue de l'interface avant son enregistrement dans la base
/// `rang` : contenu des nouveaux, identifiants dans la base pour les autres.
pub fn preparer(
    question: &mut Question,
    medias: &State<'_, EtatMedias>,
    bases: &Bases,
    rang: usize,
) -> Reponse<()> {
    let attente = verrou(medias)?;
    for m in question
        .medias
        .iter_mut()
        .chain(question.reponses.iter_mut().flat_map(|r| &mut r.medias))
    {
        let id = m.id.unwrap_or_default();
        if id < 0 {
            *m = attente.medias.get(&id).cloned().ok_or_else(|| {
                ErreurApi::simple(format!("Choisissez à nouveau le fichier « {} ».", m.nom))
            })?;
        } else {
            let (rang_media, local) = bases.rang_id(id)?;
            if rang_media != rang {
                return Err(ErreurApi::simple("Ce média vient d'une autre base."));
            }
            m.id = Some(local);
        }
    }
    Ok(())
}
