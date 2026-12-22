use std::time::Duration;

use qcm_core::{CritereSerie, Domaine, ModeCorrection, Question, Reglages, Reponse, TypeQuestion};
use rand::rngs::StdRng;
use rand::SeedableRng;

use super::*;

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
    }
}

#[test]
fn aller_retour_entrainement() {
    let identite = Identite::generer();
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        &identite,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, &identite.cles_candidat()).unwrap();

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
    assert_eq!(paquet.disponibles(1, 2, 3).len(), 4);
    assert_eq!(paquet.cle_resultats(), identite.cle_publique_resultats());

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
    let identite = Identite::generer();
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        &identite,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, &identite.cles_candidat()).unwrap();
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
    let identite = Identite::generer();
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Examen),
        &identite,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, &identite.cles_candidat()).unwrap();
    for rang in 0..paquet.nombre_questions() {
        assert_eq!(paquet.correction(rang).unwrap(), None);
    }
    // Pas de correction immédiate ni de corrigé possibles sans correction.
    assert_eq!(paquet.reglages().mode, ModeCorrection::AlaFin);
    assert!(!paquet.reglages().afficher_corrige);
}

#[test]
fn le_fichier_ne_contient_aucun_texte_en_clair() {
    let identite = Identite::generer();
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        &identite,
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
fn une_autre_organisation_ne_peut_pas_ouvrir_le_paquet() {
    let identite = Identite::generer();
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        &identite,
    )
    .unwrap()
    .fichier;
    assert_eq!(
        PaquetOuvert::ouvrir(&fichier, &Identite::generer().cles_candidat()).err(),
        Some(ErreurPaquet::SignatureInvalide)
    );
}

#[test]
fn un_paquet_modifie_est_refuse() {
    let identite = Identite::generer();
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        &identite,
    )
    .unwrap()
    .fichier;
    for position in [5, fichier.len() / 2, fichier.len() - 70, fichier.len() - 1] {
        let mut altere = fichier.clone();
        altere[position] ^= 0x01;
        assert!(
            PaquetOuvert::ouvrir(&altere, &identite.cles_candidat()).is_err(),
            "octet {position} modifié"
        );
    }
}

#[test]
fn un_paquet_signe_par_un_autre_concepteur_est_refuse_meme_avec_la_bonne_cle_de_distribution() {
    // Un faussaire qui connaîtrait la clé de distribution ne peut pas signer à la place du Concepteur.
    let vrai = Identite::generer();
    let faussaire = Identite::depuis_texte(&{
        let mut texte = Identite::generer().vers_texte().to_string();
        // Même clé de distribution que le vrai Concepteur, autre clé de signature.
        let vrai_texte = vrai.vers_texte();
        let b = |t: &str| {
            base64::Engine::decode(
                &base64::engine::general_purpose::STANDARD,
                t.trim_start_matches("qcm-identite-1:"),
            )
            .unwrap()
        };
        let mut octets = b(&texte);
        octets[32..64].copy_from_slice(&b(&vrai_texte)[32..64]);
        texte = format!(
            "qcm-identite-1:{}",
            base64::Engine::encode(&base64::engine::general_purpose::STANDARD, octets)
        );
        texte
    })
    .unwrap();
    let faux = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        &faussaire,
    )
    .unwrap()
    .fichier;
    assert_eq!(
        PaquetOuvert::ouvrir(&faux, &vrai.cles_candidat()).err(),
        Some(ErreurPaquet::SignatureInvalide)
    );
}

#[test]
fn fichier_quelconque_refuse() {
    let cles = Identite::generer().cles_candidat();
    assert_eq!(
        PaquetOuvert::ouvrir(b"bonjour", &cles).err(),
        Some(ErreurPaquet::PasUnPaquet)
    );
    assert_eq!(
        PaquetOuvert::ouvrir(&[0u8; 200], &cles).err(),
        Some(ErreurPaquet::PasUnPaquet)
    );
}

#[test]
fn tirage_dans_le_paquet() {
    let identite = Identite::generer();
    let fichier = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Entrainement),
        &identite,
    )
    .unwrap()
    .fichier;
    let paquet = PaquetOuvert::ouvrir(&fichier, &identite.cles_candidat()).unwrap();
    let mut rng = StdRng::seed_from_u64(1);
    let critere = CritereSerie {
        domaine_id: 1,
        niveau_min: 1,
        niveau_max: 2,
        nombre: 4,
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
    let identite = Identite::generer();
    assert_eq!(
        exporter(&[], &domaines(), &options(TypePaquet::Examen), &identite).err(),
        Some(ErreurPaquet::Vide)
    );
    let mut qs = questions();
    qs[2].reponses.iter_mut().for_each(|r| r.correcte = false);
    assert!(matches!(
        exporter(&qs, &domaines(), &options(TypePaquet::Examen), &identite),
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
    let identite = Identite::generer();
    let export = exporter(
        &questions(),
        &domaines(),
        &options(TypePaquet::Examen),
        &identite,
    )
    .unwrap();
    let paquet = PaquetOuvert::ouvrir(&export.fichier, &identite.cles_candidat()).unwrap();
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
