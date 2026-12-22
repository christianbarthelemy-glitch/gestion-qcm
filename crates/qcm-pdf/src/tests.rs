use std::io::Cursor;

use lopdf::Object;
use qcm_core::{FormatImage, Image, Question, Reponse, TypeQuestion};

use super::*;

fn image(format: FormatImage, alpha: bool) -> Image {
    let mut octets = Vec::new();
    let (f, img) = match format {
        FormatImage::Png if alpha => (
            ImageFormat::Png,
            image::DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(
                40,
                20,
                image::Rgba([30, 90, 200, 128]),
            )),
        ),
        FormatImage::Png => (
            ImageFormat::Png,
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                40,
                20,
                image::Rgb([30, 90, 200]),
            )),
        ),
        FormatImage::Jpeg => (
            ImageFormat::Jpeg,
            image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
                40,
                20,
                image::Rgb([200, 90, 30]),
            )),
        ),
    };
    img.write_to(&mut Cursor::new(&mut octets), f).unwrap();
    Image {
        id: None,
        nom: "schéma".into(),
        format,
        donnees: octets,
    }
}

fn question(id: i64, type_question: TypeQuestion, enonce: &str, bonnes: &[usize]) -> Question {
    let mut q = Question::nouvelle(
        1,
        1,
        type_question,
        enonce,
        (0..3)
            .map(|i| {
                let mut r = Reponse::texte(format!("Proposition {i} – « é »"), bonnes.contains(&i));
                r.id = Some(id * 10 + i as i64);
                r
            })
            .collect(),
    );
    q.id = Some(id);
    q.explication = Some("Parce que.".into());
    q
}

fn serie() -> Vec<Question> {
    let mut qs = vec![
        question(
            1,
            TypeQuestion::Unique,
            "Quel protocole chiffre le trafic web ?",
            &[1],
        ),
        question(
            2,
            TypeQuestion::Multiple,
            "Lesquels sont des algorithmes symétriques ?",
            &[0, 2],
        ),
    ];
    qs[0].images.push(image(FormatImage::Png, true));
    qs[1].reponses[0]
        .images
        .push(image(FormatImage::Jpeg, false));
    qs[1].reponses[1]
        .images
        .push(image(FormatImage::Png, false));
    let mut code = question(
        3,
        TypeQuestion::Unique,
        "Qu'affiche ce programme ?\n\nfor i in range(3):\n    if i % 2 == 0:\n        print(i, \"≤ 2\")",
        &[0],
    );
    code.reponses[0].texte = "0 ≤ 2\n2 ≤ 2".into();
    code.explication = Some("Seuls les nombres pairs :\n\n    0 et 2".into());
    qs.push(code);
    // De quoi remplir plusieurs pages.
    for i in 4..=30 {
        qs.push(question(
            i,
            TypeQuestion::Unique,
            &"Une question assez longue pour tenir sur plusieurs lignes. ".repeat(3),
            &[0],
        ));
    }
    qs
}

fn en_tete() -> EnTete {
    EnTete {
        organisme: "Centre de formation".into(),
        titre: "Sécurité – niveau 1".into(),
        logo: Some(image(FormatImage::Png, false)),
        consignes: "Durée : 20 minutes.".into(),
    }
}

/// Remplit le formulaire comme le ferait un lecteur PDF.
fn remplir(pdf: &[u8], valeurs: &[(&str, Object)]) -> Vec<u8> {
    let mut doc = lopdf::Document::load_mem(pdf).unwrap();
    let ids: Vec<_> = doc.objects.keys().copied().collect();
    for id in ids {
        let Ok(dict) = doc.get_object_mut(id).and_then(Object::as_dict_mut) else {
            continue;
        };
        let Some(nom) = dict
            .get(b"T")
            .ok()
            .and_then(|t| lopdf::decode_text_string(t).ok())
        else {
            continue;
        };
        if let Some((_, v)) = valeurs.iter().find(|(n, _)| *n == nom) {
            dict.set("V", v.clone());
        }
    }
    let mut sortie = Vec::new();
    doc.save_to(&mut sortie).unwrap();
    sortie
}

#[test]
fn sujet_remplissable_et_relu() {
    let pdf = sujet(&en_tete(), &serie()).unwrap();
    assert!(pdf.starts_with(b"%PDF"));
    let doc = lopdf::Document::load_mem(&pdf).unwrap();
    assert!(
        doc.get_pages().len() >= 3,
        "{} pages",
        doc.get_pages().len()
    );

    // Sujet vierge : aucune réponse.
    let vierge = lire_copie(&pdf).unwrap();
    assert_eq!(vierge.reponses.len(), 30);
    assert!(vierge.reponses.iter().all(|r| r.choix.is_empty()));
    assert_eq!(vierge.reponses[1].question_id, 2);

    let rempli = remplir(
        &pdf,
        &[
            ("nom", lopdf::text_string("Dupont")),
            ("prenom", lopdf::text_string("Léa")),
            ("date", lopdf::text_string("22/12/2026")),
            ("q1_1", Object::Name(b"r11".to_vec())),
            ("q2_2_r20", Object::Name(b"Oui".to_vec())),
            ("q2_2_r22", Object::Name(b"Oui".to_vec())),
            ("q3_3", Object::Name(b"Off".to_vec())),
        ],
    );
    let copie = lire_copie(&rempli).unwrap();
    assert_eq!(copie.nom, "Dupont");
    assert_eq!(copie.prenom, "Léa");
    assert_eq!(copie.date, "22/12/2026");
    assert_eq!(
        copie.reponses[0],
        ReponsePdf {
            numero: 1,
            question_id: 1,
            choix: vec![11]
        }
    );
    assert_eq!(copie.reponses[1].choix, [20, 22]);
    assert!(copie.reponses[2].choix.is_empty());
}

#[test]
fn corrige_sans_formulaire() {
    let pdf = corrige(&en_tete(), &serie()).unwrap();
    let doc = lopdf::Document::load_mem(&pdf).unwrap();
    assert!(doc.catalog().unwrap().get(b"AcroForm").is_err());
    assert!(matches!(lire_copie(&pdf), Err(ErreurPdf::PasUnSujet)));
}

#[test]
fn question_non_enregistree_refusee() {
    let mut qs = serie();
    qs[0].id = None;
    assert!(matches!(
        sujet(&en_tete(), &qs),
        Err(ErreurPdf::QuestionSansIdentifiant(1))
    ));
}

#[test]
fn image_illisible_refusee() {
    let mut qs = serie();
    qs[0].images[0].donnees = b"pas une image".to_vec();
    assert!(matches!(sujet(&en_tete(), &qs), Err(ErreurPdf::Image(_))));
}

#[test]
fn fichier_quelconque() {
    assert!(matches!(lire_copie(b"bonjour"), Err(ErreurPdf::Illisible)));
}

#[test]
fn code_en_chasse_fixe_avec_indentation() {
    let pdf = corrige(&en_tete(), &serie()).unwrap();
    let texte = String::from_utf8_lossy(&pdf);
    assert!(texte.contains("/LiberationMono"));
    assert!(texte.contains("/F3"));
    // Les lignes de code sont écrites telles quelles, indentation comprise.
    assert!(texte.contains("(        print(i, \"<= 2\")) Tj"));
    assert!(texte.contains("(    0 et 2) Tj"));
}

#[test]
fn noms_de_champs() {
    assert_eq!(decoder_nom("q3_42"), Some((3, 42, None)));
    assert_eq!(decoder_nom("q3_42_r57"), Some((3, 42, Some(57))));
    assert_eq!(decoder_nom("nom"), None);
    assert_eq!(decoder_nom("q3_x"), None);
}

/// Écrit des exemples dans target/ pour les regarder : `cargo test -p qcm-pdf -- --ignored`.
#[test]
#[ignore]
fn exemples() {
    let dossier = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target");
    std::fs::write(
        dossier.join("exemple-sujet.pdf"),
        sujet(&en_tete(), &serie()).unwrap(),
    )
    .unwrap();
    std::fs::write(
        dossier.join("exemple-corrige.pdf"),
        corrige(&en_tete(), &serie()).unwrap(),
    )
    .unwrap();
}
