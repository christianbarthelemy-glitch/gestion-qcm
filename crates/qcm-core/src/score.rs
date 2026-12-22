//! Correction des réponses : barème « tout ou rien ».

use std::collections::BTreeSet;

use crate::modele::Question;

/// Vrai si les choix cochés sont exactement les bonnes réponses : ni plus, ni moins.
pub fn est_juste(question: &Question, choix: &[i64]) -> bool {
    let bonnes: BTreeSet<i64> = question.bonnes_reponses().into_iter().collect();
    let cochees: BTreeSet<i64> = choix.iter().copied().collect();
    !bonnes.is_empty() && bonnes == cochees
}

/// Score d'une série.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    pub justes: usize,
    pub total: usize,
}

impl Score {
    /// Pourcentage arrondi à l'entier le plus proche.
    pub fn pourcentage(&self) -> u32 {
        (self.justes * 100 + self.total / 2)
            .checked_div(self.total)
            .unwrap_or(0) as u32
    }
}

/// Calcule le score d'une série à partir des choix du candidat pour chaque question.
pub fn noter<'a>(reponses: impl IntoIterator<Item = (&'a Question, &'a [i64])>) -> Score {
    let mut score = Score {
        justes: 0,
        total: 0,
    };
    for (question, choix) in reponses {
        score.total += 1;
        if est_juste(question, choix) {
            score.justes += 1;
        }
    }
    score
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::{Reponse, TypeQuestion};

    fn question_lue(bonnes: &[bool]) -> Question {
        let reponses = bonnes
            .iter()
            .enumerate()
            .map(|(i, b)| Reponse {
                id: Some(i as i64 + 10),
                ..Reponse::texte(format!("Choix {i}"), *b)
            })
            .collect();
        Question::nouvelle(1, 1, TypeQuestion::Multiple, "Q", reponses)
    }

    #[test]
    fn tout_ou_rien() {
        let q = question_lue(&[true, false, true]); // bonnes : 10 et 12
        assert!(est_juste(&q, &[12, 10]));
        assert!(!est_juste(&q, &[10]), "il manque une bonne réponse");
        assert!(!est_juste(&q, &[10, 11, 12]), "une mauvaise case cochée");
        assert!(!est_juste(&q, &[]));
    }

    #[test]
    fn score_et_pourcentage() {
        let q1 = question_lue(&[true, false]);
        let q2 = question_lue(&[false, true]);
        let q3 = question_lue(&[true, false]);
        let score = noter([(&q1, &[10][..]), (&q2, &[10][..]), (&q3, &[10][..])]);
        assert_eq!(
            score,
            Score {
                justes: 2,
                total: 3
            }
        );
        assert_eq!(score.pourcentage(), 67);
    }
}
