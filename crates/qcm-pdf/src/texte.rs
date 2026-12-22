//! Texte en codage WinAnsi (Windows-1252) : mesure et coupure en lignes.

use crate::polices::police;

/// Convertit en WinAnsi ; un caractère absent de ce codage devient « ? ».
pub fn winansi(texte: &str) -> Vec<u8> {
    texte.chars().map(octet).collect()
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
pub fn largeur(octets: &[u8], taille: f32, gras: bool) -> f32 {
    let table = &police(gras).largeurs;
    octets
        .iter()
        .map(|&o| f32::from(table[o as usize]))
        .sum::<f32>()
        * taille
        / 1000.0
}

/// Coupe un texte en lignes d'au plus `largeur_max` points. Les retours à la ligne du texte
/// sont conservés ; un mot trop long est coupé.
pub fn couper(texte: &str, largeur_max: f32, taille: f32, gras: bool) -> Vec<Vec<u8>> {
    let mut lignes = Vec::new();
    for paragraphe in texte.split('\n') {
        let mut ligne: Vec<u8> = Vec::new();
        for mot in winansi(paragraphe.trim_end()).split(|&o| o == b' ') {
            let mut mot = mot.to_vec();
            let essai = if ligne.is_empty() {
                mot.clone()
            } else {
                [ligne.as_slice(), b" ", &mot].concat()
            };
            if largeur(&essai, taille, gras) <= largeur_max {
                ligne = essai;
                continue;
            }
            if !ligne.is_empty() {
                lignes.push(std::mem::take(&mut ligne));
            }
            while largeur(&mot, taille, gras) > largeur_max && mot.len() > 1 {
                let mut n = mot.len() - 1;
                while n > 1 && largeur(&mot[..n], taille, gras) > largeur_max {
                    n -= 1;
                }
                lignes.push(mot[..n].to_vec());
                mot = mot[n..].to_vec();
            }
            ligne = mot;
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
        assert_eq!(winansi("→"), b"?");
    }

    #[test]
    fn largeurs() {
        assert_eq!(largeur(b"A", 1000.0, false), 667.0);
        assert!(largeur(b"A", 10.0, true) > largeur(b"i", 10.0, true));
    }

    #[test]
    fn coupure() {
        let lignes = couper("un deux trois quatre cinq six", 60.0, 11.0, false);
        assert!(lignes.len() > 1);
        assert!(lignes.iter().all(|l| largeur(l, 11.0, false) <= 60.0));
        assert_eq!(lignes.concat().len() + lignes.len() - 1, 29);
        assert_eq!(
            couper("a\nb", 100.0, 11.0, false),
            [b"a".to_vec(), b"b".to_vec()]
        );
        let long = couper(&"x".repeat(200), 50.0, 11.0, false);
        assert!(long.len() > 3);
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
