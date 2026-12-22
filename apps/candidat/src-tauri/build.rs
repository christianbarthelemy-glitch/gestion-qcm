//! Intègre au logiciel Candidat les clés de l'organisation et, s'il est fourni, un paquet.
//!
//! - Clés : fichier désigné par `QCM_CLES_CANDIDAT`, sinon `cles-candidat.txt` à côté de
//!   ce fichier (produit par le Concepteur, onglet « Paquet candidat »). Sans clés, des clés
//!   de démonstration sont tirées au hasard : ce logiciel n'ouvrira alors aucun vrai paquet.
//! - Paquet : fichier désigné par `QCM_PAQUET`, sinon `paquet.qcmp` à côté de ce fichier.
//!   Il est vérifié avec les clés avant d'être intégré.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

use qcm_paquet::{ClesCandidat, Identite, PaquetOuvert};
use rand::RngCore;

fn chemin(variable: &str, defaut: &str) -> PathBuf {
    println!("cargo:rerun-if-env-changed={variable}");
    let dossier = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let chemin = env::var_os(variable)
        .map(PathBuf::from)
        .unwrap_or_else(|| dossier.join(defaut));
    println!("cargo:rerun-if-changed={}", chemin.display());
    chemin
}

fn octets(liste: &[u8]) -> String {
    liste.iter().fold(String::new(), |mut s, o| {
        let _ = write!(s, "{o},");
        s
    })
}

fn main() {
    tauri_build::build();

    let chemin_cles = chemin("QCM_CLES_CANDIDAT", "cles-candidat.txt");
    let (cles, demonstration) = if chemin_cles.is_file() {
        let texte = fs::read_to_string(&chemin_cles).expect("fichier de clés illisible");
        let cles = ClesCandidat::depuis_texte(&texte).unwrap_or_else(|_| {
            panic!(
                "{} n'est pas un fichier de clés pour le logiciel Candidat",
                chemin_cles.display()
            )
        });
        (cles, false)
    } else {
        println!(
            "cargo:warning=Pas de fichier {} : clés de démonstration, aucun vrai paquet ne pourra être ouvert.",
            chemin_cles.display()
        );
        (Identite::generer().cles_candidat(), true)
    };

    // Les clés ne figurent pas telles quelles dans l'exécutable.
    let mut masque = [0u8; 64];
    rand::rng().fill_bytes(&mut masque);
    let brutes = cles.vers_octets();
    let masquees: Vec<u8> = brutes.iter().zip(masque).map(|(a, b)| a ^ b).collect();

    let chemin_paquet = chemin("QCM_PAQUET", "paquet.qcmp");
    let paquet = if chemin_paquet.is_file() {
        let contenu = fs::read(&chemin_paquet).expect("paquet illisible");
        if let Err(e) = PaquetOuvert::ouvrir(&contenu, &cles) {
            panic!("{} ne peut pas être intégré : {e}", chemin_paquet.display());
        }
        format!(
            "Some(include_bytes!({:?}))",
            chemin_paquet.canonicalize().unwrap()
        )
    } else {
        "None".to_owned()
    };

    let code = format!(
        "pub const MASQUE: [u8; 64] = [{}];\n\
         pub const CLES: [u8; 64] = [{}];\n\
         pub const DEMONSTRATION: bool = {demonstration};\n\
         pub const PAQUET: Option<&[u8]> = {paquet};\n",
        octets(&masque),
        octets(&masquees),
    );
    let sortie = PathBuf::from(env::var("OUT_DIR").unwrap()).join("embarque.rs");
    fs::write(sortie, code).unwrap();
}
