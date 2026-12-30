//! Outil des essais Android et iPad (.github/workflows/android.yml et ios.yml).
//!
//! `creer DOSSIER` : un paquet d'entraînement, un paquet d'examen, un paquet avec une vidéo et un
//! son, et leurs corrigés.
//! `corriger CORRIGE COPIE` : ouvre une copie d'examen comme le Concepteur et affiche le score.
//! `base FICHIER` : une base de questions à importer dans le Concepteur.
//! `verifier PAQUET` : ouvre un paquet du Concepteur comme le Candidat et compte ses questions.

use std::error::Error;
use std::path::Path;
use std::{env, fs};

use qcm_core::{
    Base, Domaine, FormatMedia, Media, ModeCorrection, Question, Reglages, Reponse, TypeQuestion,
};
use qcm_paquet::{corriger, exporter, Copie, Corrige, OptionsExport, PaquetOuvert, TypePaquet};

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

/// Une vidéo sur l'énoncé (une mire de 20 secondes) et un son sur une proposition.
fn question_a_ecouter() -> Result<Question, Box<dyn Error>> {
    let media = |nom: &str, donnees: &[u8]| {
        let format = FormatMedia::detecter(donnees).ok_or("format non reconnu")?;
        Ok::<_, Box<dyn Error>>(Media::nouveau(nom, format, donnees.to_vec()))
    };
    let mut q = Question::nouvelle(
        1,
        1,
        TypeQuestion::Unique,
        "Que montre cette vidéo ?",
        vec![
            Reponse::texte("Une mire", true),
            Reponse::texte("Un paysage", false),
        ],
    );
    q.id = Some(3);
    q.medias = vec![media("mire.mp4", include_bytes!("medias/video.mp4"))?];
    q.reponses[0].medias = vec![media("la.mp3", include_bytes!("medias/son.mp3"))?];
    Ok(q)
}

fn creer(dossier: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dossier)?;
    let domaines = [Domaine {
        id: 1,
        nom: "Réseaux".into(),
        description: String::new(),
    }];
    for (nom, type_paquet, questions) in [
        ("entrainement", TypePaquet::Entrainement, questions()),
        ("examen", TypePaquet::Examen, questions()),
        (
            "medias",
            TypePaquet::Entrainement,
            vec![question_a_ecouter()?],
        ),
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
        let export = exporter(&questions, &domaines, &options, MOT_DE_PASSE)?;
        fs::write(dossier.join(format!("{nom}.qcmp")), export.fichier)?;
        fs::write(
            dossier.join(format!("{nom}.corrige")),
            export.corrige.vers_octets(),
        )?;
    }
    Ok(())
}

fn base(fichier: &Path) -> Result<(), Box<dyn Error>> {
    if fichier.exists() {
        fs::remove_file(fichier)?;
    }
    let mut base = Base::ouvrir(fichier)?;
    let domaine = base.creer_domaine("Réseaux", "")?.id;
    for mut q in questions() {
        q.id = None;
        q.domaine_id = domaine;
        base.creer_question(&q)?;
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
        ["base", fichier] => base(Path::new(fichier)),
        ["verifier", paquet] => {
            let paquet = PaquetOuvert::ouvrir(&fs::read(paquet)?, MOT_DE_PASSE)?;
            println!("{} questions", paquet.nombre_questions());
            Ok(())
        }
        _ => Err("usage : essai_android creer DOSSIER | corriger CORRIGE COPIE | base FICHIER | verifier PAQUET".into()),
    }
}
