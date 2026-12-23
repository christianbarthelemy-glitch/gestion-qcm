//! Tirage aléatoire d'une série de questions, sans doublon.

use rand::seq::SliceRandom;
use rand::Rng;

use crate::TypeQuestion;

/// Ce que demande le candidat : un domaine, une tranche de niveaux, un nombre de questions et,
/// s'il le souhaite, un seul type de questions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CritereSerie {
    pub domaine_id: i64,
    pub niveau_min: u32,
    pub niveau_max: u32,
    pub nombre: usize,
    /// `None` : réponse unique et réponses multiples mélangées.
    pub type_question: Option<TypeQuestion>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErreurTirage {
    #[error("il faut demander au moins une question")]
    NombreNul,

    #[error("la tranche de niveaux est invalide ({min} à {max})")]
    TrancheInvalide { min: u32, max: u32 },

    #[error(
        "{demandees} questions demandées, mais seulement {disponibles} disponibles pour ce choix"
    )]
    PasAssezDeQuestions {
        demandees: usize,
        disponibles: usize,
    },
}

impl CritereSerie {
    pub fn verifier(&self) -> Result<(), ErreurTirage> {
        if self.nombre == 0 {
            return Err(ErreurTirage::NombreNul);
        }
        if self.niveau_min < 1 || self.niveau_min > self.niveau_max {
            return Err(ErreurTirage::TrancheInvalide {
                min: self.niveau_min,
                max: self.niveau_max,
            });
        }
        Ok(())
    }
}

/// Choisit `nombre` identifiants distincts parmi `disponibles`, dans un ordre aléatoire.
///
/// Les doublons éventuels de `disponibles` sont ignorés : une question ne sort qu'une fois.
pub fn tirer<R: Rng + ?Sized>(
    disponibles: &[i64],
    nombre: usize,
    rng: &mut R,
) -> Result<Vec<i64>, ErreurTirage> {
    if nombre == 0 {
        return Err(ErreurTirage::NombreNul);
    }
    let mut ids = disponibles.to_vec();
    ids.sort_unstable();
    ids.dedup();
    if nombre > ids.len() {
        return Err(ErreurTirage::PasAssezDeQuestions {
            demandees: nombre,
            disponibles: ids.len(),
        });
    }
    ids.shuffle(rng);
    ids.truncate(nombre);
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;
    use std::collections::HashSet;

    #[test]
    fn tire_le_bon_nombre_sans_doublon() {
        let mut rng = StdRng::seed_from_u64(1);
        let ids: Vec<i64> = (1..=50).collect();
        for _ in 0..100 {
            let serie = tirer(&ids, 20, &mut rng).unwrap();
            assert_eq!(serie.len(), 20);
            assert_eq!(serie.iter().collect::<HashSet<_>>().len(), 20);
            assert!(serie.iter().all(|id| ids.contains(id)));
        }
    }

    #[test]
    fn peut_tirer_toutes_les_questions() {
        let mut rng = StdRng::seed_from_u64(2);
        let mut serie = tirer(&[3, 1, 2], 3, &mut rng).unwrap();
        serie.sort();
        assert_eq!(serie, vec![1, 2, 3]);
    }

    #[test]
    fn refuse_plus_que_disponible() {
        let mut rng = StdRng::seed_from_u64(3);
        assert_eq!(
            tirer(&[1, 2, 2, 3], 4, &mut rng),
            Err(ErreurTirage::PasAssezDeQuestions {
                demandees: 4,
                disponibles: 3
            })
        );
    }

    #[test]
    fn refuse_zero_question() {
        let mut rng = StdRng::seed_from_u64(4);
        assert_eq!(tirer(&[1], 0, &mut rng), Err(ErreurTirage::NombreNul));
    }

    #[test]
    fn toutes_les_questions_peuvent_sortir() {
        let mut rng = StdRng::seed_from_u64(5);
        let ids: Vec<i64> = (1..=10).collect();
        let mut vues = HashSet::new();
        for _ in 0..200 {
            vues.extend(tirer(&ids, 2, &mut rng).unwrap());
        }
        assert_eq!(vues.len(), 10);
    }

    #[test]
    fn verifie_la_tranche() {
        let critere = CritereSerie {
            domaine_id: 1,
            niveau_min: 3,
            niveau_max: 1,
            nombre: 5,
            type_question: None,
        };
        assert_eq!(
            critere.verifier(),
            Err(ErreurTirage::TrancheInvalide { min: 3, max: 1 })
        );
    }
}
