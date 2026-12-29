//! Fonctions propres à l'iPhone et à l'iPad : feuille de partage du système.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::{NSArray, NSString, NSURL};
use objc2_ui_kit::{
    UIActivityViewController, UIModalPresentationStyle, UIPopoverArrowDirection, UIView,
    UIViewController,
};
use tauri::{AppHandle, Manager};

/// « iPhone » ou « iPad », comme l'app Fichiers nomme l'appareil.
pub fn appareil() -> &'static str {
    // Le nom de machine (« iPhone17,1 », « iPad14,3 ») se lit hors du fil principal.
    let mut u: libc::utsname = unsafe { std::mem::zeroed() };
    let machine = if let Some(simule) = std::env::var_os("SIMULATOR_MODEL_IDENTIFIER") {
        simule.to_string_lossy().into_owned()
    } else if unsafe { libc::uname(&mut u) } == 0 {
        // Sans risque : `uname` termine la chaîne par un zéro.
        unsafe { std::ffi::CStr::from_ptr(u.machine.as_ptr()) }
            .to_string_lossy()
            .into_owned()
    } else {
        String::new()
    };
    if machine.starts_with("iPad") {
        "iPad"
    } else {
        "iPhone"
    }
}

/// Ouvre la feuille de partage (AirDrop, Mail, Enregistrer dans Fichiers…) avec ces fichiers.
pub fn partager(app: &AppHandle, chemins: Vec<String>) -> tauri::Result<()> {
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
        let urls: Vec<Retained<NSURL>> = chemins
            .iter()
            .map(|c| NSURL::fileURLWithPath(&NSString::from_str(c)))
            .collect();
        let objets: Vec<&AnyObject> = urls.iter().map(|u| -> &AnyObject { u }).collect();
        let elements = NSArray::from_slice(&objets);
        let feuille = unsafe {
            UIActivityViewController::initWithActivityItems_applicationActivities(
                UIActivityViewController::alloc(mtm),
                &elements,
                None,
            )
        };
        if appareil() == "iPhone" {
            // Laissée à elle-même, iOS 26 écrase la feuille dans un coin de l'écran.
            feuille.setModalPresentationStyle(UIModalPresentationStyle::FormSheet);
        } else if let Some(bulle) = feuille.popoverPresentationController() {
            // Sur iPad, la feuille est une bulle : sans point d'ancrage, l'application s'arrête.
            let taille = vue.bounds().size;
            let centre = CGPoint::new(taille.width / 2.0, taille.height / 2.0);
            bulle.setSourceView(Some(vue));
            bulle.setSourceRect(CGRect::new(centre, CGSize::new(1.0, 1.0)));
            bulle.setPermittedArrowDirections(UIPopoverArrowDirection::empty());
        }
        controleur.presentViewController_animated_completion(&feuille, true, None);
    })
}
