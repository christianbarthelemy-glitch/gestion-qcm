//! Copies d'examen : écrites par le logiciel Candidat, lisibles par le seul Concepteur.

use serde::{Deserialize, Serialize};

use crate::crypto::{chiffrer, dechiffrer, deriver, Chiffre};
use crate::{CleSecrete, Corrige, ErreurPaquet, PaquetOuvert, USAGE_COPIES};

const MAGIQUE_COPIE: &[u8; 4] = b"QCMR";

/// Réponse du candidat à une question de la série.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReponseCopie {
    /// Rang de la question dans le paquet.
    pub rang: u32,
    /// Propositions cochées ; `None` : pas de réponse.
    pub choix: Option<Vec<i64>>,
}

/// Ce que le candidat a rendu à la fin d'un examen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Copie {
    pub id_paquet: [u8; 16],
    pub version: u32,
    pub nom: String,
    pub prenom: String,
    /// Date et heure de la remise, au format « AAAA-MM-JJ HH:MM:SS ».
    pub remise_le: String,
    pub domaine: String,
    pub niveau_min: u32,
    pub niveau_max: u32,
    pub duree_secondes: u64,
    pub temps_ecoule: bool,
    pub reponses: Vec<ReponseCopie>,
}

#[derive(Serialize, Deserialize)]
struct CopieChiffree {
    id_paquet: [u8; 16],
    chiffre: Chiffre,
}

fn cle_copies(cle: &CleSecrete, id_paquet: &[u8; 16]) -> zeroize::Zeroizing<[u8; 32]> {
    deriver(cle.octets(), id_paquet, USAGE_COPIES)
}

impl Copie {
    /// Chiffre la copie avec la clé du paquet : seul le Concepteur qui l'a produit (ou qui
    /// connaît son mot de passe) peut la lire.
    pub fn sceller(&self, paquet: &PaquetOuvert) -> Vec<u8> {
        let clair =
            zeroize::Zeroizing::new(postcard::to_stdvec(self).expect("sérialisation en mémoire"));
        let id_paquet = paquet.id();
        let chiffre = chiffrer(&cle_copies(paquet.cle(), &id_paquet), &id_paquet, &clair);
        let mut fichier = MAGIQUE_COPIE.to_vec();
        fichier.extend(
            postcard::to_stdvec(&CopieChiffree { id_paquet, chiffre })
                .expect("sérialisation en mémoire"),
        );
        fichier
    }

    /// Identifiant du paquet dont provient une copie, lisible sans clé, pour retrouver le
    /// corrigé correspondant.
    pub fn paquet_de(fichier: &[u8]) -> Result<[u8; 16], ErreurPaquet> {
        Ok(lire(fichier)?.id_paquet)
    }

    /// Ouvre une copie d'examen avec le corrigé de son paquet.
    pub fn ouvrir(fichier: &[u8], corrige: &Corrige) -> Result<Copie, ErreurPaquet> {
        let enveloppe = lire(fichier)?;
        if enveloppe.id_paquet != corrige.id_paquet {
            return Err(ErreurPaquet::CorrigeIncorrect);
        }
        let cle = cle_copies(&corrige.cle_secrete(), &enveloppe.id_paquet);
        let clair = zeroize::Zeroizing::new(
            dechiffrer(&cle, &enveloppe.id_paquet, &enveloppe.chiffre)
                .map_err(|_| ErreurPaquet::CopieEtrangere)?,
        );
        let copie: Copie = postcard::from_bytes(&clair).map_err(|_| ErreurPaquet::Illisible)?;
        if copie.id_paquet != enveloppe.id_paquet {
            return Err(ErreurPaquet::Altere);
        }
        Ok(copie)
    }
}

fn lire(fichier: &[u8]) -> Result<CopieChiffree, ErreurPaquet> {
    let corps = fichier
        .strip_prefix(MAGIQUE_COPIE.as_slice())
        .ok_or(ErreurPaquet::PasUneCopie)?;
    postcard::from_bytes(corps).map_err(|_| ErreurPaquet::PasUneCopie)
}

/// Résultat d'une copie corrigée : score « tout ou rien » et détail par question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultatCorrige {
    pub justes: usize,
    pub total: usize,
    /// Pour chaque question de la série : identifiant dans la base du Concepteur et justesse.
    pub details: Vec<(i64, bool)>,
}

/// Corrige une copie avec le corrigé du paquet dont elle provient.
pub fn corriger(copie: &Copie, corrige: &Corrige) -> Result<ResultatCorrige, ErreurPaquet> {
    if copie.id_paquet != corrige.id_paquet {
        return Err(ErreurPaquet::CorrigeIncorrect);
    }
    let mut details = Vec::with_capacity(copie.reponses.len());
    for r in &copie.reponses {
        let (id, bonnes) = corrige
            .questions
            .get(r.rang as usize)
            .ok_or(ErreurPaquet::QuestionInconnue(r.rang as usize + 1))?;
        let juste = r.choix.as_ref().is_some_and(|choix| {
            let mut c = choix.clone();
            c.sort_unstable();
            c.dedup();
            let mut b = bonnes.clone();
            b.sort_unstable();
            c == b
        });
        details.push((*id, juste));
    }
    Ok(ResultatCorrige {
        justes: details.iter().filter(|(_, j)| *j).count(),
        total: details.len(),
        details,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{domaines, options, questions, MDP};
    use crate::{exporter, TypePaquet};

    #[test]
    fn une_copie_d_examen_fait_l_aller_retour_et_se_corrige() {
        let export =
            exporter(&questions(), &domaines(), &options(TypePaquet::Examen), MDP).unwrap();
        let paquet = PaquetOuvert::ouvrir(&export.fichier, MDP).unwrap();
        let bonnes_q0 = export.corrige.questions[0].1.clone();
        let copie = Copie {
            id_paquet: paquet.id(),
            version: paquet.version(),
            nom: "Dupont".into(),
            prenom: "Léa".into(),
            remise_le: "2026-12-22 10:00:00".into(),
            domaine: "Réseaux".into(),
            niveau_min: 1,
            niveau_max: 3,
            duree_secondes: 600,
            temps_ecoule: false,
            reponses: vec![
                ReponseCopie {
                    rang: 0,
                    choix: Some(bonnes_q0.into_iter().rev().collect()),
                },
                ReponseCopie {
                    rang: 1,
                    choix: Some(vec![0]),
                },
                ReponseCopie {
                    rang: 2,
                    choix: None,
                },
            ],
        };
        let fichier = copie.sceller(&paquet);
        assert!(
            !fichier.windows(6).any(|w| w == b"Dupont"),
            "la copie est chiffrée"
        );

        assert_eq!(Copie::paquet_de(&fichier).unwrap(), paquet.id());
        let lue = Copie::ouvrir(&fichier, &export.corrige).unwrap();
        assert_eq!(lue, copie);
        let resultat = corriger(&lue, &export.corrige).unwrap();
        assert_eq!(resultat.total, 3);
        assert!(resultat.details[0].1, "ordre des choix indifférent");
        assert!(!resultat.details[2].1, "sans réponse : faux");
        assert_eq!(resultat.details[0].0, 1);

        let mut faux = export.corrige.clone();
        faux.cle = [1u8; 32];
        assert_eq!(
            Copie::ouvrir(&fichier, &faux).err(),
            Some(ErreurPaquet::CopieEtrangere)
        );
        assert_eq!(
            Copie::ouvrir(b"bonjour", &export.corrige).err(),
            Some(ErreurPaquet::PasUneCopie)
        );
        let autre = exporter(&questions(), &domaines(), &options(TypePaquet::Examen), MDP)
            .unwrap()
            .corrige;
        assert_eq!(
            corriger(&lue, &autre).err(),
            Some(ErreurPaquet::CorrigeIncorrect)
        );
    }
}
