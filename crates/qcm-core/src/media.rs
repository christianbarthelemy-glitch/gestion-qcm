//! Sons et vidéos rattachés à une question ou à une proposition de réponse.

/// Formats acceptés, choisis parce que les lecteurs de Windows, Linux, Android et iOS les
/// connaissent (WebM et Ogg avec quelques réserves : voir [`avertissement`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormatMedia {
    Mp3,
    M4a,
    Wav,
    Ogg,
    WebmAudio,
    Mp4,
    Webm,
}

const FORMATS: [FormatMedia; 7] = [
    FormatMedia::Mp3,
    FormatMedia::M4a,
    FormatMedia::Wav,
    FormatMedia::Ogg,
    FormatMedia::WebmAudio,
    FormatMedia::Mp4,
    FormatMedia::Webm,
];

fn contient(donnees: &[u8], motif: &[u8]) -> bool {
    donnees.windows(motif.len()).any(|f| f == motif)
}

/// Contenu de la boîte `moov` d'un fichier MP4 : la description de ses pistes, sans les images
/// ni le son, où un motif pourrait apparaître par hasard.
fn description_mp4(donnees: &[u8]) -> &[u8] {
    let mut reste = donnees;
    while let (Some(taille), Some(genre)) = (reste.get(..4), reste.get(4..8)) {
        let taille = u32::from_be_bytes([taille[0], taille[1], taille[2], taille[3]]) as u64;
        let taille = match (taille, reste.get(8..16)) {
            // 0 : jusqu'à la fin du fichier ; 1 : la vraie taille suit, sur 64 bits.
            (0, _) => reste.len() as u64,
            (1, Some(t)) => u64::from_be_bytes(t.try_into().unwrap_or_default()),
            (t, _) => t,
        };
        let fin = usize::try_from(taille)
            .unwrap_or(usize::MAX)
            .min(reste.len());
        if genre == b"moov" {
            return &reste[..fin];
        }
        if fin < 8 {
            break;
        }
        reste = &reste[fin..];
    }
    &[]
}

/// Début d'un fichier WebM, où ses pistes sont décrites.
fn description_webm(donnees: &[u8]) -> &[u8] {
    &donnees[..donnees.len().min(64 * 1024)]
}

impl FormatMedia {
    pub fn mime(self) -> &'static str {
        match self {
            FormatMedia::Mp3 => "audio/mpeg",
            FormatMedia::M4a => "audio/mp4",
            FormatMedia::Wav => "audio/wav",
            FormatMedia::Ogg => "audio/ogg",
            FormatMedia::WebmAudio => "audio/webm",
            FormatMedia::Mp4 => "video/mp4",
            FormatMedia::Webm => "video/webm",
        }
    }

    pub fn depuis_mime(mime: &str) -> Option<Self> {
        FORMATS.into_iter().find(|f| f.mime() == mime)
    }

    pub fn est_video(self) -> bool {
        matches!(self, FormatMedia::Mp4 | FormatMedia::Webm)
    }

    /// Reconnaît le format à partir du contenu du fichier, pas de son nom.
    pub fn detecter(donnees: &[u8]) -> Option<Self> {
        if donnees.get(4..8) == Some(b"ftyp") {
            // Une piste d'images annonce un gestionnaire « vide ».
            return Some(if contient(description_mp4(donnees), b"vide") {
                FormatMedia::Mp4
            } else {
                FormatMedia::M4a
            });
        }
        if donnees.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]) {
            return Some(if contient(description_webm(donnees), b"V_") {
                FormatMedia::Webm
            } else {
                FormatMedia::WebmAudio
            });
        }
        if donnees.starts_with(b"RIFF") && donnees.get(8..12) == Some(b"WAVE") {
            return Some(FormatMedia::Wav);
        }
        if donnees.starts_with(b"OggS") {
            return Some(FormatMedia::Ogg);
        }
        // MP3 : étiquette ID3, ou directement une trame MPEG de couche III.
        let trame = matches!(donnees, [0xFF, o, ..] if o & 0xE6 == 0xE2);
        (donnees.starts_with(b"ID3") || trame).then_some(FormatMedia::Mp3)
    }
}

/// Dit, s'il y a lieu, sur quels appareils ce fichier risque de ne pas se lire.
pub fn avertissement(donnees: &[u8], format: FormatMedia) -> Option<&'static str> {
    match format {
        FormatMedia::Mp4 => {
            let d = description_mp4(donnees);
            [&b"hvc1"[..], b"hev1", b"av01", b"vp09", b"mp4v"]
                .iter()
                .any(|codec| contient(d, codec))
                .then_some(
                    "cette vidéo n'est pas codée en H.264 : certains postes ne sauront pas la lire. \
                     Convertissez-la en MP4 (H.264) pour qu'elle passe partout",
                )
        }
        FormatMedia::Webm | FormatMedia::WebmAudio | FormatMedia::Ogg => Some(
            "ce format ne se lit pas sur tous les iPhone et iPad. Préférez MP3 ou M4A pour un son, \
             MP4 (H.264) pour une vidéo",
        ),
        _ => None,
    }
}

/// Un son ou une vidéo. Son contenu peut peser des dizaines de mégaoctets : une question lue
/// dans la base ne le contient pas, il se lit à part avec `Base::contenu_media`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Media {
    /// `None` tant que le média n'est pas enregistré.
    pub id: Option<i64>,
    /// Nom d'origine du fichier, montré dans le Concepteur seulement.
    pub nom: String,
    pub format: FormatMedia,
    /// Taille du contenu, en octets.
    pub taille: usize,
    /// Le contenu, pour un média à enregistrer ; `None` : il est déjà dans la base.
    pub donnees: Option<Vec<u8>>,
}

impl Media {
    pub fn nouveau(nom: impl Into<String>, format: FormatMedia, donnees: Vec<u8>) -> Self {
        Media {
            id: None,
            nom: nom.into(),
            format,
            taille: donnees.len(),
            donnees: Some(donnees),
        }
    }

    /// La description du média seule, comme si elle était lue dans la base.
    pub fn clone_sans_contenu(&self) -> Self {
        Media {
            nom: self.nom.clone(),
            donnees: None,
            ..*self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boite(genre: &[u8; 4], contenu: &[u8]) -> Vec<u8> {
        let mut b = ((contenu.len() + 8) as u32).to_be_bytes().to_vec();
        b.extend(genre);
        b.extend(contenu);
        b
    }

    fn mp4(moov: &[u8]) -> Vec<u8> {
        let mut f = boite(b"ftyp", b"isom");
        f.extend(boite(b"mdat", b"....vide..hvc1.."));
        f.extend(boite(b"moov", moov));
        f
    }

    #[test]
    fn formats_reconnus_par_leur_contenu() {
        let d = FormatMedia::detecter;
        assert_eq!(d(b"ID3\x04suite"), Some(FormatMedia::Mp3));
        assert_eq!(d(&[0xFF, 0xFB, 0x90, 0]), Some(FormatMedia::Mp3));
        assert_eq!(d(b"RIFF\0\0\0\0WAVEfmt "), Some(FormatMedia::Wav));
        assert_eq!(d(b"OggS\0"), Some(FormatMedia::Ogg));
        assert_eq!(d(&mp4(b"..soun..mp4a")), Some(FormatMedia::M4a));
        assert_eq!(d(&mp4(b"..vide..avc1")), Some(FormatMedia::Mp4));
        assert_eq!(d(b"\x1A\x45\xDF\xA3webm.V_VP8"), Some(FormatMedia::Webm));
        assert_eq!(
            d(b"\x1A\x45\xDF\xA3webm.A_OPUS"),
            Some(FormatMedia::WebmAudio)
        );
        // Une image JPEG, un son AAC brut et un texte ne sont pas des médias acceptés.
        assert_eq!(d(&[0xFF, 0xD8, 0xFF, 0xE0]), None);
        assert_eq!(d(&[0xFF, 0xF1, 0x50]), None);
        assert_eq!(d(b"bonjour"), None);
        assert_eq!(d(b""), None);
    }

    #[test]
    fn tailles_de_boites_aberrantes() {
        for taille in [0u32, 1, 3, u32::MAX] {
            let mut f = boite(b"ftyp", b"isom");
            f.extend(taille.to_be_bytes());
            f.extend(b"free");
            FormatMedia::detecter(&f);
        }
    }

    #[test]
    fn video_non_h264_signalee() {
        assert!(avertissement(&mp4(b"vide.avc1"), FormatMedia::Mp4).is_none());
        assert!(avertissement(&mp4(b"vide.hvc1"), FormatMedia::Mp4).is_some());
        assert!(avertissement(b"OggS", FormatMedia::Ogg).is_some());
        assert!(avertissement(b"ID3", FormatMedia::Mp3).is_none());
    }

    #[test]
    fn chaque_format_a_son_type_mime() {
        for f in FORMATS {
            assert_eq!(FormatMedia::depuis_mime(f.mime()), Some(f));
        }
    }
}
