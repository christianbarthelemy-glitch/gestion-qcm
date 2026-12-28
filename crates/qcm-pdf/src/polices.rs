//! Polices intégrées aux PDF : Liberation Sans, normale et grasse, et Liberation Mono pour
//! le code (licence SIL OFL 1.1, voir `polices/LICENCE-OFL.txt`). Elles ont les mêmes
//! largeurs qu'Arial et Courier New, et le sujet s'affiche et s'imprime à l'identique sur
//! tous les postes, même sans ces polices.
//!
//! Elles sont utilisées en codage WinAnsi (Windows-1252), y compris pour le texte que le
//! candidat saisit dans les champs du formulaire.

use std::sync::OnceLock;

use crate::texte::caractere;

pub struct Police {
    /// Nom PostScript, sans espace.
    pub nom: &'static str,
    /// Fichier TrueType complet.
    pub donnees: &'static [u8],
    /// Largeur de chaque code WinAnsi, en 1/1000 d'em.
    pub largeurs: [u16; 256],
    pub ascendante: f32,
    pub descendante: f32,
    pub hauteur_capitales: f32,
    /// Boîte englobante : xmin, ymin, xmax, ymax.
    pub boite: [f32; 4],
}

/// Les trois polices d'un sujet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Normal,
    Gras,
    /// Chasse fixe, pour le code.
    Code,
}

impl Style {
    pub const TOUS: [Style; 3] = [Style::Normal, Style::Gras, Style::Code];
}

static NORMALE: OnceLock<Police> = OnceLock::new();
static GRASSE: OnceLock<Police> = OnceLock::new();
static CODE: OnceLock<Police> = OnceLock::new();

pub fn police(style: Style) -> &'static Police {
    match style {
        Style::Gras => GRASSE.get_or_init(|| {
            charger(
                "LiberationSans-Bold",
                include_bytes!("../polices/LiberationSans-Bold.ttf"),
            )
        }),
        Style::Normal => NORMALE.get_or_init(|| {
            charger(
                "LiberationSans",
                include_bytes!("../polices/LiberationSans-Regular.ttf"),
            )
        }),
        Style::Code => CODE.get_or_init(|| {
            charger(
                "LiberationMono",
                include_bytes!("../polices/LiberationMono-Regular.ttf"),
            )
        }),
    }
}

fn charger(nom: &'static str, donnees: &'static [u8]) -> Police {
    let face = ttf_parser::Face::parse(donnees, 0).expect("police intégrée valide");
    let echelle = 1000.0 / f32::from(face.units_per_em());
    let mesure = |v: i16| (f32::from(v) * echelle).round();
    let mut largeurs = [0u16; 256];
    for (code, largeur) in largeurs.iter_mut().enumerate().skip(32) {
        let glyphe = caractere(code as u8)
            .and_then(|c| face.glyph_index(c))
            .or_else(|| face.glyph_index('?'));
        if let Some(g) = glyphe {
            let avance = face.glyph_hor_advance(g).unwrap_or(0);
            *largeur = (f32::from(avance) * echelle).round() as u16;
        }
    }
    let b = face.global_bounding_box();
    Police {
        nom,
        donnees,
        largeurs,
        ascendante: mesure(face.ascender()),
        descendante: mesure(face.descender()),
        hauteur_capitales: mesure(face.capital_height().unwrap_or(face.ascender())),
        boite: [
            mesure(b.x_min),
            mesure(b.y_min),
            mesure(b.x_max),
            mesure(b.y_max),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn largeurs_identiques_a_arial() {
        let n = police(Style::Normal);
        assert_eq!(n.largeurs[b'a' as usize], 556);
        assert_eq!(n.largeurs[b' ' as usize], 278);
        assert_eq!(n.largeurs[0xe9], 556, "é");
        assert_eq!(n.largeurs[0x80], 556, "€");
        assert_eq!(police(Style::Gras).largeurs[b'W' as usize], 944);
        let code = police(Style::Code);
        assert_eq!(code.largeurs[b'i' as usize], 600);
        assert_eq!(code.largeurs[b'W' as usize], 600);
        assert!(n.ascendante > 800.0 && n.descendante < -150.0);
    }
}
