// Pas de fenêtre de console sous Windows dans la version livrée.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    qcm_concepteur_lib::run()
}
