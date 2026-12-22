//! Primitives : AES-256-GCM, dérivation HKDF-SHA256, résultats scellés (X25519).

use aes_gcm::aead::{Aead, AeadCore, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use hkdf::Hkdf;
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use x25519_dalek::{EphemeralSecret, PublicKey};
use zeroize::Zeroizing;

use crate::cles::Identite;
use crate::ErreurPaquet;

/// Un bloc chiffré et authentifié.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Chiffre {
    pub nonce: [u8; 12],
    pub donnees: Vec<u8>,
}

pub(crate) fn chiffrer(cle: &[u8; 32], aad: &[u8], clair: &[u8]) -> Chiffre {
    let algo = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(cle));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let donnees = algo
        .encrypt(&nonce, Payload { msg: clair, aad })
        .expect("le chiffrement AES-GCM ne peut échouer qu'au-delà de 64 Go");
    Chiffre {
        nonce: nonce.into(),
        donnees,
    }
}

/// Déchiffre et vérifie l'intégrité ; toute modification est refusée.
pub(crate) fn dechiffrer(
    cle: &[u8; 32],
    aad: &[u8],
    chiffre: &Chiffre,
) -> Result<Zeroizing<Vec<u8>>, ErreurPaquet> {
    let algo = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(cle));
    algo.decrypt(
        Nonce::from_slice(&chiffre.nonce),
        Payload {
            msg: &chiffre.donnees,
            aad,
        },
    )
    .map(Zeroizing::new)
    .map_err(|_| ErreurPaquet::Altere)
}

/// Sous-clé de 32 octets dérivée de `maitre` pour un usage donné.
pub(crate) fn deriver(maitre: &[u8], sel: &[u8], usage: &str) -> Zeroizing<[u8; 32]> {
    let mut cle = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(sel), maitre)
        .expand(usage.as_bytes(), cle.as_mut())
        .expect("32 octets est une longueur valide pour HKDF-SHA256");
    cle
}

#[derive(Serialize, Deserialize)]
struct Scelle {
    ephemere: [u8; 32],
    chiffre: Chiffre,
}

const USAGE_RESULTATS: &str = "qcm resultats v1";

/// Chiffre `donnees` pour le seul détenteur de la clé privée correspondant à `destinataire`.
///
/// Le logiciel Candidat peut écrire des résultats d'examen, mais pas les relire.
pub fn sceller(destinataire: &[u8; 32], donnees: &[u8]) -> Vec<u8> {
    let ephemere = EphemeralSecret::random_from_rng(OsRng);
    let publique = PublicKey::from(&ephemere);
    let partage = ephemere.diffie_hellman(&PublicKey::from(*destinataire));
    let sel = [publique.as_bytes().as_slice(), destinataire.as_slice()].concat();
    let cle = deriver(partage.as_bytes(), &sel, USAGE_RESULTATS);
    let scelle = Scelle {
        ephemere: publique.to_bytes(),
        chiffre: chiffrer(&cle, &sel, donnees),
    };
    postcard::to_stdvec(&scelle).expect("sérialisation en mémoire")
}

impl Identite {
    /// Ouvre des résultats scellés par un logiciel Candidat.
    pub fn desceller(&self, scelle: &[u8]) -> Result<Zeroizing<Vec<u8>>, ErreurPaquet> {
        let scelle: Scelle = postcard::from_bytes(scelle).map_err(|_| ErreurPaquet::Illisible)?;
        let destinataire = self.cle_publique_resultats();
        let partage = self
            .resultats
            .diffie_hellman(&PublicKey::from(scelle.ephemere));
        let sel = [scelle.ephemere.as_slice(), destinataire.as_slice()].concat();
        let cle = deriver(partage.as_bytes(), &sel, USAGE_RESULTATS);
        dechiffrer(&cle, &sel, &scelle.chiffre)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chiffrement_authentifie() {
        let cle = [7u8; 32];
        let c = chiffrer(&cle, b"contexte", b"secret");
        assert_eq!(
            dechiffrer(&cle, b"contexte", &c).unwrap().as_slice(),
            b"secret"
        );
        assert!(
            dechiffrer(&cle, b"autre", &c).is_err(),
            "contexte différent"
        );
        assert!(
            dechiffrer(&[8u8; 32], b"contexte", &c).is_err(),
            "mauvaise clé"
        );
        let mut altere = c.clone();
        altere.donnees[0] ^= 1;
        assert!(
            dechiffrer(&cle, b"contexte", &altere).is_err(),
            "octet modifié"
        );
    }

    #[test]
    fn deux_chiffrements_du_meme_texte_different() {
        let cle = [1u8; 32];
        assert_ne!(chiffrer(&cle, b"", b"x"), chiffrer(&cle, b"", b"x"));
    }

    #[test]
    fn seul_le_concepteur_ouvre_les_resultats_scelles() {
        let concepteur = Identite::generer();
        let scelle = sceller(&concepteur.cle_publique_resultats(), b"Dupont : 14/20");
        assert_eq!(
            concepteur.desceller(&scelle).unwrap().as_slice(),
            b"Dupont : 14/20"
        );
        assert!(Identite::generer().desceller(&scelle).is_err());
    }
}
