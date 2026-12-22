//! Les clés de l'organisation.
//!
//! Le Concepteur détient l'[`Identite`] complète : clé de signature, clé de distribution et
//! clé privée de lecture des résultats d'examen. Le logiciel Candidat ne reçoit que
//! [`ClesCandidat`] : de quoi vérifier la signature et ouvrir les paquets, sans pouvoir en
//! fabriquer ni lire les résultats d'examen.

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use ed25519_dalek::{SigningKey, VerifyingKey};
use rand_core::{OsRng, RngCore};
use x25519_dalek::{PublicKey, StaticSecret};
use zeroize::{Zeroize, Zeroizing};

use crate::ErreurPaquet;

const PREFIXE_IDENTITE: &str = "qcm-identite-1:";
const PREFIXE_CANDIDAT: &str = "qcm-candidat-1:";

/// Clés secrètes du Concepteur. À ne jamais transmettre.
pub struct Identite {
    pub(crate) signature: SigningKey,
    pub(crate) distribution: Zeroizing<[u8; 32]>,
    pub(crate) resultats: StaticSecret,
}

/// Ce qu'embarque le logiciel Candidat.
#[derive(Clone, PartialEq, Eq)]
pub struct ClesCandidat {
    pub(crate) verification: [u8; 32],
    pub(crate) distribution: Zeroizing<[u8; 32]>,
}

impl std::fmt::Debug for ClesCandidat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Jamais la clé de distribution dans un journal.
        f.debug_struct("ClesCandidat")
            .field("verification", &self.verification)
            .finish_non_exhaustive()
    }
}

impl Identite {
    /// Tire au hasard une nouvelle identité.
    pub fn generer() -> Self {
        let mut distribution = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(distribution.as_mut());
        Identite {
            signature: SigningKey::generate(&mut OsRng),
            distribution,
            resultats: StaticSecret::random_from_rng(OsRng),
        }
    }

    /// Texte à conserver dans la base du Concepteur.
    pub fn vers_texte(&self) -> Zeroizing<String> {
        let mut octets = Zeroizing::new([0u8; 96]);
        octets[..32].copy_from_slice(self.signature.as_bytes());
        octets[32..64].copy_from_slice(self.distribution.as_ref());
        octets[64..].copy_from_slice(self.resultats.as_bytes());
        Zeroizing::new(format!(
            "{PREFIXE_IDENTITE}{}",
            STANDARD.encode(octets.as_ref())
        ))
    }

    pub fn depuis_texte(texte: &str) -> Result<Self, ErreurPaquet> {
        let octets = decoder(texte, PREFIXE_IDENTITE, 96)?;
        let mut signature = [0u8; 32];
        let mut distribution = Zeroizing::new([0u8; 32]);
        let mut resultats = [0u8; 32];
        signature.copy_from_slice(&octets[..32]);
        distribution.copy_from_slice(&octets[32..64]);
        resultats.copy_from_slice(&octets[64..]);
        let identite = Identite {
            signature: SigningKey::from_bytes(&signature),
            distribution,
            resultats: StaticSecret::from(resultats),
        };
        signature.zeroize();
        resultats.zeroize();
        Ok(identite)
    }

    /// Les clés à fournir au logiciel Candidat de cette organisation.
    pub fn cles_candidat(&self) -> ClesCandidat {
        ClesCandidat {
            verification: self.signature.verifying_key().to_bytes(),
            distribution: self.distribution.clone(),
        }
    }

    /// Clé publique sur laquelle le Candidat chiffre les résultats d'examen.
    pub fn cle_publique_resultats(&self) -> [u8; 32] {
        PublicKey::from(&self.resultats).to_bytes()
    }

    /// Empreinte courte de la clé de signature, pour l'afficher et la comparer à l'œil.
    pub fn empreinte(&self) -> String {
        self.cles_candidat().empreinte()
    }
}

impl ClesCandidat {
    pub fn vers_texte(&self) -> Zeroizing<String> {
        let mut octets = Zeroizing::new([0u8; 64]);
        octets[..32].copy_from_slice(&self.verification);
        octets[32..].copy_from_slice(self.distribution.as_ref());
        Zeroizing::new(format!(
            "{PREFIXE_CANDIDAT}{}",
            STANDARD.encode(octets.as_ref())
        ))
    }

    pub fn depuis_texte(texte: &str) -> Result<Self, ErreurPaquet> {
        let octets = decoder(texte, PREFIXE_CANDIDAT, 64)?;
        let mut verification = [0u8; 32];
        let mut distribution = Zeroizing::new([0u8; 32]);
        verification.copy_from_slice(&octets[..32]);
        distribution.copy_from_slice(&octets[32..]);
        VerifyingKey::from_bytes(&verification).map_err(|_| ErreurPaquet::CleInvalide)?;
        Ok(ClesCandidat {
            verification,
            distribution,
        })
    }

    /// Les 64 octets bruts (vérification puis distribution), pour les intégrer au logiciel
    /// Candidat lors de sa fabrication.
    pub fn vers_octets(&self) -> Zeroizing<[u8; 64]> {
        let mut octets = Zeroizing::new([0u8; 64]);
        octets[..32].copy_from_slice(&self.verification);
        octets[32..].copy_from_slice(self.distribution.as_ref());
        octets
    }

    pub fn depuis_octets(octets: &[u8; 64]) -> Result<Self, ErreurPaquet> {
        let mut verification = [0u8; 32];
        let mut distribution = Zeroizing::new([0u8; 32]);
        verification.copy_from_slice(&octets[..32]);
        distribution.copy_from_slice(&octets[32..]);
        VerifyingKey::from_bytes(&verification).map_err(|_| ErreurPaquet::CleInvalide)?;
        Ok(ClesCandidat {
            verification,
            distribution,
        })
    }

    pub(crate) fn cle_verification(&self) -> Result<VerifyingKey, ErreurPaquet> {
        VerifyingKey::from_bytes(&self.verification).map_err(|_| ErreurPaquet::CleInvalide)
    }

    /// Empreinte courte de la clé de vérification, par exemple « 3F2A-91C0-7B44-E812 ».
    pub fn empreinte(&self) -> String {
        use sha2::{Digest, Sha256};
        let h = Sha256::digest(self.verification);
        h[..8]
            .chunks(2)
            .map(|c| format!("{:02X}{:02X}", c[0], c[1]))
            .collect::<Vec<_>>()
            .join("-")
    }
}

fn decoder(
    texte: &str,
    prefixe: &str,
    longueur: usize,
) -> Result<Zeroizing<Vec<u8>>, ErreurPaquet> {
    let corps = texte
        .trim()
        .strip_prefix(prefixe)
        .ok_or(ErreurPaquet::CleInvalide)?;
    let octets = Zeroizing::new(
        STANDARD
            .decode(corps.as_bytes())
            .map_err(|_| ErreurPaquet::CleInvalide)?,
    );
    if octets.len() != longueur {
        return Err(ErreurPaquet::CleInvalide);
    }
    Ok(octets)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn l_identite_fait_l_aller_retour() {
        let a = Identite::generer();
        let b = Identite::depuis_texte(&a.vers_texte()).unwrap();
        assert_eq!(a.cles_candidat(), b.cles_candidat());
        assert_eq!(a.cle_publique_resultats(), b.cle_publique_resultats());
    }

    #[test]
    fn les_cles_candidat_font_l_aller_retour() {
        let cles = Identite::generer().cles_candidat();
        assert_eq!(
            ClesCandidat::depuis_texte(&cles.vers_texte()).unwrap(),
            cles
        );
    }

    #[test]
    fn octets_bruts() {
        let cles = Identite::generer().cles_candidat();
        assert_eq!(
            ClesCandidat::depuis_octets(&cles.vers_octets()).unwrap(),
            cles
        );
    }

    #[test]
    fn un_texte_invalide_est_refuse() {
        assert!(Identite::depuis_texte("n'importe quoi").is_err());
        assert!(ClesCandidat::depuis_texte("qcm-candidat-1:AAAA").is_err());
        // Une identité n'est pas acceptée comme clés candidat, et inversement.
        let id = Identite::generer();
        assert!(ClesCandidat::depuis_texte(&id.vers_texte()).is_err());
        assert!(Identite::depuis_texte(&id.cles_candidat().vers_texte()).is_err());
    }

    #[test]
    fn empreinte_lisible() {
        let e = Identite::generer().empreinte();
        assert_eq!(e.len(), 19);
        assert_eq!(e.matches('-').count(), 3);
    }

    #[test]
    fn deux_identites_sont_differentes() {
        assert_ne!(
            Identite::generer().cles_candidat(),
            Identite::generer().cles_candidat()
        );
    }
}
