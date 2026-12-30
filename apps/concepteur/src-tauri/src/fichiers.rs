//! Fichiers sur téléphone et tablette. Android et iOS ne donnent pas accès aux dossiers : les
//! bases vivent dans l'application, les sujets et les paquets sont rangés dans un dossier fixe,
//! et tout entre ou sort par le sélecteur de fichiers et le partage du système.

use std::fs;
use std::path::{Path, PathBuf};

use qcm_core::{Base, FiltreQuestions};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State};

use crate::dto::ErreurApi;
use crate::{infos, nom_fichier, retenir, Etat, InfoBase, Reponse};

/// « windows », « linux », « android » ou « ios » : l'interface s'y adapte.
#[tauri::command]
pub fn systeme() -> &'static str {
    std::env::consts::OS
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Genre {
    Base,
    Pdf,
    Paquet,
}

impl Genre {
    fn dossier(self) -> &'static str {
        match self {
            Genre::Base => "Bases",
            Genre::Pdf => "Sujets PDF",
            Genre::Paquet => "Paquets",
        }
    }

    fn extension(self) -> &'static str {
        match self {
            Genre::Base => "db",
            Genre::Pdf => "pdf",
            Genre::Paquet => "qcmp",
        }
    }
}

fn erreur(action: &str, chemin: &Path, e: std::io::Error) -> ErreurApi {
    ErreurApi::simple(format!("Impossible {action} {} : {e}", nom_fichier(chemin)))
}

/// Dossier de l'application pour ces fichiers. Sous iOS, il se voit dans l'app Fichiers.
fn dossier(app: &AppHandle, genre: Genre) -> Reponse<PathBuf> {
    let racine = if cfg!(target_os = "ios") {
        app.path().document_dir()
    } else {
        app.path().app_data_dir()
    };
    let dossier = racine
        .map_err(|e| ErreurApi::simple(format!("Dossier de l'application introuvable : {e}")))?
        .join(genre.dossier());
    fs::create_dir_all(&dossier).map_err(|e| erreur("de créer", &dossier, e))?;
    Ok(dossier)
}

pub fn dossier_bases(app: &AppHandle) -> Reponse<PathBuf> {
    dossier(app, Genre::Base)
}

/// Nom de fichier sans dossier ni caractère refusé par un des systèmes, avec son extension.
fn nom_propre(nom: &str, extension: &str) -> Reponse<String> {
    let nom: String = nom
        .chars()
        .map(|c| {
            if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    let nom = nom.trim();
    let suffixe = format!(".{extension}");
    let coupe = nom.len().saturating_sub(suffixe.len());
    let radical = match nom.get(coupe..) {
        Some(fin) if fin.eq_ignore_ascii_case(&suffixe) => &nom[..coupe],
        _ => nom,
    };
    let radical = radical.trim().trim_start_matches('.');
    if radical.is_empty() {
        return Err(ErreurApi::simple("Donnez un nom au fichier."));
    }
    Ok(format!("{radical}{suffixe}"))
}

/// `nom` dans le dossier, ou « nom (2) », « nom (3) »… s'il est déjà pris.
fn chemin_libre(dossier: &Path, nom: &str) -> PathBuf {
    let (radical, extension) = nom.rsplit_once('.').unwrap_or((nom, ""));
    let mut chemin = dossier.join(nom);
    let mut n = 2;
    while chemin.exists() {
        chemin = dossier.join(format!("{radical} ({n}).{extension}"));
        n += 1;
    }
    chemin
}

/// Emplacement d'un fichier à créer, nommé par l'utilisateur. Une base ne peut pas prendre le
/// nom d'une autre ; un sujet ou un paquet de même nom reçoit un numéro.
#[tauri::command]
pub fn nouveau_fichier(app: AppHandle, genre: Genre, nom: String) -> Reponse<String> {
    let dossier = dossier(&app, genre)?;
    let nom = nom_propre(&nom, genre.extension())?;
    let chemin = match genre {
        Genre::Base if dossier.join(&nom).exists() => {
            return Err(ErreurApi::simple(format!(
                "Une base « {nom} » existe déjà sur cet appareil."
            )))
        }
        Genre::Base => dossier.join(&nom),
        _ => chemin_libre(&dossier, &nom),
    };
    Ok(chemin.display().to_string())
}

/// Dossier des bases de l'appareil, où une division écrit les nouvelles bases.
#[tauri::command]
pub fn dossier_des_bases(app: AppHandle) -> Reponse<String> {
    Ok(dossier_bases(&app)?.display().to_string())
}

/// Lit un fichier choisi par l'utilisateur ; renvoie son nom et son contenu. Android donne une
/// adresse `content://` que seul le système sait ouvrir, et iOS une adresse `file://`.
///
/// À appeler hors du fil principal : la réponse d'Android y passe.
pub fn lire_choisi(app: &AppHandle, chemin: &str) -> (String, std::io::Result<Vec<u8>>) {
    #[cfg(mobile)]
    {
        use tauri_plugin_fs::{FilePath, FsExt};
        let fichier: FilePath = chemin.parse().expect("conversion sans échec");
        #[cfg(target_os = "android")]
        let nom = app
            .state::<crate::android::Partage<tauri::Wry>>()
            .nom(chemin);
        #[cfg(target_os = "ios")]
        let nom = fichier.clone().into_path().ok().map(|p| nom_fichier(&p));
        (
            nom.filter(|n| !n.is_empty())
                .unwrap_or_else(|| "Fichier choisi".into()),
            app.fs().read(fichier),
        )
    }
    #[cfg(desktop)]
    {
        let _ = app;
        (nom_fichier(Path::new(chemin)), fs::read(chemin))
    }
}

// ------------------------------------------------------------ bases de l'appareil

#[derive(Serialize)]
pub struct BaseAppareil {
    nom: String,
    chemin: String,
    ouverte: bool,
}

fn lister(app: &AppHandle, etat: &Etat) -> Reponse<Vec<BaseAppareil>> {
    let dossier = dossier_bases(app)?;
    let bases = etat.bases()?;
    let mut liste: Vec<BaseAppareil> = fs::read_dir(&dossier)
        .map_err(|e| erreur("de lire", &dossier, e))?
        .filter_map(|f| f.ok().map(|f| f.path()))
        .filter(|p| p.is_file() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("db")))
        .map(|p| BaseAppareil {
            nom: nom_fichier(&p),
            ouverte: bases.rang_de(&p).is_some(),
            chemin: p.display().to_string(),
        })
        .collect();
    liste.sort_by_key(|b| b.nom.to_lowercase());
    Ok(liste)
}

/// Toutes les bases gardées par l'application, ouvertes ou non.
#[tauri::command]
pub fn bases_appareil(app: AppHandle, etat: State<'_, Etat>) -> Reponse<Vec<BaseAppareil>> {
    lister(&app, &etat)
}

/// Range un fichier reçu parmi les bases ; renvoie son emplacement. Un fichier déjà présent
/// (même nom, même contenu) n'est pas copié une seconde fois.
fn ranger_base(dossier: &Path, nom: &str, octets: &[u8]) -> Reponse<PathBuf> {
    if !octets.starts_with(b"SQLite format 3\0") {
        return Err(ErreurApi::simple(format!(
            "« {nom} » n'est pas une base de QCM (.db)."
        )));
    }
    let nom = nom_propre(nom, "db")?;
    let deja = dossier.join(&nom);
    if fs::read(&deja).is_ok_and(|o| o == octets) {
        return Ok(deja);
    }
    let chemin = chemin_libre(dossier, &nom);
    fs::write(&chemin, octets).map_err(|e| erreur("d'écrire", &chemin, e))?;
    let lisible = Base::ouvrir(&chemin).and_then(|b| b.ids_questions(&FiltreQuestions::default()));
    if let Err(e) = lisible {
        let _ = fs::remove_file(&chemin);
        return Err(ErreurApi::simple(format!(
            "« {nom} » n'est pas une base de QCM : {e}"
        )));
    }
    Ok(chemin)
}

/// Copie dans l'application les bases choisies avec le sélecteur du système.
#[tauri::command(async)]
pub fn importer_bases(app: AppHandle, adresses: Vec<String>) -> Reponse<Vec<String>> {
    let dossier = dossier_bases(&app)?;
    adresses
        .iter()
        .map(|adresse| {
            let (nom, octets) = lire_choisi(&app, adresse);
            let octets = octets
                .map_err(|e| ErreurApi::simple(format!("Impossible de lire « {nom} » : {e}")))?;
            Ok(ranger_base(&dossier, &nom, &octets)?.display().to_string())
        })
        .collect()
}

/// Efface définitivement une base de l'appareil, une fois retirée de la liste.
#[tauri::command]
pub fn effacer_base(
    app: AppHandle,
    etat: State<'_, Etat>,
    chemin: String,
) -> Reponse<Vec<BaseAppareil>> {
    let chemin = PathBuf::from(chemin);
    let connue = lister(&app, &etat)?
        .into_iter()
        .find(|b| Path::new(&b.chemin) == chemin)
        .ok_or_else(|| ErreurApi::simple("Cette base n'est pas sur l'appareil."))?;
    if connue.ouverte {
        return Err(ErreurApi::simple(
            "Retirez d'abord cette base de la liste des bases ouvertes.",
        ));
    }
    fs::remove_file(&chemin).map_err(|e| erreur("d'effacer", &chemin, e))?;
    lister(&app, &etat)
}

/// Rouvre au démarrage les bases retenues : iOS change le dossier de l'application à chaque mise
/// à jour, seul le nom du fichier est sûr.
pub fn retrouver(app: &AppHandle, chemin: PathBuf) -> PathBuf {
    match (dossier_bases(app), chemin.file_name()) {
        (Ok(dossier), Some(nom)) if cfg!(mobile) => dossier.join(nom),
        _ => chemin,
    }
}

// ----------------------------------------------------------------------- partage

#[derive(Serialize)]
pub struct Publication {
    /// Où retrouver le premier fichier, tel qu'on l'explique à l'utilisateur.
    emplacement: String,
    /// À donner à `partager`.
    adresses: Vec<String>,
}

/// Rend des fichiers produits visibles hors de l'application : sous Android, ils passent dans
/// le dossier Documents ; sous iOS, l'app Fichiers les montre déjà.
#[cfg_attr(desktop, allow(unused_variables))]
fn publier(app: &AppHandle, genre: Genre, chemins: &[PathBuf]) -> Reponse<Publication> {
    #[cfg(target_os = "android")]
    {
        let partage = app.state::<crate::android::Partage<tauri::Wry>>();
        let mut publication = Publication {
            emplacement: String::new(),
            adresses: Vec::new(),
        };
        for chemin in chemins {
            let fichier = partage
                .enregistrer(chemin, genre.dossier())
                .map_err(|e| ErreurApi::simple(format!("Impossible d'enregistrer : {e}")))?;
            let _ = fs::remove_file(chemin);
            if publication.emplacement.is_empty() {
                publication.emplacement = fichier.emplacement;
            }
            publication.adresses.push(fichier.uri);
        }
        Ok(publication)
    }
    #[cfg(target_os = "ios")]
    {
        let _ = app;
        Ok(Publication {
            emplacement: format!(
                "Fichiers › Sur mon {} › QCM Concepteur › {} › {}",
                crate::ios::appareil(),
                genre.dossier(),
                chemins.first().map(|c| nom_fichier(c)).unwrap_or_default()
            ),
            adresses: chemins.iter().map(|c| c.display().to_string()).collect(),
        })
    }
    #[cfg(desktop)]
    Err(ErreurApi::simple("Réservé à Android et iOS."))
}

/// Après la création d'un sujet PDF ou d'un paquet.
#[tauri::command(async)]
pub fn publier_fichiers(
    app: AppHandle,
    genre: Genre,
    chemins: Vec<String>,
) -> Reponse<Publication> {
    let chemins: Vec<PathBuf> = chemins.into_iter().map(PathBuf::from).collect();
    publier(&app, genre, &chemins)
}

/// Copie une base ouverte pour l'envoyer ou la sauvegarder hors de l'application.
#[tauri::command(async)]
pub fn publier_base(app: AppHandle, etat: State<'_, Etat>, uid: i64) -> Reponse<Publication> {
    let source = etat.avec_bases(|b| {
        let rang = b
            .rang_uid(uid)
            .ok_or_else(|| ErreurApi::simple("Cette base n'est pas ouverte."))?;
        let o = &b.ouvertes[rang];
        // iOS partage le fichier lui-même ; Android déplace une copie dans Documents.
        if !cfg!(target_os = "android") {
            return Ok(o.chemin.clone());
        }
        let temporaire = std::env::temp_dir().join("envoi");
        fs::create_dir_all(&temporaire).map_err(|e| erreur("de créer", &temporaire, e))?;
        let copie = temporaire.join(nom_fichier(&o.chemin));
        let _ = fs::remove_file(&copie);
        o.base.copier_vers(&copie)?;
        Ok(copie)
    })?;
    publier(&app, Genre::Base, &[source])
}

/// Ouvre le partage du système (messagerie, AirDrop, partage à proximité…).
#[tauri::command(async)]
#[cfg_attr(desktop, allow(unused_variables))]
pub fn partager(app: AppHandle, adresses: Vec<String>) -> Reponse<()> {
    #[cfg(target_os = "android")]
    let resultat = app
        .state::<crate::android::Partage<tauri::Wry>>()
        .partager(&adresses);
    #[cfg(target_os = "ios")]
    let resultat = crate::ios::partager(&app, adresses);
    #[cfg(desktop)]
    let resultat: Result<(), &str> = Err("réservé à Android et iOS");
    resultat.map_err(|e| ErreurApi::simple(format!("Impossible de partager : {e}")))
}

/// Renomme la base de travail, dans le même dossier.
#[tauri::command]
pub fn renommer_base(app: AppHandle, etat: State<'_, Etat>, nom: String) -> Reponse<Vec<InfoBase>> {
    let nom = nom_propre(&nom, "db")?;
    let mut bases = etat.bases()?;
    let ancien = bases.travail()?.chemin.clone();
    let nouveau = ancien.with_file_name(&nom);
    if nouveau == ancien {
        return infos(&bases);
    }
    // Un nom qui ne change que par ses majuscules désigne le même fichier sous iOS.
    let meme = nom_fichier(&ancien).to_lowercase() == nom.to_lowercase();
    if nouveau.exists() && !meme {
        return Err(ErreurApi::simple(format!(
            "Une base « {nom} » existe déjà sur cet appareil."
        )));
    }
    // SQLite garde le fichier ouvert : on le ferme le temps de le renommer.
    let travail = bases.travail_mut()?;
    travail.base = Base::en_memoire()?;
    let renommage = fs::rename(&ancien, &nouveau);
    let actuel = if renommage.is_ok() { &nouveau } else { &ancien };
    travail.base = Base::ouvrir(actuel)?;
    travail.chemin = actuel.clone();
    renommage.map_err(|e| erreur("de renommer", &ancien, e))?;
    retenir(&app, &bases);
    infos(&bases)
}

/// Au premier lancement, ou si toutes les bases ont disparu : une base vide.
pub fn base_par_defaut(app: &AppHandle) -> Option<PathBuf> {
    dossier_bases(app).ok().map(|d| d.join("banque-qcm.db"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noms_de_fichiers() {
        let nom = |n| nom_propre(n, "db").ok();
        assert_eq!(nom("Réseaux").as_deref(), Some("Réseaux.db"));
        assert_eq!(nom(" a/b.DB ").as_deref(), Some("a-b.db"));
        assert_eq!(nom("é").as_deref(), Some("é.db"));
        assert_eq!(nom("../x").as_deref(), Some("-x.db"));
        assert_eq!(nom(" .db "), None);
        assert_eq!(nom(""), None);
    }

    #[test]
    fn bases_recues() {
        let dossier = std::env::temp_dir().join(format!("qcm-fichiers-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dossier);
        fs::create_dir_all(&dossier).unwrap();
        let source = dossier.join("source.db");
        let base = Base::ouvrir(&source).unwrap();
        base.creer_domaine("Réseaux", "").unwrap();
        drop(base);
        let octets = fs::read(&source).unwrap();

        let premiere = ranger_base(&dossier, "Reçue.db", &octets).unwrap();
        assert_eq!(nom_fichier(&premiere), "Reçue.db");
        // Le même fichier reçu deux fois ne fait qu'une base.
        assert_eq!(
            ranger_base(&dossier, "Reçue.db", &octets).unwrap(),
            premiere
        );
        // Un contenu différent sous le même nom ne remplace jamais la base présente.
        let base = Base::ouvrir(&premiere).unwrap();
        base.creer_domaine("Sécurité", "").unwrap();
        drop(base);
        let seconde = ranger_base(&dossier, "Reçue.db", &octets).unwrap();
        assert_eq!(nom_fichier(&seconde), "Reçue (2).db");

        assert!(ranger_base(&dossier, "x.db", b"%PDF-1.7").is_err());
        assert!(ranger_base(&dossier, "x.db", b"SQLite format 3\0abc").is_err());
        assert!(!dossier.join("x.db").exists());
        fs::remove_dir_all(&dossier).unwrap();
    }
}
