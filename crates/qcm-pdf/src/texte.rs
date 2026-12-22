//! Texte en codage WinAnsi (Windows-1252) : paragraphes, mesure et coupure en lignes.

use crate::polices::{police, Style};

/// Un paragraphe d'énoncé, de proposition ou d'explication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bloc {
    pub texte: String,
    /// En police à chasse fixe, avec ses retours à la ligne et son indentation.
    pub code: bool,
}

/// Découpe un texte en paragraphes, séparés par une ligne vide. Un paragraphe de plusieurs
/// lignes, ou dont une ligne commence par une espace ou une tabulation, est du code.
/// Même règle que `blocs` dans apps/commun/texte.ts.
pub fn blocs(texte: &str) -> Vec<Bloc> {
    let texte = texte
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .replace('\t', "    ");
    let mut blocs = Vec::new();
    let mut courant: Vec<&str> = Vec::new();
    let mut fermer = |courant: &mut Vec<&str>| {
        if !courant.is_empty() {
            let texte = courant.join("\n").trim_end().to_string();
            let code = courant.len() > 1 || texte.starts_with(' ');
            blocs.push(Bloc { texte, code });
            courant.clear();
        }
    };
    for ligne in texte.split('\n') {
        if ligne.trim().is_empty() {
            fermer(&mut courant);
        } else {
            courant.push(ligne);
        }
    }
    fermer(&mut courant);
    blocs
}

/// Convertit en WinAnsi. Quelques caractères courants absents de ce codage sont remplacés
/// par un équivalent (≤ devient <=) ; les autres deviennent « ? ».
pub fn winansi(texte: &str) -> Vec<u8> {
    let mut octets = Vec::with_capacity(texte.len());
    for c in texte.chars() {
        match equivalent(c) {
            Some(e) => octets.extend_from_slice(e.as_bytes()),
            None => octets.push(octet(c)),
        }
    }
    octets
}

fn equivalent(c: char) -> Option<&'static str> {
    Some(match c {
        '≤' => "<=",
        '≥' => ">=",
        '≠' => "!=",
        '≈' => "~",
        '→' | '⟶' => "->",
        '←' => "<-",
        '⇒' => "=>",
        '⇐' => "<=",
        '↔' | '⇔' => "<->",
        '−' | '‐' | '‑' | '‒' => "-",
        '′' => "'",
        '″' => "\"",
        '✓' | '✔' => "v",
        '✗' | '✘' => "x",
        '\u{2000}'..='\u{2006}' | '\u{2008}'..='\u{200a}' | '\u{3000}' => " ",
        '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' => "",
        _ => return None,
    })
}

fn octet(c: char) -> u8 {
    match c {
        '\t' => b' ',
        ' '..='~' => c as u8,
        '\u{a0}'..='\u{ff}' => c as u32 as u8,
        '\u{202f}' | '\u{2007}' => 0xa0,
        '€' => 0x80,
        '‚' => 0x82,
        'ƒ' => 0x83,
        '„' => 0x84,
        '…' => 0x85,
        '†' => 0x86,
        '‡' => 0x87,
        'ˆ' => 0x88,
        '‰' => 0x89,
        'Š' => 0x8a,
        '‹' => 0x8b,
        'Œ' => 0x8c,
        'Ž' => 0x8e,
        '‘' => 0x91,
        '’' => 0x92,
        '“' => 0x93,
        '”' => 0x94,
        '•' => 0x95,
        '–' => 0x96,
        '—' => 0x97,
        '˜' => 0x98,
        '™' => 0x99,
        'š' => 0x9a,
        '›' => 0x9b,
        'œ' => 0x9c,
        'ž' => 0x9e,
        'Ÿ' => 0x9f,
        _ => b'?',
    }
}

/// Caractère correspondant à un code WinAnsi ; `None` pour les codes inutilisés.
pub fn caractere(code: u8) -> Option<char> {
    const SPECIAUX: [char; 32] = [
        '€', '\0', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\0', 'Ž', '\0', '\0',
        '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\0', 'ž', 'Ÿ',
    ];
    match code {
        0x20..=0x7e | 0xa0..=0xff => Some(char::from(code)),
        0x80..=0x9f => Some(SPECIAUX[usize::from(code - 0x80)]).filter(|&c| c != '\0'),
        _ => None,
    }
}

/// Largeur en points d'un texte WinAnsi.
pub fn largeur(octets: &[u8], taille: f32, style: Style) -> f32 {
    let table = &police(style).largeurs;
    octets
        .iter()
        .map(|&o| f32::from(table[o as usize]))
        .sum::<f32>()
        * taille
        / 1000.0
}

/// Coupe un texte en lignes d'au plus `largeur_max` points. Les retours à la ligne du texte
/// et l'indentation en début de ligne sont conservés ; la suite d'une ligne coupée garde
/// son indentation ; un mot trop long est coupé.
pub fn couper(texte: &str, largeur_max: f32, taille: f32, style: Style) -> Vec<Vec<u8>> {
    let mut lignes = Vec::new();
    for paragraphe in texte.split('\n') {
        let octets = winansi(paragraphe.trim_end());
        let n_retrait = octets.iter().take_while(|&&o| o == b' ').count();
        let mut retrait = octets[..n_retrait].to_vec();
        if largeur(&retrait, taille, style) > largeur_max / 2.0 {
            retrait.clear();
        }
        let mut ligne: Vec<u8> = retrait.clone();
        let mut vide = true;
        for mot in octets[n_retrait..].split(|&o| o == b' ') {
            let mut mot = mot.to_vec();
            let essai = if vide {
                [ligne.as_slice(), &mot].concat()
            } else {
                [ligne.as_slice(), b" ", &mot].concat()
            };
            if largeur(&essai, taille, style) <= largeur_max {
                ligne = essai;
                vide = false;
                continue;
            }
            if !vide {
                lignes.push(std::mem::replace(&mut ligne, retrait.clone()));
            }
            let place = largeur_max - largeur(&retrait, taille, style);
            while largeur(&mot, taille, style) > place && mot.len() > 1 {
                let mut n = mot.len() - 1;
                while n > 1 && largeur(&mot[..n], taille, style) > place {
                    n -= 1;
                }
                lignes.push([retrait.as_slice(), &mot[..n]].concat());
                mot = mot[n..].to_vec();
            }
            ligne = [retrait.as_slice(), &mot].concat();
            vide = false;
        }
        lignes.push(ligne);
    }
    lignes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_en_winansi() {
        assert_eq!(winansi("é€œ"), [0xe9, 0x80, 0x9c]);
        assert_eq!(winansi("→ ≤"), b"-> <=");
        assert_eq!(winansi("✿"), b"?");
    }

    #[test]
    fn largeurs() {
        assert_eq!(largeur(b"A", 1000.0, Style::Normal), 667.0);
        assert!(largeur(b"A", 10.0, Style::Gras) > largeur(b"i", 10.0, Style::Gras));
        assert_eq!(
            largeur(b"i", 10.0, Style::Code),
            largeur(b"W", 10.0, Style::Code)
        );
    }

    #[test]
    fn coupure() {
        let n = Style::Normal;
        let lignes = couper("un deux trois quatre cinq six", 60.0, 11.0, n);
        assert!(lignes.len() > 1);
        assert!(lignes.iter().all(|l| largeur(l, 11.0, n) <= 60.0));
        assert_eq!(lignes.concat().len() + lignes.len() - 1, 29);
        assert_eq!(
            couper("a\nb", 100.0, 11.0, n),
            [b"a".to_vec(), b"b".to_vec()]
        );
        let long = couper(&"x".repeat(200), 50.0, 11.0, n);
        assert!(long.len() > 3);
    }

    #[test]
    fn indentation_conservee() {
        let c = Style::Code;
        let lignes = couper("for i in t:\n    if i  > 0:\n\tprint(i)", 400.0, 10.0, c);
        assert_eq!(
            lignes,
            [
                b"for i in t:".to_vec(),
                b"    if i  > 0:".to_vec(),
                b" print(i)".to_vec()
            ]
        );
        // Ligne trop longue : la suite garde l'indentation.
        let lignes = couper("    aaaa bbbb cccc", 6.0 * 13.0, 10.0, c);
        assert_eq!(lignes, [b"    aaaa bbbb".to_vec(), b"    cccc".to_vec()]);
    }

    #[test]
    fn paragraphes_et_code() {
        let b = blocs("Qu'affiche ce code ?\n\nfor i in range(2):\n\tprint(i)\n\n  \n");
        assert_eq!(b.len(), 2);
        assert!(!b[0].code);
        assert_eq!(b[1].texte, "for i in range(2):\n    print(i)");
        assert!(b[1].code);
        assert!(blocs("    x = 1")[0].code);
        assert!(!blocs("Une seule ligne.")[0].code);
        assert!(blocs("").is_empty());
    }

    #[test]
    fn caracteres_winansi_aller_retour() {
        for code in 0x20..=0xffu8 {
            if let Some(c) = caractere(code) {
                assert_eq!(winansi(&c.to_string()), [code], "code {code:#x}");
            }
        }
        assert_eq!(caractere(0x81), None);
    }
}
