//! Outil des essais Android et iPad (.github/workflows/android.yml et ipad.yml).
//!
//! `creer DOSSIER` : un paquet d'entraînement, un paquet d'examen et leurs corrigés.
//! `corriger CORRIGE COPIE` : ouvre une copie d'examen comme le Concepteur et affiche le score.

use std::error::Error;
use std::path::Path;
use std::{env, fs};

use qcm_core::{Domaine, ModeCorrection, Question, Reglages, Reponse, TypeQuestion};
use qcm_paquet::{corriger, exporter, Copie, Corrige, OptionsExport, TypePaquet};

const MOT_DE_PASSE: &str = "essai-android";

fn questions() -> Vec<Question> {
    let mut unique = Question::nouvelle(
        1,
        1,
        TypeQuestion::Unique,
        "Quel appareil relie plusieurs réseaux entre eux ?",
        vec![
            Reponse::texte("Un routeur", true),
            Reponse::texte("Un écran", false),
            Reponse::texte("Un clavier", false),
        ],
    );
    unique.id = Some(1);
    unique.explication = Some("Le routeur choisit le chemin des paquets.".into());
    let mut multiple = Question::nouvelle(
        1,
        1,
        TypeQuestion::Multiple,
        "Que fait ce programme ?\n\nfor i in range(3):\n    print(\"une ligne de code assez longue pour dépasser\", i)",
        vec![
            Reponse::texte("Il affiche trois lignes", true),
            Reponse::texte("Il commence à zéro", true),
            Reponse::texte("Il ne finit jamais", false),
        ],
    );
    multiple.id = Some(2);
    vec![unique, multiple]
}

fn creer(dossier: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dossier)?;
    let domaines = [Domaine {
        id: 1,
        nom: "Réseaux".into(),
        description: String::new(),
    }];
    for (nom, type_paquet) in [
        ("entrainement", TypePaquet::Entrainement),
        ("examen", TypePaquet::Examen),
    ] {
        let options = OptionsExport {
            type_paquet,
            version: 1,
            titre: format!("Essai {nom}"),
            cree_le: "2026-12-23 12:00".into(),
            reglages: Reglages {
                mode: ModeCorrection::AlaFin,
                duree: None,
                afficher_corrige: true,
            },
            type_questions: None,
        };
        let export = exporter(&questions(), &domaines, &options, MOT_DE_PASSE)?;
        fs::write(dossier.join(format!("{nom}.qcmp")), export.fichier)?;
        fs::write(
            dossier.join(format!("{nom}.corrige")),
            export.corrige.vers_octets(),
        )?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["creer", dossier] => creer(Path::new(dossier)),
        ["corriger", corrige, copie] => {
            let corrige = Corrige::depuis_octets(&fs::read(corrige)?)?;
            let copie = Copie::ouvrir(&fs::read(copie)?, &corrige)?;
            let r = corriger(&copie, &corrige)?;
            println!(
                "{} {} : {} / {}",
                copie.nom, copie.prenom, r.justes, r.total
            );
            Ok(())
        }
        _ => Err("usage : essai_android creer DOSSIER | corriger CORRIGE COPIE".into()),
    }
}
