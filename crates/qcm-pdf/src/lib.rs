//! PDF des séries de QCM : sujet à remplir (champs Nom, Prénom, Date, cases à cocher),
//! corrigé, et lecture d'un sujet rempli pour le corriger.
//!
//! Les champs du formulaire portent dans leur nom l'identifiant de la question et des
//! propositions : `q3_42` est la question n° 3 (identifiant 42 dans la base) ; une
//! proposition est `r57`. La lecture n'a donc besoin d'aucune autre information.

mod polices;
mod texte;

use std::collections::BTreeMap;

use image::{GenericImageView, ImageFormat};
use miniz_oxide::deflate::{compress_to_vec_zlib, CompressionLevel};
use pdf_writer::types::{AnnotationFlags, FieldFlags, FieldType, FontFlags};
use pdf_writer::{Content, Filter, Finish, Name, Pdf, Rect, Ref, Str, TextStr};
use qcm_core::{FormatImage, Image, Question, TypeQuestion};

use polices::police;
use polices::Style;
use texte::{blocs, couper, largeur, winansi};

#[derive(Debug, thiserror::Error)]
pub enum ErreurPdf {
    #[error("l'image « {0} » est illisible")]
    Image(String),
    #[error("la question n° {0} n'a pas été enregistrée")]
    QuestionSansIdentifiant(usize),
    #[error("ce fichier n'est pas un PDF lisible")]
    Illisible,
    #[error("ce PDF n'est pas un sujet de QCM produit par le Concepteur")]
    PasUnSujet,
}

/// En-tête de chaque sujet.
#[derive(Debug, Clone, Default)]
pub struct EnTete {
    /// Nom de l'organisme (école, entreprise…).
    pub organisme: String,
    pub titre: String,
    pub logo: Option<Image>,
    /// Texte libre sous l'en-tête, par exemple la durée ou les consignes.
    pub consignes: String,
}

// ------------------------------------------------------------------ mise en page

const LARGEUR_PAGE: f32 = 595.0;
const HAUTEUR_PAGE: f32 = 842.0;
const MARGE: f32 = 50.0;
const BAS: f32 = 60.0;
const TAILLE: f32 = 11.0;
const INTERLIGNE: f32 = 14.0;
const X_ENONCE: f32 = MARGE + 22.0;
const X_CASE: f32 = X_ENONCE + 2.0;
const X_LETTRE: f32 = X_ENONCE + 20.0;
const X_PROPOSITION: f32 = X_ENONCE + 36.0;
const COTE_CASE: f32 = 11.0;

const POLICE: Name = Name(b"F1");
const POLICE_GRAS: Name = Name(b"F2");
const POLICE_CODE: Name = Name(b"F3");
/// Taille du code par rapport au texte qui l'entoure.
const ECHELLE_CODE: f32 = 0.88;

const VERT: (f32, f32, f32) = (0.12, 0.48, 0.27);

struct Page {
    contenu: Content,
    annotations: Vec<Ref>,
    images: Vec<(String, Ref)>,
}

impl Page {
    fn nouvelle() -> Self {
        Page {
            contenu: Content::new(),
            annotations: Vec::new(),
            images: Vec::new(),
        }
    }
}

/// Image déjà intégrée au PDF.
#[derive(Clone, Copy)]
struct ImagePdf {
    id: Ref,
    largeur: f32,
    hauteur: f32,
}

struct Document {
    pdf: Pdf,
    suivant: i32,
    pages: Vec<Page>,
    y: f32,
    champs: Vec<Ref>,
    images: BTreeMap<usize, ImagePdf>,
    /// Apparences des cases : rond coché, case cochée, vide.
    apparence_rond: Ref,
    apparence_croix: Ref,
    apparence_vide: Ref,
}

impl Document {
    fn new() -> Self {
        let mut d = Document {
            pdf: Pdf::new(),
            suivant: 10,
            pages: vec![Page::nouvelle()],
            y: HAUTEUR_PAGE - MARGE,
            champs: Vec::new(),
            images: BTreeMap::new(),
            apparence_rond: Ref::new(3),
            apparence_croix: Ref::new(4),
            apparence_vide: Ref::new(5),
        };
        d.ecrire_apparences();
        d
    }

    fn reference(&mut self) -> Ref {
        self.suivant += 1;
        Ref::new(self.suivant)
    }

    fn page(&mut self) -> &mut Page {
        self.pages.last_mut().expect("au moins une page")
    }

    fn contenu(&mut self) -> &mut Content {
        &mut self.page().contenu
    }

    fn nouvelle_page(&mut self) {
        self.pages.push(Page::nouvelle());
        self.y = HAUTEUR_PAGE - MARGE;
    }

    /// Passe à la page suivante s'il reste moins de `hauteur` points.
    fn place(&mut self, hauteur: f32) {
        if self.y - hauteur < BAS && self.y < HAUTEUR_PAGE - MARGE - 1.0 {
            self.nouvelle_page();
        }
    }

    fn ecrire_ligne(&mut self, x: f32, y: f32, octets: &[u8], taille: f32, style: Style) {
        let c = self.contenu();
        c.begin_text();
        let nom = match style {
            Style::Normal => POLICE,
            Style::Gras => POLICE_GRAS,
            Style::Code => POLICE_CODE,
        };
        c.set_font(nom, taille);
        c.next_line(x, y);
        c.show(Str(octets));
        c.end_text();
    }

    /// Écrit un paragraphe à partir de `self.y` et descend d'autant.
    fn paragraphe(&mut self, x: f32, largeur_max: f32, texte: &str, taille: f32, style: Style) {
        for ligne in couper(texte, largeur_max, taille, style) {
            self.place(INTERLIGNE);
            let y = self.y - taille;
            self.ecrire_ligne(x, y, &ligne, taille, style);
            self.y -= taille * 1.3;
        }
    }

    /// Écrit un texte saisi dans le Concepteur : ses paragraphes, le code en chasse fixe.
    fn texte(&mut self, x: f32, largeur_max: f32, texte: &str, taille: f32, gras: bool) {
        for (i, bloc) in blocs(texte).iter().enumerate() {
            if i > 0 {
                self.y -= taille * 0.5;
            }
            if bloc.code {
                self.paragraphe(
                    x,
                    largeur_max,
                    &bloc.texte,
                    taille * ECHELLE_CODE,
                    Style::Code,
                );
                self.y -= 2.0;
            } else {
                let style = if gras { Style::Gras } else { Style::Normal };
                self.paragraphe(x, largeur_max, &bloc.texte, taille, style);
            }
        }
    }

    /// Nombre de lignes qu'occupera un texte écrit par [`Document::texte`].
    fn nombre_lignes(texte: &str, largeur_max: f32, taille: f32, gras: bool) -> usize {
        blocs(texte)
            .iter()
            .map(|b| {
                let (t, style) = if b.code {
                    (taille * ECHELLE_CODE, Style::Code)
                } else if gras {
                    (taille, Style::Gras)
                } else {
                    (taille, Style::Normal)
                };
                couper(&b.texte, largeur_max, t, style).len()
            })
            .sum()
    }

    fn gris(&mut self, g: f32) {
        self.contenu().set_fill_gray(g);
    }

    fn couleur(&mut self, (r, v, b): (f32, f32, f32)) {
        self.contenu().set_fill_rgb(r, v, b);
    }

    // ----------------------------------------------------------------- images

    fn integrer_image(&mut self, image: &Image) -> Result<ImagePdf, ErreurPdf> {
        let cle = image as *const Image as usize;
        if let Some(i) = self.images.get(&cle) {
            return Ok(*i);
        }
        let erreur = || ErreurPdf::Image(image.nom.clone());
        let lue = image::load_from_memory_with_format(
            &image.donnees,
            match image.format {
                FormatImage::Png => ImageFormat::Png,
                FormatImage::Jpeg => ImageFormat::Jpeg,
            },
        )
        .map_err(|_| erreur())?;
        let (l, h) = lue.dimensions();
        let id = self.reference();
        let niveau = CompressionLevel::DefaultLevel as u8;
        // Un JPEG en couleurs s'intègre tel quel ; le reste est réencodé.
        let jpeg_direct =
            image.format == FormatImage::Jpeg && lue.color() == image::ColorType::Rgb8;
        let masque = (!jpeg_direct && lue.color().has_alpha()).then(|| {
            let alpha: Vec<u8> = lue.to_rgba8().pixels().map(|p| p.0[3]).collect();
            compress_to_vec_zlib(&alpha, niveau)
        });
        let id_masque = masque.as_ref().map(|_| self.reference());
        let (donnees, filtre) = if jpeg_direct {
            (image.donnees.clone(), Filter::DctDecode)
        } else {
            (
                compress_to_vec_zlib(lue.to_rgb8().as_raw(), niveau),
                Filter::FlateDecode,
            )
        };
        let mut xobjet = self.pdf.image_xobject(id, &donnees);
        xobjet.filter(filtre);
        xobjet.width(l as i32);
        xobjet.height(h as i32);
        xobjet.color_space().device_rgb();
        xobjet.bits_per_component(8);
        if let Some(m) = id_masque {
            xobjet.s_mask(m);
        }
        xobjet.finish();
        if let (Some(m), Some(donnees)) = (id_masque, masque) {
            let mut x = self.pdf.image_xobject(m, &donnees);
            x.filter(Filter::FlateDecode);
            x.width(l as i32);
            x.height(h as i32);
            x.color_space().device_gray();
            x.bits_per_component(8);
        }
        let resultat = ImagePdf {
            id,
            largeur: l as f32,
            hauteur: h as f32,
        };
        self.images.insert(cle, resultat);
        Ok(resultat)
    }

    /// Dessine une image à `x`, sous `self.y`, réduite pour tenir dans `max_l` × `max_h`.
    fn image(&mut self, image: &Image, x: f32, max_l: f32, max_h: f32) -> Result<(), ErreurPdf> {
        let i = self.integrer_image(image)?;
        // 1 pixel = 0,75 point (96 ppp), sans agrandir.
        let echelle = (0.75f32).min(max_l / i.largeur).min(max_h / i.hauteur);
        let (l, h) = (i.largeur * echelle, i.hauteur * echelle);
        self.place(h + 6.0);
        let nom = format!("Im{}", i.id.get());
        let page = self.page();
        if !page.images.iter().any(|(n, _)| *n == nom) {
            page.images.push((nom.clone(), i.id));
        }
        let y = self.y - h - 3.0;
        let c = self.contenu();
        c.save_state();
        c.transform([l, 0.0, 0.0, h, x, y]);
        c.x_object(Name(nom.as_bytes()));
        c.restore_state();
        self.y -= h + 6.0;
        Ok(())
    }

    // ------------------------------------------------------------------ cases

    fn ecrire_apparences(&mut self) {
        let boite = Rect::new(0.0, 0.0, COTE_CASE, COTE_CASE);
        let mut rond = Content::new();
        rond.set_fill_gray(0.0);
        cercle(&mut rond, COTE_CASE / 2.0, COTE_CASE / 2.0, 2.8);
        rond.fill_nonzero();
        let rond = rond.finish();
        self.pdf
            .form_xobject(self.apparence_rond, &rond)
            .bbox(boite);
        let mut croix = Content::new();
        croix.set_line_width(1.4);
        croix.set_stroke_gray(0.0);
        croix.move_to(2.5, 2.5);
        croix.line_to(COTE_CASE - 2.5, COTE_CASE - 2.5);
        croix.move_to(2.5, COTE_CASE - 2.5);
        croix.line_to(COTE_CASE - 2.5, 2.5);
        croix.stroke();
        let croix = croix.finish();
        self.pdf
            .form_xobject(self.apparence_croix, &croix)
            .bbox(boite);
        let vide = Content::new().finish();
        self.pdf
            .form_xobject(self.apparence_vide, &vide)
            .bbox(boite);
    }

    /// Dessine le contour d'une case (carré) ou d'un bouton (rond), cochée ou non.
    fn case(&mut self, x: f32, y: f32, rond: bool, cochee: bool) {
        let c = self.contenu();
        c.save_state();
        c.set_line_width(0.8);
        c.set_stroke_gray(0.25);
        if rond {
            cercle(c, x + COTE_CASE / 2.0, y + COTE_CASE / 2.0, COTE_CASE / 2.0);
        } else {
            c.rect(x, y, COTE_CASE, COTE_CASE);
        }
        c.stroke();
        if cochee {
            c.set_fill_rgb(VERT.0, VERT.1, VERT.2);
            c.set_stroke_rgb(VERT.0, VERT.1, VERT.2);
            if rond {
                cercle(c, x + COTE_CASE / 2.0, y + COTE_CASE / 2.0, 2.8);
                c.fill_nonzero();
            } else {
                c.set_line_width(1.4);
                c.move_to(x + 2.5, y + 2.5);
                c.line_to(x + COTE_CASE - 2.5, y + COTE_CASE - 2.5);
                c.move_to(x + 2.5, y + COTE_CASE - 2.5);
                c.line_to(x + COTE_CASE - 2.5, y + 2.5);
                c.stroke();
            }
        }
        c.restore_state();
    }

    /// Bouton d'un groupe radio (une seule réponse).
    fn bouton_radio(&mut self, groupe: Ref, etat: &str, x: f32, y: f32) -> Ref {
        let id = self.reference();
        let (on, off) = (self.apparence_rond, self.apparence_vide);
        let mut champ = self.pdf.form_field(id);
        champ.parent(groupe);
        let mut annotation = champ.into_annotation();
        annotation
            .rect(Rect::new(x, y, x + COTE_CASE, y + COTE_CASE))
            .flags(AnnotationFlags::PRINT)
            .appearance_state(Name(b"Off"));
        annotation
            .appearance()
            .normal()
            .streams()
            .pairs([(Name(etat.as_bytes()), on), (Name(b"Off"), off)]);
        annotation.finish();
        self.page().annotations.push(id);
        id
    }

    /// Case à cocher indépendante (plusieurs réponses).
    fn case_a_cocher(&mut self, nom: &str, x: f32, y: f32) {
        let id = self.reference();
        let (on, off) = (self.apparence_croix, self.apparence_vide);
        let mut champ = self.pdf.form_field(id);
        champ
            .partial_name(TextStr(nom))
            .field_type(FieldType::Button)
            .pair(Name(b"V"), Name(b"Off"));
        let mut annotation = champ.into_annotation();
        annotation
            .rect(Rect::new(x, y, x + COTE_CASE, y + COTE_CASE))
            .flags(AnnotationFlags::PRINT)
            .appearance_state(Name(b"Off"));
        annotation
            .appearance()
            .normal()
            .streams()
            .pairs([(Name(b"Oui"), on), (Name(b"Off"), off)]);
        annotation.finish();
        self.page().annotations.push(id);
        self.champs.push(id);
    }

    /// Champ texte d'une ligne (Nom, Prénom, Date).
    fn champ_texte(&mut self, nom: &str, x: f32, y: f32, l: f32) {
        let id = self.reference();
        let mut champ = self.pdf.form_field(id);
        champ
            .partial_name(TextStr(nom))
            .field_type(FieldType::Text)
            .vartext_default_appearance(Str(b"/F1 11 Tf 0 g"));
        let mut annotation = champ.into_annotation();
        annotation
            .rect(Rect::new(x, y - 3.0, x + l, y + 13.0))
            .flags(AnnotationFlags::PRINT);
        annotation.finish();
        self.page().annotations.push(id);
        self.champs.push(id);
        let c = self.contenu();
        c.save_state();
        c.set_line_width(0.6);
        c.set_stroke_gray(0.4);
        c.move_to(x, y - 3.0);
        c.line_to(x + l, y - 3.0);
        c.stroke();
        c.restore_state();
    }

    // -------------------------------------------------------------- en-tête

    fn en_tete(&mut self, en_tete: &EnTete, corrige: bool) -> Result<(), ErreurPdf> {
        let mut x_texte = MARGE;
        let haut = self.y;
        if let Some(logo) = &en_tete.logo {
            self.image(logo, MARGE, 120.0, 60.0)?;
            let i = self.integrer_image(logo)?;
            let echelle = (0.75f32).min(120.0 / i.largeur).min(60.0 / i.hauteur);
            x_texte = MARGE + i.largeur * echelle + 14.0;
        }
        let bas_logo = self.y;
        self.y = haut;
        if !en_tete.organisme.trim().is_empty() {
            self.gris(0.35);
            self.paragraphe(
                x_texte,
                LARGEUR_PAGE - MARGE - x_texte,
                &en_tete.organisme,
                12.0,
                Style::Gras,
            );
        }
        self.gris(0.0);
        let titre = if corrige {
            format!("{} – CORRIGÉ", en_tete.titre)
        } else {
            en_tete.titre.clone()
        };
        if !titre.trim().is_empty() {
            self.paragraphe(
                x_texte,
                LARGEUR_PAGE - MARGE - x_texte,
                &titre,
                16.0,
                Style::Gras,
            );
        }
        self.y = self.y.min(bas_logo) - 10.0;

        if !corrige {
            let y = self.y - 14.0;
            let mut x = MARGE;
            for (libelle, nom, l) in [
                ("Nom :", "nom", 135.0),
                ("Prénom :", "prenom", 120.0),
                ("Date :", "date", 70.0),
            ] {
                let o = winansi(libelle);
                self.ecrire_ligne(x, y, &o, TAILLE, Style::Gras);
                x += largeur(&o, TAILLE, Style::Gras) + 6.0;
                self.champ_texte(nom, x, y, l);
                x += l + 18.0;
            }
            self.y = y - 16.0;
        }
        if !en_tete.consignes.trim().is_empty() {
            self.gris(0.3);
            self.paragraphe(
                MARGE,
                LARGEUR_PAGE - 2.0 * MARGE,
                &en_tete.consignes,
                10.0,
                Style::Normal,
            );
            self.gris(0.0);
        }
        self.gris(0.3);
        let y = self.y - 10.0;
        if corrige {
            let o = winansi("Les bonnes réponses sont cochées en vert.");
            self.ecrire_ligne(MARGE, y, &o, 9.0, Style::Normal);
        } else {
            // Symboles dessinés, faute de glyphe dans la police standard.
            let mut x = MARGE;
            for (rond, texte) in [
                (true, "une seule réponse possible"),
                (false, "plusieurs réponses possibles"),
            ] {
                self.case(x, y - 1.5, rond, false);
                let o = winansi(texte);
                self.ecrire_ligne(x + COTE_CASE + 5.0, y, &o, 9.0, Style::Normal);
                x += COTE_CASE + 5.0 + largeur(&o, 9.0, Style::Normal) + 24.0;
            }
        }
        self.gris(0.0);
        self.y = y - 8.0;
        let y = self.y;
        let c = self.contenu();
        c.save_state();
        c.set_line_width(0.5);
        c.set_stroke_gray(0.7);
        c.move_to(MARGE, y);
        c.line_to(LARGEUR_PAGE - MARGE, y);
        c.stroke();
        c.restore_state();
        self.y -= 14.0;
        Ok(())
    }

    // ------------------------------------------------------------ questions

    fn question(&mut self, n: usize, q: &Question, corrige: bool) -> Result<(), ErreurPdf> {
        let id = q.id.ok_or(ErreurPdf::QuestionSansIdentifiant(n))?;
        let unique = q.type_question == TypeQuestion::Unique;
        let lignes = Self::nombre_lignes(&q.enonce, LARGEUR_PAGE - MARGE - X_ENONCE, TAILLE, true);
        // L'énoncé et la première proposition restent sur la même page (sauf énoncé très long).
        self.place((lignes as f32 * INTERLIGNE + 2.0 * INTERLIGNE + 12.0).min(HAUTEUR_PAGE / 2.0));
        let numero = winansi(&format!("{n}."));
        let y = self.y - TAILLE;
        self.ecrire_ligne(MARGE, y, &numero, TAILLE, Style::Gras);
        self.texte(
            X_ENONCE,
            LARGEUR_PAGE - MARGE - X_ENONCE,
            &q.enonce,
            TAILLE,
            true,
        );
        self.gris(0.4);
        self.paragraphe(
            X_ENONCE,
            400.0,
            if unique {
                "Une seule réponse possible."
            } else {
                "Plusieurs réponses possibles."
            },
            8.5,
            Style::Normal,
        );
        self.gris(0.0);
        for image in &q.images {
            self.image(image, X_ENONCE, 300.0, 170.0)?;
        }
        self.y -= 3.0;

        let groupe = (unique && !corrige).then(|| self.reference());
        let mut boutons = Vec::new();
        for (i, r) in q.reponses.iter().enumerate() {
            let rid = r.id.ok_or(ErreurPdf::QuestionSansIdentifiant(n))?;
            let lignes = Self::nombre_lignes(
                &r.texte,
                LARGEUR_PAGE - MARGE - X_PROPOSITION,
                TAILLE,
                corrige && r.correcte,
            );
            self.place((lignes.max(1) as f32 * INTERLIGNE + 4.0).min(HAUTEUR_PAGE / 2.0));
            let y_case = self.y - TAILLE + 0.5 - 1.5;
            if corrige {
                self.case(X_CASE, y_case, unique, r.correcte);
            } else {
                self.case(X_CASE, y_case, unique, false);
                match groupe {
                    Some(g) => {
                        boutons.push(self.bouton_radio(g, &format!("r{rid}"), X_CASE, y_case))
                    }
                    None => self.case_a_cocher(&format!("q{n}_{id}_r{rid}"), X_CASE, y_case),
                }
            }
            let lettre = [b'A' + (i as u8 % 26), b'.'];
            let y = self.y - TAILLE;
            let bonne = corrige && r.correcte;
            if bonne {
                self.couleur(VERT);
            }
            self.ecrire_ligne(X_LETTRE, y, &lettre, TAILLE, Style::Gras);
            if r.texte.trim().is_empty() {
                self.y -= TAILLE * 1.3;
            } else {
                self.texte(
                    X_PROPOSITION,
                    LARGEUR_PAGE - MARGE - X_PROPOSITION,
                    &r.texte,
                    TAILLE,
                    bonne,
                );
            }
            self.gris(0.0);
            for image in &r.images {
                self.image(image, X_PROPOSITION, 220.0, 120.0)?;
            }
            self.y -= 3.0;
        }
        if let Some(g) = groupe {
            let mut champ = self.pdf.form_field(g);
            champ
                .partial_name(TextStr(&format!("q{n}_{id}")))
                .field_type(FieldType::Button)
                .field_flags(FieldFlags::RADIO | FieldFlags::NO_TOGGLE_TO_OFF)
                .children(boutons);
            champ.pair(Name(b"V"), Name(b"Off"));
            champ.finish();
            self.champs.push(g);
        }
        if corrige {
            if let Some(explication) = q.explication.as_deref().filter(|e| !e.trim().is_empty()) {
                self.gris(0.3);
                self.texte(
                    X_ENONCE,
                    LARGEUR_PAGE - MARGE - X_ENONCE,
                    &format!("Explication : {explication}"),
                    9.5,
                    false,
                );
                self.gris(0.0);
            }
        }
        self.y -= 10.0;
        Ok(())
    }

    // ------------------------------------------------------------------ fin

    /// Écrit une police TrueType intégrée (fichier complet, compressé) en codage WinAnsi.
    fn police_integree(&mut self, id: Ref, style: Style) {
        let p = police(style);
        let id_descripteur = self.reference();
        let id_fichier = self.reference();
        let compresse = compress_to_vec_zlib(p.donnees, CompressionLevel::BestCompression as u8);
        self.pdf
            .stream(id_fichier, &compresse)
            .filter(Filter::FlateDecode)
            .pair(Name(b"Length1"), p.donnees.len() as i32);
        self.pdf
            .font_descriptor(id_descripteur)
            .name(Name(p.nom.as_bytes()))
            .flags(if style == Style::Code {
                FontFlags::NON_SYMBOLIC | FontFlags::FIXED_PITCH
            } else {
                FontFlags::NON_SYMBOLIC
            })
            .bbox(Rect::new(p.boite[0], p.boite[1], p.boite[2], p.boite[3]))
            .italic_angle(0.0)
            .ascent(p.ascendante)
            .descent(p.descendante)
            .cap_height(p.hauteur_capitales)
            .stem_v(if style == Style::Gras { 140.0 } else { 80.0 })
            .font_file2(id_fichier);
        let mut dict = self.pdf.indirect(id).dict();
        dict.pair(Name(b"Type"), Name(b"Font"));
        dict.pair(Name(b"Subtype"), Name(b"TrueType"));
        dict.pair(Name(b"BaseFont"), Name(p.nom.as_bytes()));
        dict.pair(Name(b"FirstChar"), 32);
        dict.pair(Name(b"LastChar"), 255);
        dict.insert(Name(b"Widths"))
            .array()
            .items(p.largeurs[32..].iter().map(|&l| f32::from(l)));
        dict.pair(Name(b"FontDescriptor"), id_descripteur);
        dict.pair(Name(b"Encoding"), Name(b"WinAnsiEncoding"));
    }

    fn terminer(mut self, en_tete: &EnTete, formulaire: bool) -> Vec<u8> {
        let catalogue = Ref::new(1);
        let arbre = Ref::new(2);
        let police = Ref::new(6);
        let police_gras = Ref::new(7);
        let police_code = Ref::new(9);
        let info = Ref::new(8);
        let total = self.pages.len();
        let pied = winansi(
            &[en_tete.organisme.trim(), en_tete.titre.trim()]
                .into_iter()
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" – "),
        );
        let pages = std::mem::take(&mut self.pages);
        let mut ids = Vec::new();
        for (i, mut page) in pages.into_iter().enumerate() {
            let id_page = self.reference();
            let id_contenu = self.reference();
            ids.push(id_page);
            let numero = winansi(&format!("Page {} / {}", i + 1, total));
            let c = &mut page.contenu;
            c.set_fill_gray(0.45);
            for (x, texte) in [
                (MARGE, pied.as_slice()),
                (
                    LARGEUR_PAGE - MARGE - largeur(&numero, 8.0, Style::Normal),
                    numero.as_slice(),
                ),
            ] {
                c.begin_text();
                c.set_font(POLICE, 8.0);
                c.next_line(x, 30.0);
                c.show(Str(texte));
                c.end_text();
            }
            let flux = page.contenu.finish();
            self.pdf.stream(id_contenu, &flux);
            let mut p = self.pdf.page(id_page);
            p.media_box(Rect::new(0.0, 0.0, LARGEUR_PAGE, HAUTEUR_PAGE))
                .parent(arbre)
                .contents(id_contenu);
            let mut ressources = p.resources();
            ressources
                .fonts()
                .pair(POLICE, police)
                .pair(POLICE_GRAS, police_gras)
                .pair(POLICE_CODE, police_code);
            ressources
                .x_objects()
                .pairs(page.images.iter().map(|(n, r)| (Name(n.as_bytes()), *r)));
            ressources.finish();
            if !page.annotations.is_empty() {
                p.annotations(page.annotations.iter().copied());
            }
            p.finish();
        }
        self.pdf.pages(arbre).kids(ids).count(total as i32);
        for (id, style) in [police, police_gras, police_code]
            .into_iter()
            .zip(Style::TOUS)
        {
            self.police_integree(id, style);
        }
        let mut cat = self.pdf.catalog(catalogue);
        cat.pages(arbre);
        if formulaire {
            let mut form = cat.form();
            form.fields(self.champs.iter().copied());
            form.default_appearance(Str(b"/F1 11 Tf 0 g"));
            form.pair(Name(b"NeedAppearances"), true);
            form.default_resources().fonts().pair(POLICE, police);
        }
        cat.finish();
        self.pdf
            .document_info(info)
            .title(TextStr(en_tete.titre.trim()))
            .subject(TextStr(if formulaire {
                "QCM-SUJET-1"
            } else {
                "QCM-CORRIGE-1"
            }))
            .creator(TextStr("QCM Concepteur"));
        self.pdf.finish()
    }
}

/// Cercle approché par quatre courbes de Bézier.
fn cercle(c: &mut Content, cx: f32, cy: f32, r: f32) {
    let k = 0.5523 * r;
    c.move_to(cx + r, cy);
    c.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
    c.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
    c.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
    c.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    c.close_path();
}

/// Sujet à remplir à l'écran ou à imprimer. Les propositions sont dans l'ordre donné.
pub fn sujet(en_tete: &EnTete, questions: &[Question]) -> Result<Vec<u8>, ErreurPdf> {
    let mut d = Document::new();
    d.en_tete(en_tete, false)?;
    for (i, q) in questions.iter().enumerate() {
        d.question(i + 1, q, false)?;
    }
    Ok(d.terminer(en_tete, true))
}

/// Corrigé du même sujet : bonnes réponses cochées en vert, explications.
pub fn corrige(en_tete: &EnTete, questions: &[Question]) -> Result<Vec<u8>, ErreurPdf> {
    let mut d = Document::new();
    d.en_tete(en_tete, true)?;
    for (i, q) in questions.iter().enumerate() {
        d.question(i + 1, q, true)?;
    }
    Ok(d.terminer(en_tete, false))
}

// ------------------------------------------------------------------ lecture

/// Réponse lue dans un sujet rempli.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReponsePdf {
    /// Rang dans le sujet, à partir de 1.
    pub numero: usize,
    pub question_id: i64,
    /// Identifiants des propositions cochées.
    pub choix: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CopiePdf {
    pub nom: String,
    pub prenom: String,
    pub date: String,
    pub reponses: Vec<ReponsePdf>,
}

/// Lit les champs d'un sujet rempli.
pub fn lire_copie(octets: &[u8]) -> Result<CopiePdf, ErreurPdf> {
    use lopdf::Object;
    let doc = lopdf::Document::load_mem(octets).map_err(|_| ErreurPdf::Illisible)?;
    let form = doc
        .catalog()
        .ok()
        .and_then(|c| c.get_deref(b"AcroForm", &doc).ok())
        .and_then(|f| f.as_dict().ok())
        .ok_or(ErreurPdf::PasUnSujet)?;
    let champs = form
        .get_deref(b"Fields", &doc)
        .and_then(Object::as_array)
        .map_err(|_| ErreurPdf::PasUnSujet)?;

    let mut copie = CopiePdf::default();
    let mut questions: BTreeMap<usize, ReponsePdf> = BTreeMap::new();
    let mut pile: Vec<&Object> = champs.iter().collect();
    while let Some(objet) = pile.pop() {
        let Ok((_, Object::Dictionary(champ))) = doc.dereference(objet) else {
            continue;
        };
        let Some(nom) = champ
            .get(b"T")
            .ok()
            .and_then(|t| lopdf::decode_text_string(t).ok())
        else {
            continue;
        };
        let valeur = champ.get_deref(b"V", &doc).ok();
        let texte = || {
            valeur
                .and_then(|v| lopdf::decode_text_string(v).ok())
                .unwrap_or_default()
                .trim()
                .to_owned()
        };
        // Valeur d'un bouton : le nom de l'état choisi, sinon l'état affiché.
        let etat = || -> Option<String> {
            let v = valeur
                .and_then(|v| v.as_name().ok())
                .or_else(|| champ.get(b"AS").ok().and_then(|a| a.as_name().ok()))?;
            let v = String::from_utf8_lossy(v).into_owned();
            (v != "Off").then_some(v)
        };
        match nom.as_str() {
            "nom" => copie.nom = texte(),
            "prenom" => copie.prenom = texte(),
            "date" => copie.date = texte(),
            _ => {
                let Some((numero, question_id, proposition)) = decoder_nom(&nom) else {
                    continue;
                };
                let entree = questions.entry(numero).or_insert(ReponsePdf {
                    numero,
                    question_id,
                    choix: Vec::new(),
                });
                match proposition {
                    Some(r) => {
                        if etat().is_some() {
                            entree.choix.push(r);
                        }
                    }
                    None => {
                        let mut choisi = etat();
                        // Certains lecteurs n'écrivent l'état que sur le bouton coché.
                        if choisi.is_none() {
                            if let Ok(enfants) =
                                champ.get_deref(b"Kids", &doc).and_then(Object::as_array)
                            {
                                choisi = enfants.iter().find_map(|e| {
                                    let (_, e) = doc.dereference(e).ok()?;
                                    let a = e.as_dict().ok()?.get(b"AS").ok()?.as_name().ok()?;
                                    (a != b"Off").then(|| String::from_utf8_lossy(a).into_owned())
                                });
                            }
                        }
                        if let Some(r) = choisi.and_then(|c| c.strip_prefix('r')?.parse().ok()) {
                            entree.choix.push(r);
                        }
                    }
                }
            }
        }
    }
    if questions.is_empty() {
        return Err(ErreurPdf::PasUnSujet);
    }
    copie.reponses = questions
        .into_values()
        .map(|mut r| {
            r.choix.sort_unstable();
            r.choix.dedup();
            r
        })
        .collect();
    Ok(copie)
}

/// `q3_42` → (3, 42, None) ; `q3_42_r57` → (3, 42, Some(57)).
fn decoder_nom(nom: &str) -> Option<(usize, i64, Option<i64>)> {
    let mut parties = nom.strip_prefix('q')?.split('_');
    let numero = parties.next()?.parse().ok()?;
    let question = parties.next()?.parse().ok()?;
    let proposition = match parties.next() {
        None => None,
        Some(r) => Some(r.strip_prefix('r')?.parse().ok()?),
    };
    Some((numero, question, proposition))
}

#[cfg(test)]
mod tests;
