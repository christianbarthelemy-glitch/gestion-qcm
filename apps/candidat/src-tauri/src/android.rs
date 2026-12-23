//! Pont vers le code Kotlin de l'application Android (CopiesPlugin.kt). Ces fonctions ne sont
//! pas des commandes : l'interface ne peut pas les appeler directement.

use base64::prelude::{Engine, BASE64_STANDARD};
use serde::{Deserialize, Serialize};
use tauri::plugin::mobile::PluginInvokeError;
use tauri::plugin::{Builder, PluginHandle, TauriPlugin};
use tauri::{Manager, Runtime};

pub struct Copies<R: Runtime>(PluginHandle<R>);

#[derive(Serialize)]
struct AEnregistrer<'a> {
    nom: &'a str,
    contenu: String,
}

#[derive(Serialize)]
struct APartager<'a> {
    uri: &'a str,
}

#[derive(Deserialize)]
pub struct CopieEnregistree {
    pub uri: String,
    /// Emplacement lisible, à afficher au candidat.
    pub emplacement: String,
}

impl<R: Runtime> Copies<R> {
    pub fn enregistrer(
        &self,
        nom: &str,
        contenu: &[u8],
    ) -> Result<CopieEnregistree, PluginInvokeError> {
        let contenu = BASE64_STANDARD.encode(contenu);
        self.0
            .run_mobile_plugin("enregistrer", AEnregistrer { nom, contenu })
    }

    pub fn partager(&self, uri: &str) -> Result<(), PluginInvokeError> {
        self.0.run_mobile_plugin("partager", APartager { uri })
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("copies")
        .setup(|app, api| {
            let handle = api.register_android_plugin("fr.qcm.candidat", "CopiesPlugin")?;
            app.manage(Copies(handle));
            Ok(())
        })
        .build()
}
