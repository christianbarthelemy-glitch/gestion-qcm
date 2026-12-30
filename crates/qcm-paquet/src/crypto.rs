//! Primitives : dérivation du mot de passe (Argon2id), sous-clés (HKDF-SHA256),
//! chiffrement authentifié (AES-256-GCM), sceau d'intégrité (HMAC-SHA256).

use aes_gcm::aead::{Aead, AeadCore, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use hkdf::Hkdf;
use hmac::{Hmac, Mac};
use rand_core::OsRng;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::Zeroizing;

use crate::ErreurPaquet;

/// Un bloc chiffré et authentifié.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Chiffre {
    pub nonce: [u8; 12],
    pub donnees: Vec<u8>,
}

/// Octets ajoutés par le chiffrement : l'étiquette d'authentification.
pub(crate) const SURPLUS: usize = 16;

pub(crate) fn nouveau_nonce() -> [u8; 12] {
    Aes256Gcm::generate_nonce(&mut OsRng).into()
}

pub(crate) fn chiffrer(cle: &[u8; 32], aad: &[u8], clair: &[u8]) -> Chiffre {
    chiffrer_avec_nonce(cle, nouveau_nonce(), aad, clair)
}

/// `nonce` vient de [`nouveau_nonce`] et ne sert qu'une fois.
pub(crate) fn chiffrer_avec_nonce(
    cle: &[u8; 32],
    nonce: [u8; 12],
    aad: &[u8],
    clair: &[u8],
) -> Chiffre {
    let algo = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(cle));
    let donnees = algo
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: clair, aad })
        .expect("le chiffrement AES-GCM ne peut échouer qu'au-delà de 64 Go");
    Chiffre { nonce, donnees }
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

/// Coût de la dérivation du mot de passe : mémoire en Kio et nombre de passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Cout {
    pub memoire_kio: u32,
    pub passes: u32,
}

/// Environ une demi-seconde sur un PC ordinaire : rend très lent l'essai de mots de passe
/// au hasard.
#[cfg(not(test))]
pub(crate) const COUT: Cout = Cout {
    memoire_kio: 64 * 1024,
    passes: 3,
};
#[cfg(test)]
pub(crate) const COUT: Cout = Cout {
    memoire_kio: 256,
    passes: 1,
};

/// Clé maîtresse tirée du mot de passe et du sel du paquet (Argon2id).
pub(crate) fn cle_du_mot_de_passe(
    mot_de_passe: &str,
    sel: &[u8; 16],
    cout: Cout,
) -> Result<Zeroizing<[u8; 32]>, ErreurPaquet> {
    let parametres = argon2::Params::new(cout.memoire_kio, cout.passes, 1, Some(32))
        .map_err(|_| ErreurPaquet::Illisible)?;
    let argon = argon2::Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        parametres,
    );
    let mut cle = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(mot_de_passe.as_bytes(), sel, cle.as_mut())
        .map_err(|_| ErreurPaquet::Illisible)?;
    Ok(cle)
}

pub(crate) fn sceau(cle: &[u8; 32], donnees: &[u8]) -> [u8; 32] {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(cle).expect("toute longueur de clé convient");
    mac.update(donnees);
    mac.finalize().into_bytes().into()
}

pub(crate) fn verifier_sceau(cle: &[u8; 32], donnees: &[u8], attendu: &[u8; 32]) -> bool {
    let mut mac =
        <Hmac<Sha256> as Mac>::new_from_slice(cle).expect("toute longueur de clé convient");
    mac.update(donnees);
    mac.verify_slice(attendu).is_ok()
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
    fn mot_de_passe() {
        let sel = [3u8; 16];
        let a = cle_du_mot_de_passe("Été 2026 !", &sel, COUT).unwrap();
        assert_eq!(a, cle_du_mot_de_passe("Été 2026 !", &sel, COUT).unwrap());
        assert_ne!(a, cle_du_mot_de_passe("ete 2026 !", &sel, COUT).unwrap());
        assert_ne!(
            a,
            cle_du_mot_de_passe("Été 2026 !", &[4u8; 16], COUT).unwrap()
        );
    }

    #[test]
    fn sceau_hmac() {
        let s = sceau(&[1u8; 32], b"contenu");
        assert!(verifier_sceau(&[1u8; 32], b"contenu", &s));
        assert!(!verifier_sceau(&[1u8; 32], b"contenX", &s));
        assert!(!verifier_sceau(&[2u8; 32], b"contenu", &s));
    }
}
