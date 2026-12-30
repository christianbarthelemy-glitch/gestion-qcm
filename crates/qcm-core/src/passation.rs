//! Déroulement d'une série : le candidat répond, le cœur corrige.
//!
//! Les bonnes réponses restent dans la [`Passation`] : l'interface ne reçoit que les
//! questions sans leur correction ([`QuestionCandidat`]), puis, selon les réglages,
//! « juste » ou « faux » et éventuellement le corrigé.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use crate::media::Media;
use crate::modele::{Image, Question, TypeQuestion};
use crate::score::{est_juste, Score};

/// Moment où le candidat découvre s'il a juste.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModeCorrection {
    /// Après chaque réponse, qui ne peut plus être modifiée ensuite.
    Immediate,
    /// Seulement après la remise de la série ; les réponses restent modifiables jusque-là.
    AlaFin,
}

/// Réglages d'une série, décidés par le Concepteur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reglages {
    pub mode: ModeCorrection,
    /// Durée maximale de la série ; `None` : pas de chronomètre.
    pub duree: Option<Duration>,
    /// Montrer les bonnes réponses et l'explication (sinon seulement juste ou faux).
    pub afficher_corrige: bool,
}

/// Une proposition telle que la voit le candidat : sans l'indication « correcte ».
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropositionCandidat {
    pub id: i64,
    pub texte: String,
    pub images: Vec<Image>,
    pub medias: Vec<Media>,
}

/// Une question telle que la voit le candidat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionCandidat {
    pub enonce: String,
    pub type_question: TypeQuestion,
    pub images: Vec<Image>,
    pub medias: Vec<Media>,
    pub propositions: Vec<PropositionCandidat>,
}

/// Correction d'une question, donnée au candidat selon les réglages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correction {
    pub juste: bool,
    /// Bonnes réponses et explication : présentes seulement si `afficher_corrige`.
    pub bonnes_reponses: Option<Vec<i64>>,
    pub explication: Option<String>,
}

/// Résultat final de la série.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bilan {
    pub score: Score,
    /// Une correction par question, dans l'ordre de la série ; `None` si non répondue
    /// (une question sans réponse compte comme fausse).
    pub corrections: Vec<(Option<Vec<i64>>, Correction)>,
    pub temps_ecoule: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ErreurPassation {
    #[error("la question n° {0} n'existe pas dans cette série")]
    QuestionInconnue(usize),
    #[error("une des propositions choisies n'appartient pas à la question")]
    PropositionInconnue,
    #[error("cette question n'accepte qu'une seule réponse")]
    UneSeuleReponse,
    #[error("aucune proposition n'a été choisie")]
    AucunChoix,
    #[error("cette question a déjà été corrigée ; sa réponse ne peut plus changer")]
    DejaCorrigee,
    #[error("le temps imparti est écoulé")]
    TempsEcoule,
    #[error("la série est terminée")]
    Terminee,
}

pub struct Passation {
    questions: Vec<Question>,
    reponses: Vec<Option<Vec<i64>>>,
    reglages: Reglages,
    debut: Instant,
    terminee: bool,
}

impl Passation {
    /// Commence une série avec des questions lues depuis la base (identifiants présents).
    pub fn commencer(questions: Vec<Question>, reglages: Reglages, maintenant: Instant) -> Self {
        let n = questions.len();
        Passation {
            questions,
            reponses: vec![None; n],
            reglages,
            debut: maintenant,
            terminee: false,
        }
    }

    pub fn reglages(&self) -> Reglages {
        self.reglages
    }

    pub fn nombre(&self) -> usize {
        self.questions.len()
    }

    pub fn est_terminee(&self) -> bool {
        self.terminee
    }

    /// Les questions sans leurs corrections, dans l'ordre de la série.
    pub fn questions_candidat(&self) -> Vec<QuestionCandidat> {
        self.questions
            .iter()
            .map(|q| QuestionCandidat {
                enonce: q.enonce.clone(),
                type_question: q.type_question,
                images: q.images.clone(),
                medias: q.medias.clone(),
                propositions: q
                    .reponses
                    .iter()
                    .map(|r| PropositionCandidat {
                        id: r.id.unwrap_or_default(),
                        texte: r.texte.clone(),
                        images: r.images.clone(),
                        medias: r.medias.clone(),
                    })
                    .collect(),
            })
            .collect()
    }

    /// Temps restant ; `None` sans chronomètre.
    pub fn temps_restant(&self, maintenant: Instant) -> Option<Duration> {
        self.reglages
            .duree
            .map(|d| d.saturating_sub(maintenant.saturating_duration_since(self.debut)))
    }

    fn temps_depasse(&self, maintenant: Instant) -> bool {
        self.temps_restant(maintenant) == Some(Duration::ZERO)
    }

    /// Enregistre la réponse du candidat à la question `index` (à partir de 0).
    ///
    /// En mode « correction immédiate », renvoie la correction et verrouille la réponse.
    pub fn repondre(
        &mut self,
        index: usize,
        choix: &[i64],
        maintenant: Instant,
    ) -> Result<Option<Correction>, ErreurPassation> {
        if self.terminee {
            return Err(ErreurPassation::Terminee);
        }
        if self.temps_depasse(maintenant) {
            return Err(ErreurPassation::TempsEcoule);
        }
        let question = self
            .questions
            .get(index)
            .ok_or(ErreurPassation::QuestionInconnue(index + 1))?;
        let choix: BTreeSet<i64> = choix.iter().copied().collect();
        if choix.is_empty() {
            return Err(ErreurPassation::AucunChoix);
        }
        if question.type_question == TypeQuestion::Unique && choix.len() > 1 {
            return Err(ErreurPassation::UneSeuleReponse);
        }
        if !choix
            .iter()
            .all(|c| question.reponses.iter().any(|r| r.id == Some(*c)))
        {
            return Err(ErreurPassation::PropositionInconnue);
        }
        if self.reglages.mode == ModeCorrection::Immediate && self.reponses[index].is_some() {
            return Err(ErreurPassation::DejaCorrigee);
        }
        let choix: Vec<i64> = choix.into_iter().collect();
        let correction =
            (self.reglages.mode == ModeCorrection::Immediate).then(|| self.corriger(index, &choix));
        self.reponses[index] = Some(choix);
        Ok(correction)
    }

    /// Retire la réponse donnée à la question `index` (mode « résultat à la fin » seulement).
    pub fn effacer(&mut self, index: usize, maintenant: Instant) -> Result<(), ErreurPassation> {
        if self.terminee {
            return Err(ErreurPassation::Terminee);
        }
        if self.temps_depasse(maintenant) {
            return Err(ErreurPassation::TempsEcoule);
        }
        if index >= self.reponses.len() {
            return Err(ErreurPassation::QuestionInconnue(index + 1));
        }
        if self.reglages.mode == ModeCorrection::Immediate && self.reponses[index].is_some() {
            return Err(ErreurPassation::DejaCorrigee);
        }
        self.reponses[index] = None;
        Ok(())
    }

    fn corriger(&self, index: usize, choix: &[i64]) -> Correction {
        let question = &self.questions[index];
        let afficher = self.reglages.afficher_corrige;
        Correction {
            juste: est_juste(question, choix),
            bonnes_reponses: afficher.then(|| question.bonnes_reponses()),
            explication: if afficher {
                question.explication.clone()
            } else {
                None
            },
        }
    }

    /// Termine la série (remise par le candidat ou fin du temps) et renvoie le bilan.
    pub fn terminer(&mut self, maintenant: Instant) -> Bilan {
        self.terminee = true;
        let corrections: Vec<_> = (0..self.questions.len())
            .map(|i| {
                let choix = self.reponses[i].clone();
                let correction = self.corriger(i, choix.as_deref().unwrap_or(&[]));
                (choix, correction)
            })
            .collect();
        let justes = corrections.iter().filter(|(_, c)| c.juste).count();
        Bilan {
            score: Score {
                justes,
                total: self.questions.len(),
            },
            corrections,
            temps_ecoule: self.temps_depasse(maintenant),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::modele::Reponse;

    /// Question n° `n` : propositions d'identifiants 10n, 10n+1, 10n+2 ; bonne(s) selon `bonnes`.
    fn question(n: i64, type_question: TypeQuestion, bonnes: &[usize]) -> Question {
        let reponses = (0..3)
            .map(|i| Reponse {
                id: Some(10 * n + i as i64),
                ..Reponse::texte(format!("P{i}"), bonnes.contains(&i))
            })
            .collect();
        let mut q = Question::nouvelle(1, 1, type_question, format!("Q{n}"), reponses);
        q.id = Some(n);
        q.explication = Some(format!("Explication {n}"));
        q
    }

    fn serie(
        mode: ModeCorrection,
        afficher_corrige: bool,
        duree: Option<u64>,
    ) -> (Passation, Instant) {
        let t0 = Instant::now();
        let p = Passation::commencer(
            vec![
                question(1, TypeQuestion::Unique, &[1]),
                question(2, TypeQuestion::Multiple, &[0, 2]),
                question(3, TypeQuestion::Unique, &[0]),
            ],
            Reglages {
                mode,
                duree: duree.map(Duration::from_secs),
                afficher_corrige,
            },
            t0,
        );
        (p, t0)
    }

    #[test]
    fn le_candidat_ne_voit_pas_les_bonnes_reponses() {
        let (p, _) = serie(ModeCorrection::AlaFin, false, None);
        let vues = p.questions_candidat();
        assert_eq!(vues.len(), 3);
        assert_eq!(
            vues[1]
                .propositions
                .iter()
                .map(|x| x.id)
                .collect::<Vec<_>>(),
            [20, 21, 22]
        );
        // QuestionCandidat n'a aucun champ de correction : rien à vérifier de plus à l'exécution.
    }

    #[test]
    fn correction_immediate_juste_ou_faux_seulement() {
        let (mut p, t0) = serie(ModeCorrection::Immediate, false, None);
        let c = p.repondre(0, &[11], t0).unwrap().unwrap();
        assert_eq!(
            c,
            Correction {
                juste: true,
                bonnes_reponses: None,
                explication: None
            }
        );
        let c = p.repondre(1, &[20], t0).unwrap().unwrap();
        assert!(!c.juste);
        assert_eq!(
            p.repondre(1, &[20, 22], t0),
            Err(ErreurPassation::DejaCorrigee)
        );
    }

    #[test]
    fn correction_immediate_avec_corrige() {
        let (mut p, t0) = serie(ModeCorrection::Immediate, true, None);
        let c = p.repondre(1, &[20], t0).unwrap().unwrap();
        assert_eq!(c.bonnes_reponses, Some(vec![20, 22]));
        assert_eq!(c.explication.as_deref(), Some("Explication 2"));
    }

    #[test]
    fn resultat_a_la_fin_reponses_modifiables() {
        let (mut p, t0) = serie(ModeCorrection::AlaFin, false, None);
        assert_eq!(p.repondre(0, &[10], t0), Ok(None));
        assert_eq!(
            p.repondre(0, &[11], t0),
            Ok(None),
            "réponse modifiée avant la remise"
        );
        assert_eq!(p.repondre(1, &[22, 20], t0), Ok(None));
        let bilan = p.terminer(t0);
        assert_eq!(
            bilan.score,
            Score {
                justes: 2,
                total: 3
            }
        );
        assert_eq!(bilan.corrections[2].0, None, "question 3 sans réponse");
        assert!(!bilan.corrections[2].1.juste);
        assert_eq!(bilan.corrections[0].1.bonnes_reponses, None);
        assert_eq!(p.repondre(2, &[30], t0), Err(ErreurPassation::Terminee));
    }

    #[test]
    fn effacer_une_reponse_avant_la_remise() {
        let (mut p, t0) = serie(ModeCorrection::AlaFin, false, None);
        p.repondre(0, &[11], t0).unwrap();
        p.effacer(0, t0).unwrap();
        assert_eq!(p.terminer(t0).corrections[0].0, None);

        let (mut p, t0) = serie(ModeCorrection::Immediate, false, None);
        p.repondre(0, &[11], t0).unwrap();
        assert_eq!(p.effacer(0, t0), Err(ErreurPassation::DejaCorrigee));
    }

    #[test]
    fn choix_invalides_refuses() {
        let (mut p, t0) = serie(ModeCorrection::AlaFin, false, None);
        assert_eq!(
            p.repondre(0, &[10, 11], t0),
            Err(ErreurPassation::UneSeuleReponse)
        );
        assert_eq!(
            p.repondre(0, &[20], t0),
            Err(ErreurPassation::PropositionInconnue)
        );
        assert_eq!(p.repondre(0, &[], t0), Err(ErreurPassation::AucunChoix));
        assert_eq!(
            p.repondre(5, &[10], t0),
            Err(ErreurPassation::QuestionInconnue(6))
        );
    }

    #[test]
    fn chronometre() {
        let (mut p, t0) = serie(ModeCorrection::AlaFin, false, Some(60));
        assert_eq!(
            p.temps_restant(t0 + Duration::from_secs(45)),
            Some(Duration::from_secs(15))
        );
        assert!(p.repondre(0, &[11], t0 + Duration::from_secs(59)).is_ok());
        assert_eq!(
            p.repondre(1, &[20], t0 + Duration::from_secs(61)),
            Err(ErreurPassation::TempsEcoule)
        );
        let bilan = p.terminer(t0 + Duration::from_secs(61));
        assert!(bilan.temps_ecoule);
        assert_eq!(bilan.score.justes, 1);
    }

    #[test]
    fn sans_chronometre() {
        let (p, t0) = serie(ModeCorrection::AlaFin, false, None);
        assert_eq!(p.temps_restant(t0 + Duration::from_secs(10_000)), None);
    }
}
