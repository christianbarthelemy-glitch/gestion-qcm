//! Pont vers le code Kotlin de l'application Android (PartagePlugin.kt). Ces fonctions ne sont
//! pas des commandes : l'interface ne peut pas les appeler directement.

use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::plugin::mobile::PluginInvokeError;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, Runtime};

pub struct Partage<R: Runtime>(PluginHandle<R>);

#[derive(Serialize)]
struct AEnregistrer<'a> {
    chemin: &'a Path,
    dossier: &'a str,
}

#[derive(Serialize)]
struct APartager<'a> {
    uris: &'a [String],
}

#[derive(Serialize)]
struct ANommer<'a> {
    uri: &'a str,
}

#[derive(Deserialize)]
struct Nom {
    nom: Option<String>,
}

#[derive(Deserialize)]
pub struct FichierEnregistre {
    pub uri: String,
    /// Emplacement lisible, à afficher.
    pub emplacement: String,
}

impl<R: Runtime> Partage<R> {
    /// Copie ce fichier de l'application dans « Documents/QCM Concepteur/<dossier> ».
    pub fn enregistrer(
        &self,
        chemin: &Path,
        dossier: &str,
    ) -> Result<FichierEnregistre, PluginInvokeError> {
        self.0
            .run_mobile_plugin("enregistrer", AEnregistrer { chemin, dossier })
    }

    pub fn partager(&self, uris: &[String]) -> Result<(), PluginInvokeError> {
        self.0.run_mobile_plugin("partager", APartager { uris })
    }

    /// Nom du fichier derrière une adresse `content://`.
    pub fn nom(&self, uri: &str) -> Option<String> {
        self.0
            .run_mobile_plugin::<Nom>("nom", ANommer { uri })
            .ok()
            .and_then(|n| n.nom)
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("partage")
        .setup(|app, api| {
            let handle = api.register_android_plugin("fr.qcm.concepteur", "PartagePlugin")?;
            app.manage(Partage(handle));
            Ok(())
        })
        .build()
}
