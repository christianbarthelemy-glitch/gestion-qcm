use std::collections::HashSet;

use qcm_core::{
    Base, CritereSerie, Erreur, ErreurTirage, ErreurValidation, FiltreQuestions, FormatImage,
    FormatMedia, Image, Media, NouvelExport, Question, Reponse, TypeQuestion,
};
use rand::rngs::StdRng;
use rand::SeedableRng;

const PNG: [u8; 9] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0];
const JPEG: [u8; 4] = [0xFF, 0xD8, 0xFF, 0xE0];

fn image(nom: &str, format: FormatImage) -> Image {
    Image {
        id: None,
        nom: nom.into(),
        format,
        donnees: match format {
            FormatImage::Png => PNG.to_vec(),
            FormatImage::Jpeg => JPEG.to_vec(),
        },
    }
}

fn question_simple(domaine_id: i64, niveau: u32, enonce: &str) -> Question {
    Question::nouvelle(
        domaine_id,
        niveau,
        TypeQuestion::Unique,
        enonce,
        vec![Reponse::texte("Oui", true), Reponse::texte("Non", false)],
    )
}

#[test]
fn cycle_complet_d_une_question_avec_images() {
    let mut base = Base::en_memoire().unwrap();
    let reseaux = base
        .creer_domaine("Réseaux", "Protocoles et ports")
        .unwrap();

    let mut question = Question::nouvelle(
        reseaux.id,
        2,
        TypeQuestion::Multiple,
        "Lesquels fonctionnent au-dessus de TCP ?",
        vec![
            Reponse::texte("HTTP", true),
            Reponse::texte("DNS (requête standard)", false),
            Reponse::texte("SMTP", true),
        ],
    );
    question.explication = Some("HTTP et SMTP utilisent TCP.".into());
    question.images.push(image("schema.png", FormatImage::Png));
    question.reponses[1]
        .images
        .push(image("dns.jpg", FormatImage::Jpeg));

    let id = base.creer_question(&question).unwrap();
    let resume = &base.resumes(&FiltreQuestions::default()).unwrap()[0];
    assert_eq!(
        (resume.id, resume.nb_reponses, resume.nb_images),
        (id, 3, 2)
    );
    assert!(resume.active);
    assert_eq!(
        base.textes_propositions().unwrap()[&id],
        ["HTTP", "DNS (requête standard)", "SMTP"]
    );
    let lue = base.question(id).unwrap();
    assert_eq!(lue.id, Some(id));
    assert_eq!(lue.enonce, question.enonce);
    assert_eq!(lue.explication, question.explication);
    assert_eq!(lue.type_question, TypeQuestion::Multiple);
    assert_eq!(lue.niveau, 2);
    assert_eq!(lue.images.len(), 1);
    assert_eq!(lue.images[0].donnees, PNG);
    let textes: Vec<_> = lue.reponses.iter().map(|r| r.texte.as_str()).collect();
    assert_eq!(textes, ["HTTP", "DNS (requête standard)", "SMTP"]);
    assert_eq!(lue.reponses[1].images[0].format, FormatImage::Jpeg);
    assert_eq!(lue.bonnes_reponses().len(), 2);

    // Modification : une proposition en moins, plus d'images.
    let mut modifiee = lue.clone();
    modifiee.enonce = "Lequel fonctionne au-dessus de TCP ?".into();
    modifiee.type_question = TypeQuestion::Unique;
    modifiee.reponses = vec![Reponse::texte("HTTP", true), Reponse::texte("DNS", false)];
    modifiee.images.clear();
    base.modifier_question(&modifiee).unwrap();
    let relue = base.question(id).unwrap();
    assert_eq!(relue.enonce, "Lequel fonctionne au-dessus de TCP ?");
    assert_eq!(relue.reponses.len(), 2);
    assert!(relue.images.is_empty());

    let resumes = base.resumes(&FiltreQuestions::default()).unwrap();
    assert_eq!(resumes.len(), 1);
    assert_eq!((resumes[0].nb_reponses, resumes[0].nb_images), (2, 0));

    base.supprimer_question(id).unwrap();
    assert!(matches!(
        base.question(id),
        Err(Erreur::Introuvable {
            objet: "question",
            ..
        })
    ));
}

#[test]
fn une_question_invalide_n_est_pas_enregistree() {
    let mut base = Base::en_memoire().unwrap();
    let d = base.creer_domaine("Sécurité", "").unwrap();
    let mut q = question_simple(d.id, 1, "Q");
    q.reponses[1].correcte = true; // deux bonnes réponses pour une question « unique »
    assert!(matches!(
        base.creer_question(&q),
        Err(Erreur::Validation(_))
    ));
    assert!(base
        .questions(&FiltreQuestions::default())
        .unwrap()
        .is_empty());
}

#[test]
fn une_question_doit_appartenir_a_un_domaine_existant() {
    let mut base = Base::en_memoire().unwrap();
    assert!(matches!(
        base.creer_question(&question_simple(42, 1, "Q")),
        Err(Erreur::Introuvable {
            objet: "domaine",
            id: 42
        })
    ));
}

#[test]
fn domaines_uniques_et_suppression_protegee() {
    let mut base = Base::en_memoire().unwrap();
    let d = base.creer_domaine("Réseaux", "").unwrap();
    assert!(matches!(
        base.creer_domaine("réseaux", ""),
        Err(Erreur::DomaineExiste(_))
    ));
    assert!(matches!(
        base.creer_domaine("  ", ""),
        Err(Erreur::NomDomaineVide)
    ));

    let q = base.creer_question(&question_simple(d.id, 1, "Q")).unwrap();
    assert!(matches!(
        base.supprimer_domaine(d.id),
        Err(Erreur::DomaineNonVide { questions: 1 })
    ));
    base.supprimer_question(q).unwrap();
    base.supprimer_domaine(d.id).unwrap();
    assert!(base.domaines().unwrap().is_empty());
}

#[test]
fn renommer_un_domaine() {
    let base = Base::en_memoire().unwrap();
    let mut d = base.creer_domaine("Reseau", "").unwrap();
    base.creer_domaine("Sécurité", "").unwrap();
    d.nom = "Réseaux".into();
    base.modifier_domaine(&d).unwrap();
    assert_eq!(base.domaine(d.id).unwrap().nom, "Réseaux");
    d.nom = "Sécurité".into();
    assert!(matches!(
        base.modifier_domaine(&d),
        Err(Erreur::DomaineExiste(_))
    ));
}

/// Base avec 2 domaines : Réseaux a 4 questions par niveau de 1 à 4, Sécurité en a 3 au niveau 1.
fn base_de_test() -> (Base, i64, i64) {
    let mut base = Base::en_memoire().unwrap();
    let reseaux = base.creer_domaine("Réseaux", "").unwrap().id;
    let securite = base.creer_domaine("Sécurité", "").unwrap().id;
    for niveau in 1..=4 {
        for n in 0..4 {
            base.creer_question(&question_simple(reseaux, niveau, &format!("R{niveau}-{n}")))
                .unwrap();
        }
    }
    for n in 0..3 {
        base.creer_question(&question_simple(securite, 1, &format!("S{n}")))
            .unwrap();
    }
    (base, reseaux, securite)
}

#[test]
fn serie_par_domaine_et_tranche_de_niveaux_sans_doublon() {
    let (base, reseaux, _) = base_de_test();
    let critere = CritereSerie {
        domaine_id: reseaux,
        niveau_min: 1,
        niveau_max: 3,
        nombre: 10,
        type_question: None,
    };
    assert_eq!(base.compter_disponibles(reseaux, 1, 3, None).unwrap(), 12);

    let mut rng = StdRng::seed_from_u64(7);
    for _ in 0..30 {
        let serie = base.tirer_serie(&critere, &mut rng).unwrap();
        assert_eq!(serie.len(), 10);
        let ids: HashSet<_> = serie.iter().map(|q| q.id.unwrap()).collect();
        assert_eq!(ids.len(), 10, "aucune question en double");
        assert!(serie
            .iter()
            .all(|q| q.domaine_id == reseaux && (1..=3).contains(&q.niveau)));
    }
}

#[test]
fn serie_plafonnee_au_nombre_disponible() {
    let (base, reseaux, securite) = base_de_test();
    let mut rng = StdRng::seed_from_u64(8);
    let critere = CritereSerie {
        domaine_id: securite,
        niveau_min: 1,
        niveau_max: 3,
        nombre: 4,
        type_question: None,
    };
    assert!(matches!(
        base.tirer_serie(&critere, &mut rng),
        Err(Erreur::Tirage(ErreurTirage::PasAssezDeQuestions {
            demandees: 4,
            disponibles: 3
        }))
    ));
    // Exactement le nombre disponible : toutes les questions sortent.
    let tout = base
        .tirer_serie(
            &CritereSerie {
                nombre: 3,
                ..critere
            },
            &mut rng,
        )
        .unwrap();
    assert_eq!(tout.len(), 3);
    assert_eq!(base.compter_disponibles(reseaux, 4, 4, None).unwrap(), 4);
}

#[test]
fn les_questions_desactivees_ne_sont_pas_tirees() {
    let (base, _, securite) = base_de_test();
    let ids = base
        .ids_questions(&FiltreQuestions {
            domaine_id: Some(securite),
            ..Default::default()
        })
        .unwrap();
    base.definir_active(ids[0], false).unwrap();
    assert_eq!(base.compter_disponibles(securite, 1, 1, None).unwrap(), 2);

    let mut rng = StdRng::seed_from_u64(9);
    for _ in 0..20 {
        let serie = base
            .tirer_serie(
                &CritereSerie {
                    domaine_id: securite,
                    niveau_min: 1,
                    niveau_max: 1,
                    nombre: 2,
                    type_question: None,
                },
                &mut rng,
            )
            .unwrap();
        assert!(serie.iter().all(|q| q.id != Some(ids[0])));
    }
    // Elle reste visible dans le Concepteur.
    assert_eq!(
        base.questions(&FiltreQuestions {
            domaine_id: Some(securite),
            ..Default::default()
        })
        .unwrap()
        .len(),
        3
    );
}

#[test]
fn bilan_par_domaine_et_niveau() {
    let (base, _, _) = base_de_test();
    let bilan = base.bilan().unwrap();
    assert_eq!(bilan.len(), 5);
    assert_eq!(bilan[0].domaine, "Réseaux");
    assert_eq!((bilan[0].niveau, bilan[0].nombre), (1, 4));
    assert_eq!(bilan[4].domaine, "Sécurité");
    assert_eq!((bilan[4].niveau, bilan[4].nombre), (1, 3));
}

#[test]
fn parametres() {
    let base = Base::en_memoire().unwrap();
    assert_eq!(base.parametre("organisme").unwrap(), None);
    base.definir_parametre("organisme", "Centre A").unwrap();
    base.definir_parametre("organisme", "Centre B").unwrap();
    assert_eq!(
        base.parametre("organisme").unwrap().as_deref(),
        Some("Centre B")
    );
}

#[test]
fn la_base_persiste_dans_un_fichier() {
    let dossier = std::env::temp_dir().join(format!("qcm-test-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    let chemin = dossier.join("banque.db");
    let _ = std::fs::remove_file(&chemin);

    let id = {
        let mut base = Base::ouvrir(&chemin).unwrap();
        let d = base.creer_domaine("Réseaux", "").unwrap();
        base.creer_question(&question_simple(d.id, 1, "Persistante"))
            .unwrap()
    };
    let base = Base::ouvrir(&chemin).unwrap();
    assert_eq!(base.question(id).unwrap().enonce, "Persistante");
    drop(base);
    std::fs::remove_dir_all(&dossier).unwrap();
}

#[test]
fn historique_des_exports() {
    let base = Base::en_memoire().unwrap();
    assert_eq!(base.prochaine_version().unwrap(), 1);
    assert!(base.exports().unwrap().is_empty());
    let maintenant = base.horodatage().unwrap();
    assert_eq!(maintenant.len(), 16, "{maintenant}");
    let export = |version, type_paquet, id_paquet| NouvelExport {
        version,
        type_paquet,
        cree_le: &maintenant,
        nb_questions: 12,
        empreinte: "aa",
        id_paquet,
        corrige: b"corrige",
    };
    base.enregistrer_export(&export(1, "entrainement", "p1"))
        .unwrap();
    base.enregistrer_export(&export(2, "examen", "p2")).unwrap();
    assert_eq!(base.prochaine_version().unwrap(), 3);
    let exports = base.exports().unwrap();
    assert_eq!(exports.len(), 2);
    assert_eq!(exports[0].version, 2);
    assert_eq!(exports[0].type_paquet, "examen");
    assert_eq!(exports[1].nb_questions, 12);
    assert_eq!(
        base.corrige_export("p2").unwrap().as_deref(),
        Some(&b"corrige"[..])
    );
    assert_eq!(base.corrige_export("inconnu").unwrap(), None);
    assert!(base.enregistrer_export(&export(3, "autre", "p3")).is_err());
    assert!(
        base.enregistrer_export(&export(3, "examen", "p2")).is_err(),
        "identifiant unique"
    );
}

#[test]
fn une_base_en_version_1_est_mise_a_jour() {
    let dossier = std::env::temp_dir().join(format!("qcm-migration-{}", std::process::id()));
    std::fs::create_dir_all(&dossier).unwrap();
    let chemin = dossier.join("v1.db");
    let _ = std::fs::remove_file(&chemin);
    {
        let conn = rusqlite::Connection::open(&chemin).unwrap();
        conn.execute_batch(
            "CREATE TABLE export (id INTEGER PRIMARY KEY, version INTEGER NOT NULL,
               type_paquet TEXT NOT NULL, cree_le TEXT NOT NULL, nb_questions INTEGER NOT NULL,
               empreinte TEXT NOT NULL);
             INSERT INTO export (version, type_paquet, cree_le, nb_questions, empreinte)
               VALUES (1, 'entrainement', '2026-12-22 08:00', 5, 'aa');
             PRAGMA user_version = 1;",
        )
        .unwrap();
    }
    let base = Base::ouvrir(&chemin).unwrap();
    assert_eq!(
        base.exports().unwrap().len(),
        1,
        "l'historique est conservé"
    );
    assert_eq!(base.prochaine_version().unwrap(), 2);
    drop(base);
    std::fs::remove_dir_all(dossier).unwrap();
}

#[test]
fn serie_d_un_seul_type_de_questions() {
    let (mut base, _, securite) = base_de_test();
    for n in 0..2 {
        base.creer_question(&Question::nouvelle(
            securite,
            1,
            TypeQuestion::Multiple,
            format!("M{n}"),
            vec![
                Reponse::texte("a", true),
                Reponse::texte("b", true),
                Reponse::texte("c", false),
            ],
        ))
        .unwrap();
    }
    assert_eq!(base.compter_disponibles(securite, 1, 1, None).unwrap(), 5);
    assert_eq!(
        base.compter_disponibles(securite, 1, 1, Some(TypeQuestion::Unique))
            .unwrap(),
        3
    );
    assert_eq!(
        base.compter_disponibles(securite, 1, 1, Some(TypeQuestion::Multiple))
            .unwrap(),
        2
    );
    let critere = CritereSerie {
        domaine_id: securite,
        niveau_min: 1,
        niveau_max: 1,
        nombre: 2,
        type_question: Some(TypeQuestion::Multiple),
    };
    let mut rng = StdRng::seed_from_u64(10);
    for _ in 0..10 {
        let serie = base.tirer_serie(&critere, &mut rng).unwrap();
        assert!(serie
            .iter()
            .all(|q| q.type_question == TypeQuestion::Multiple));
    }
    // Pas assez de questions de ce type : refusé, jamais complété par l'autre type.
    assert!(matches!(
        base.tirer_serie(
            &CritereSerie {
                nombre: 3,
                ..critere
            },
            &mut rng
        ),
        Err(Erreur::Tirage(ErreurTirage::PasAssezDeQuestions {
            demandees: 3,
            disponibles: 2
        }))
    ));
}

/// (numéro, énoncé) de chaque question de la liste.
fn numeros(base: &Base, filtre: &FiltreQuestions) -> Vec<(usize, String)> {
    base.resumes(filtre)
        .unwrap()
        .into_iter()
        .map(|r| (r.numero, r.enonce))
        .collect()
}

#[test]
fn numeros_d_ordre_renumerotes_apres_une_suppression() {
    let mut base = Base::en_memoire().unwrap();
    let d = base.creer_domaine("D", "").unwrap().id;
    let ids: Vec<i64> = [("A", 2), ("B", 1), ("C", 2), ("D", 1)]
        .iter()
        .map(|(e, n)| base.creer_question(&question_simple(d, *n, e)).unwrap())
        .collect();
    let toutes = FiltreQuestions::default();
    let attendu = |l: &[(usize, &str)]| -> Vec<(usize, String)> {
        l.iter().map(|(n, e)| (*n, e.to_string())).collect()
    };
    assert_eq!(
        numeros(&base, &toutes),
        attendu(&[(1, "A"), (2, "B"), (3, "C"), (4, "D")])
    );
    // Un filtre ne change pas les numéros.
    let niveau_1 = FiltreQuestions {
        niveau_max: Some(1),
        ..FiltreQuestions::default()
    };
    assert_eq!(numeros(&base, &niveau_1), attendu(&[(2, "B"), (4, "D")]));

    base.supprimer_question(ids[1]).unwrap();
    assert_eq!(
        numeros(&base, &toutes),
        attendu(&[(1, "A"), (2, "C"), (3, "D")])
    );
    // Les identifiants, eux, ne bougent pas : les PDF déjà produits s'y rattachent.
    assert_eq!(base.question(ids[2]).unwrap().enonce, "C");
}

#[test]
fn l_identifiant_d_une_question_supprimee_ne_ressert_pas() {
    let mut base = Base::en_memoire().unwrap();
    let d = base.creer_domaine("D", "").unwrap().id;
    base.creer_question(&question_simple(d, 1, "A")).unwrap();
    let derniere = base.creer_question(&question_simple(d, 1, "B")).unwrap();
    base.supprimer_question(derniere).unwrap();
    let nouvelle = base.creer_question(&question_simple(d, 1, "C")).unwrap();
    assert!(nouvelle > derniere);
    assert!(base.question(derniere).is_err());
    assert_eq!(numeros(&base, &FiltreQuestions::default())[1].0, 2);
}

#[test]
fn classer_plusieurs_questions_a_la_fois() {
    let mut base = Base::en_memoire().unwrap();
    let a = base.creer_domaine("A", "").unwrap().id;
    let b = base.creer_domaine("B", "").unwrap().id;
    let ids: Vec<i64> = ["Q1", "Q2", "Q3"]
        .iter()
        .map(|e| base.creer_question(&question_simple(a, 1, e)).unwrap())
        .collect();
    let classement = |base: &Base| -> Vec<(i64, u32)> {
        ids.iter()
            .map(|id| base.question(*id).unwrap())
            .map(|q| (q.domaine_id, q.niveau))
            .collect()
    };

    base.classer_questions(&ids[..2], Some(b), None).unwrap();
    assert_eq!(classement(&base), [(b, 1), (b, 1), (a, 1)]);
    base.classer_questions(&ids[1..], None, Some(3)).unwrap();
    assert_eq!(classement(&base), [(b, 1), (b, 3), (a, 3)]);
    // L'énoncé et les propositions ne changent pas.
    let q = base.question(ids[1]).unwrap();
    assert_eq!((q.enonce.as_str(), q.reponses.len()), ("Q2", 2));

    // Une seule erreur, et rien n'est modifié.
    assert!(base
        .classer_questions(&[ids[0], 999], Some(a), Some(2))
        .is_err());
    assert!(base.classer_questions(&ids, None, Some(0)).is_err());
    assert!(base.classer_questions(&ids, Some(999), None).is_err());
    assert_eq!(classement(&base), [(b, 1), (b, 3), (a, 3)]);
}

fn son(nom: &str, contenu: &[u8]) -> Media {
    Media::nouveau(nom, FormatMedia::Mp3, [b"ID3", contenu].concat())
}

#[test]
fn medias_gardes_deplaces_et_retires() {
    let mut base = Base::en_memoire().unwrap();
    let d = base.creer_domaine("Langues", "").unwrap().id;
    let mut q = question_simple(d, 1, "Que dit cette personne ?");
    q.medias.push(son("enonce.mp3", b"bonjour"));
    q.reponses[0].medias.push(son("a.mp3", b"hello"));
    q.reponses[1].texte.clear();
    q.reponses[1].medias.push(son("b.mp3", b"goodbye"));
    let id = base.creer_question(&q).unwrap();

    let mut lue = base.question(id).unwrap();
    assert_eq!(lue.medias[0].donnees, None, "le contenu se lit à part");
    assert_eq!(lue.medias[0].taille, 10);
    let contenu = |base: &Base, m: &Media| base.contenu_media(m.id.unwrap()).unwrap();
    assert_eq!(contenu(&base, &lue.medias[0]), b"ID3bonjour");
    assert_eq!(
        base.resumes(&FiltreQuestions::default()).unwrap()[0].nb_medias,
        3
    );
    assert_eq!(
        base.signatures_fichiers().unwrap()[&id],
        lue.signature_fichiers()
    );

    // Propositions échangées, un son retiré, un autre ajouté : les autres suivent.
    let (enonce, a) = (lue.medias[0].id, lue.reponses[0].medias[0].id);
    lue.reponses.swap(0, 1);
    lue.reponses[0].medias = vec![son("c.mp3", b"thanks")];
    base.modifier_question(&lue).unwrap();
    let relue = base.question(id).unwrap();
    assert_eq!(relue.medias[0].id, enonce);
    assert_eq!(relue.reponses[1].medias[0].id, a);
    assert_eq!(contenu(&base, &relue.reponses[1].medias[0]), b"ID3hello");
    assert_eq!(contenu(&base, &relue.reponses[0].medias[0]), b"ID3thanks");
    assert_eq!(
        base.resumes(&FiltreQuestions::default()).unwrap()[0].nb_medias,
        3
    );

    // Le média d'une autre question est refusé, et rien ne change.
    let mut autre = question_simple(d, 1, "Autre");
    autre.id = Some(base.creer_question(&autre).unwrap());
    autre.medias = relue.medias.clone();
    assert!(base.modifier_question(&autre).is_err());
    assert_eq!(contenu(&base, &relue.medias[0]), b"ID3bonjour");

    base.supprimer_question(id).unwrap();
    assert!(base.contenu_media(enonce.unwrap()).is_err());
}

#[test]
fn media_illisible_refuse() {
    let mut base = Base::en_memoire().unwrap();
    let d = base.creer_domaine("Langues", "").unwrap().id;
    let mut q = question_simple(d, 1, "Q");
    q.medias.push(Media::nouveau(
        "faux.mp3",
        FormatMedia::Mp3,
        b"bonjour".to_vec(),
    ));
    assert!(matches!(
        base.creer_question(&q),
        Err(Erreur::Validation(e)) if e == [ErreurValidation::MediaFormatInconnu { nom: "faux.mp3".into() }]
    ));
}
