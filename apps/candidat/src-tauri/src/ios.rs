//! Fonctions propres à l'iPad : feuille de partage du système et sauvegardes.

use std::path::Path;

use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSNumber, NSString, NSURLIsExcludedFromBackupKey, NSURL};
use objc2_ui_kit::{UIActivityViewController, UIPopoverArrowDirection, UIView, UIViewController};
use tauri::{AppHandle, Manager};

/// Ouvre la feuille de partage (AirDrop, Mail, Enregistrer dans Fichiers…) avec ce fichier.
pub fn partager(app: &AppHandle, chemin: String) -> tauri::Result<()> {
    let fenetre = app
        .get_webview_window("main")
        .ok_or(tauri::Error::WindowNotFound)?;
    fenetre.with_webview(move |page| {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        // Sans risque : Tauri garantit ces deux pointeurs pendant l'appel, sur le fil principal.
        let (controleur, vue) = unsafe {
            (
                &*page.view_controller().cast::<UIViewController>(),
                &*page.inner().cast::<UIView>(),
            )
        };
        let url = NSURL::fileURLWithPath(&NSString::from_str(&chemin));
        let url: &AnyObject = &url;
        let elements = NSArray::from_slice(&[url]);
        let feuille = unsafe {
            UIActivityViewController::initWithActivityItems_applicationActivities(
                UIActivityViewController::alloc(mtm),
                &elements,
                None,
            )
        };
        // Sur iPad, la feuille est une bulle : sans point d'ancrage, l'application s'arrête.
        if let Some(bulle) = feuille.popoverPresentationController() {
            let taille = vue.bounds().size;
            let centre = CGPoint::new(taille.width / 2.0, taille.height / 2.0);
            bulle.setSourceView(Some(vue));
            bulle.setSourceRect(CGRect::new(centre, CGSize::new(1.0, 1.0)));
            bulle.setPermittedArrowDirections(UIPopoverArrowDirection::empty());
        }
        controleur.presentViewController_animated_completion(&feuille, true, None);
    })
}

/// Le paquet installé et sa clé restent sur cet iPad : ni iCloud, ni sauvegarde sur ordinateur.
pub fn exclure_des_sauvegardes(dossier: &Path) {
    let url = NSURL::fileURLWithPath(&NSString::from_str(&dossier.to_string_lossy()));
    let oui = NSNumber::new_bool(true);
    // Un échec ne gêne pas le candidat : le paquet reste chiffré dans la sauvegarde.
    let _ = unsafe { url.setResourceValue_forKey_error(Some(&oui), NSURLIsExcludedFromBackupKey) };
}
