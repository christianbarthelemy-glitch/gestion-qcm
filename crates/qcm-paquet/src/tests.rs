use std::time::Duration;

use qcm_core::{CritereSerie, Domaine, ModeCorrection, Question, Reglages, Reponse, TypeQuestion};
use rand::rngs::StdRng;
use rand::SeedableRng;

use super::*;

pub(crate) const MDP: &str = "cheval correct agrafe";

const PNG: [u8; 9] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0];

pub(crate) fn question(id: i64, domaine_id: i64, niveau: u32, enonce: &str) -> Question {
    let mut q = Question::nouvelle(
        domaine_id,
        niveau,
        TypeQuestion::Multiple,
        enonce,
        vec![
            Reponse::texte("bonne 1", true),
            Reponse::texte("fausse", false),
            Reponse::texte("bonne 2", true),
        ],
    );
    q.id = Some(id);
    q.explication = Some(format!("Explication {id}"));
    q
}

pub(crate) fn domaines() -> Vec<Domaine> {
    vec![
        Domaine {
            id: 1,
            nom: "Réseaux".into(),
            description: String::new(),
        },
        Domaine {
            id: 2,
            nom: "Sécurité".into(),
            description: String::new(),
        },
        Domaine {
            id: 3,
            nom: "Vide".into(),
            description: String::new(),
        },
    ]
}

pub(crate) fn questions() -> Vec<Question> {
    let mut qs: Vec<Question> = (1..=6)
        .map(|i| {
            question(
                i,
                1,
                (i as u32 - 1) % 3 + 1,
                &format!("Question réseau {i}"),
            )
        })
        .collect();
    qs.push(question(7, 2, 1, "Question sécurité"));
    qs[0].images.push(Image {
        id: Some(9),
        nom: "schema.png".into(),
        format: FormatImage::Png,
        donnees: PNG.to_vec(),
    });
    qs
}

pub(crate) fn options(type_paquet: TypePaquet) -> OptionsExport {
    OptionsExport {
        type_paquet,
        version: 3,
        titre: "Centre de formation".into(),
        cree_le: "2026-12-22 09:30".into(),
        reglages: Reglages {
            mode: ModeCorrection::Immediate,
            duree: Some(Duration::from_secs(20 * 60)),
            afficher_corrige: true,
        },
        type_questions: None,
    }
}

#[test]
fn aller_retour_entrainement() {
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, MDP).unwrap();

    assert_eq!(paquet.type_paquet(), TypePaquet::Entrainement);
    assert_eq!(paquet.version(), 3);
    assert_eq!(paquet.titre(), "Centre de formation");
    assert_eq!(paquet.nombre_questions(), 7);
    let noms: Vec<_> = paquet.domaines().iter().map(|d| d.nom.as_str()).collect();
    assert_eq!(
        noms,
        ["Réseaux", "Sécurité"],
        "un domaine sans question n'est pas exporté"
    );
    assert_eq!(paquet.reglages().mode, ModeCorrection::Immediate);
    assert_eq!(paquet.reglages().duree, Some(Duration::from_secs(1200)));
    assert_eq!(paquet.niveaux(1), [1, 2, 3]);
    assert_eq!(paquet.disponibles(1, 2, 3, None).len(), 4);

    let q = paquet.question(0).unwrap();
    assert_eq!(q.enonce, "Question réseau 1");
    assert_eq!(q.type_question, TypeQuestion::Multiple);
    assert_eq!(q.images[0].donnees, PNG);
    let c = paquet.correction(0).unwrap().unwrap();
    assert_eq!(c.explication.as_deref(), Some("Explication 1"));
    // Les bonnes réponses du paquet désignent bien les propositions « bonne 1 » et « bonne 2 ».
    let mut bonnes: Vec<_> = q
        .propositions
        .iter()
        .filter(|p| c.bonnes.contains(&p.id))
        .map(|p| p.texte.as_str())
        .collect();
    bonnes.sort();
    assert_eq!(bonnes, ["bonne 1", "bonne 2"]);
}

#[test]
fn les_propositions_sont_renumerotees() {
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, MDP).unwrap();
    for rang in 0..paquet.nombre_questions() {
        let ids: Vec<i64> = paquet
            .question(rang)
            .unwrap()
            .propositions
            .iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(ids, [0, 1, 2]);
    }
}

#[test]
fn un_examen_ne_contient_aucune_correction() {
    let fichier = exporter(&questions(), &domaines(), &options(TypePaquet::Examen), MDP)
        .unwrap()
        .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, MDP).unwrap();
    for rang in 0..paquet.nombre_questions() {
        assert_eq!(paquet.correction(rang).unwrap(), None);
    }
    // Pas de correction immédiate ni de corrigé possibles sans correction.
    assert_eq!(paquet.reglages().mode, ModeCorrection::AlaFin);
    assert!(!paquet.reglages().afficher_corrige);
}

#[test]
fn le_fichier_ne_contient_aucun_texte_en_clair() {
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    let contient = |motif: &[u8]| fichier.windows(motif.len()).any(|w| w == motif);
    assert!(!contient(b"Question r"));
    assert!(!contient(b"bonne 1"));
    assert!(!contient(b"Explication"));
    assert!(!contient(&PNG[..8]), "les images sont chiffrées");
}

#[test]
fn un_mauvais_mot_de_passe_est_refuse() {
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    assert_eq!(
        PaquetOuvert::ouvrir(&fichier, "autre mot de passe").err(),
        Some(ErreurPaquet::MotDePasseIncorrect)
    );
    let autre = CleSecrete::depuis_octets(&[7u8; 32]).unwrap();
    assert_eq!(
        PaquetOuvert::ouvrir_avec_cle(&fichier, &autre).err(),
        Some(ErreurPaquet::MotDePasseIncorrect)
    );
}

#[test]
fn la_cle_retenue_rouvre_le_paquet() {
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    let cle = PaquetOuvert::ouvrir(&fichier, MDP).unwrap().cle().clone();
    let paquet = PaquetOuvert::ouvrir_avec_cle(&fichier, &cle).unwrap();
    assert_eq!(paquet.question(0).unwrap().enonce, "Question réseau 1");
}

#[test]
fn mot_de_passe_trop_court_refuse() {
    assert_eq!(
        exporter(
            &questions(),
            &domaines(),
            &options(TypePaquet::Examen),
            "court"
        )
        .err(),
        Some(ErreurPaquet::MotDePasseTropCourt)
    );
}

#[test]
fn un_paquet_modifie_est_refuse() {
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    for position in [
        6,
        fichier.len() / 3,
        fichier.len() / 2,
        fichier.len() - 40,
        fichier.len() - 1,
    ] {
        let mut altere = fichier.clone();
        altere[position] ^= 0x01;
        assert!(
            PaquetOuvert::ouvrir(&altere, MDP).is_err(),
            "octet {position} modifié"
        );
    }
}

#[test]
fn fichier_quelconque_refuse() {
    assert_eq!(
        PaquetOuvert::ouvrir(b"bonjour", MDP).err(),
        Some(ErreurPaquet::PasUnPaquet)
    );
    assert_eq!(
        PaquetOuvert::ouvrir(&[0u8; 200], MDP).err(),
        Some(ErreurPaquet::PasUnPaquet)
    );
}

#[test]
fn tirage_dans_le_paquet() {
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, MDP).unwrap();
    let mut rng = StdRng::seed_from_u64(1);
    let critere = CritereSerie {
        domaine_id: 1,
        niveau_min: 1,
        niveau_max: 2,
        nombre: 4,
        type_question: None,
    };
    let serie = paquet.tirer(&critere, &mut rng).unwrap();
    assert_eq!(serie.len(), 4);
    let distinctes: BTreeSet<_> = serie.iter().collect();
    assert_eq!(distinctes.len(), 4);
    assert!(paquet
        .tirer(
            &CritereSerie {
                nombre: 5,
                ..critere
            },
            &mut rng
        )
        .is_err());
}

#[test]
fn export_vide_ou_invalide_refuse() {
    assert_eq!(
        exporter(&[], &domaines(), &options(TypePaquet::Examen), MDP).err(),
        Some(ErreurPaquet::Vide)
    );
    let mut qs = questions();
    qs[2].reponses.iter_mut().for_each(|r| r.correcte = false);
    assert!(matches!(
        exporter(&qs, &domaines(), &options(TypePaquet::Examen), MDP),
        Err(ErreurPaquet::QuestionInvalide { id: 3, .. })
    ));
}

#[test]
fn empreinte_sha256() {
    assert_eq!(
        empreinte(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn le_corrige_correspond_au_paquet() {
    let export = exporter(&questions(), &domaines(), &options(TypePaquet::Examen), MDP).unwrap();
    let paquet = PaquetOuvert::ouvrir(&export.fichier, MDP).unwrap();
    let corrige = Corrige::depuis_octets(&export.corrige.vers_octets()).unwrap();
    assert_eq!(corrige.id_paquet, paquet.id());
    assert_eq!(corrige.version, 3);
    assert_eq!(corrige.questions.len(), 7);
    let (id, bonnes) = &corrige.questions[0];
    assert_eq!(*id, 1);
    let q = paquet.question(0).unwrap();
    let mut textes: Vec<_> = q
        .propositions
        .iter()
        .filter(|p| bonnes.contains(&p.id))
        .map(|p| p.texte.as_str())
        .collect();
    textes.sort();
    assert_eq!(textes, ["bonne 1", "bonne 2"]);
}

/// Questions 1 à 6 (Réseaux) : les questions 1 et 2 à réponse unique, les autres multiples.
fn questions_mixtes() -> Vec<Question> {
    let mut qs = questions();
    for q in qs.iter_mut().take(2) {
        q.type_question = TypeQuestion::Unique;
        q.reponses[2].correcte = false;
    }
    qs
}

#[test]
fn series_d_un_seul_type() {
    let fichier = exporter(
        &questions_mixtes(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, MDP).unwrap();
    assert_eq!(paquet.type_impose(), None);
    assert_eq!(paquet.disponibles(1, 1, 3, None).len(), 6);
    assert_eq!(
        paquet.disponibles(1, 1, 3, Some(TypeQuestion::Unique)),
        [0, 1]
    );
    assert_eq!(
        paquet
            .disponibles(1, 1, 3, Some(TypeQuestion::Multiple))
            .len(),
        4
    );
    let mut rng = StdRng::seed_from_u64(2);
    let critere = CritereSerie {
        domaine_id: 1,
        niveau_min: 1,
        niveau_max: 3,
        nombre: 2,
        type_question: Some(TypeQuestion::Unique),
    };
    for _ in 0..10 {
        for rang in paquet.tirer(&critere, &mut rng).unwrap() {
            assert_eq!(
                paquet.question(rang).unwrap().type_question,
                TypeQuestion::Unique
            );
        }
    }
    assert!(paquet
        .tirer(
            &CritereSerie {
                nombre: 3,
                ..critere
            },
            &mut rng
        )
        .is_err());
}

#[test]
fn le_type_impose_par_le_concepteur_l_emporte() {
    let mut opts = options(TypePaquet::Examen);
    opts.type_questions = Some(TypeQuestion::Multiple);
    let fichier = exporter(&questions_mixtes(), &domaines(), &opts, MDP)
        .unwrap()
        .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, MDP).unwrap();
    assert_eq!(paquet.type_impose(), Some(TypeQuestion::Multiple));
    // Même si le candidat demande l'autre type, seul le type imposé est proposé.
    assert_eq!(
        paquet
            .disponibles(1, 1, 3, Some(TypeQuestion::Unique))
            .len(),
        4
    );
    assert_eq!(paquet.disponibles(1, 1, 3, None).len(), 4);
}

fn questions_avec_medias() -> Vec<Question> {
    let son = |nom: &str, contenu: &str| {
        let contenu = format!("ID3{contenu}").into_bytes();
        Media::nouveau(nom, FormatMedia::Mp3, contenu)
    };
    let mut qs = questions();
    qs[1].medias.push(son("dialogue.mp3", "dialogue"));
    qs[1].reponses[0]
        .medias
        .push(son("la-bonne.mp3", "son de bonne 1"));
    qs[1].reponses[1]
        .medias
        .push(son("piege.mp3", "son de fausse"));
    qs
}

#[test]
fn les_medias_suivent_leur_question_et_leur_proposition() {
    let export = exporter(
        &questions_avec_medias(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        MDP,
    )
    .unwrap();
    let fichier = export.fichier;
    // Le début du fichier suffit pour ouvrir le paquet, sans lire les médias.
    let mut source = std::io::Cursor::new(&fichier);
    let tete = lire_tete(&mut source).unwrap();
    assert_eq!(tete.len(), fichier.len() - (3 * 3 + 8 + 14 + 13 + 3 * 16));
    let paquet = PaquetOuvert::ouvrir(&tete, MDP).unwrap();
    paquet.verifier_medias(&fichier).unwrap();

    assert!(paquet.question(0).unwrap().medias.is_empty());
    assert_eq!(paquet.question(0).unwrap().images[0].donnees, PNG);
    let q = paquet.question(1).unwrap();
    assert_eq!((q.medias[0].taille, q.medias[0].nom.as_str()), (11, ""));
    let mut contenu = |m: &Media| {
        let rang = m.id.unwrap() as usize;
        String::from_utf8(paquet.media(rang, &mut source).unwrap().to_vec()).unwrap()
    };
    assert_eq!(contenu(&q.medias[0]), "ID3dialogue");
    for p in &q.propositions {
        match p.texte.as_str() {
            "bonne 2" => assert!(p.medias.is_empty()),
            texte => assert_eq!(contenu(&p.medias[0]), format!("ID3son de {texte}")),
        }
    }
    assert_eq!(
        paquet.media(3, &mut source).err(),
        Some(ErreurPaquet::MediaInconnu(4))
    );
    for motif in ["dialogue", "la-bonne", "piege", "audio/"] {
        assert!(!fichier.windows(motif.len()).any(|w| w == motif.as_bytes()));
    }
}

#[test]
fn un_media_modifie_deplace_ou_coupe_est_refuse() {
    let fichier = exporter(
        &questions_avec_medias(),
        &domaines(),
        &options(TypePaquet::Examen),
        MDP,
    )
    .unwrap()
    .fichier;
    let verifier = |f: &[u8]| PaquetOuvert::ouvrir(f, MDP).and_then(|p| p.verifier_medias(f));
    assert_eq!(verifier(&fichier), Ok(()));
    let n = fichier.len();
    for position in [5, 20, n / 2, n - 60, n - 1] {
        let mut altere = fichier.clone();
        altere[position] ^= 1;
        assert!(verifier(&altere).is_err(), "octet {position} modifié");
    }
    assert!(verifier(&fichier[..n - 1]).is_err());
    assert!(verifier(&[&fichier[..], b"x"].concat()).is_err());
    assert!(verifier(&fichier[..10]).is_err());
}

#[test]
fn sans_media_le_paquet_reste_lisible_par_la_version_0_7() {
    let fichier = exporter(&questions(), &domaines(), &options(TypePaquet::Examen), MDP)
        .unwrap()
        .fichier;
    assert_eq!(fichier[4], 3);
    let tete = lire_tete(&mut std::io::Cursor::new(&fichier)).unwrap();
    assert_eq!(tete, fichier);
    PaquetOuvert::ouvrir(&fichier, MDP)
        .unwrap()
        .verifier_medias(&fichier)
        .unwrap();
}
