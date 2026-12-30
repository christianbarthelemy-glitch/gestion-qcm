//! La base SQLite du Concepteur : un seul fichier, en clair sur son poste.

use std::collections::HashMap;
use std::path::Path;

use rand::seq::SliceRandom;
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::media::{FormatMedia, Media};
use crate::modele::{signature, Domaine, FormatImage, Image, Question, Reponse, TypeQuestion};
use crate::tirage::{tirer, CritereSerie};
use crate::validation::{valider, ErreurValidation};
use crate::{Erreur, Resultat};

/// Version du schéma écrite dans `PRAGMA user_version`.
const VERSION_SCHEMA: i64 = 3;

const SCHEMA_V1: &str = r#"
CREATE TABLE domaine (
    id          INTEGER PRIMARY KEY,
    nom         TEXT NOT NULL UNIQUE COLLATE NOCASE,
    description TEXT NOT NULL DEFAULT ''
);

CREATE TABLE question (
    id          INTEGER PRIMARY KEY,
    domaine_id  INTEGER NOT NULL REFERENCES domaine(id) ON DELETE RESTRICT,
    niveau      INTEGER NOT NULL CHECK (niveau >= 1),
    type        TEXT NOT NULL CHECK (type IN ('unique', 'multiple')),
    enonce      TEXT NOT NULL,
    explication TEXT,
    active      INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    cree_le     TEXT NOT NULL DEFAULT (datetime('now')),
    modifie_le  TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX question_tirage ON question (domaine_id, niveau, active);

CREATE TABLE reponse (
    id          INTEGER PRIMARY KEY,
    question_id INTEGER NOT NULL REFERENCES question(id) ON DELETE CASCADE,
    ordre       INTEGER NOT NULL,
    texte       TEXT NOT NULL,
    correcte    INTEGER NOT NULL CHECK (correcte IN (0, 1))
);
CREATE INDEX reponse_question ON reponse (question_id, ordre);

-- Une image appartient soit à une question, soit à une proposition de réponse.
CREATE TABLE image (
    id          INTEGER PRIMARY KEY,
    question_id INTEGER REFERENCES question(id) ON DELETE CASCADE,
    reponse_id  INTEGER REFERENCES reponse(id) ON DELETE CASCADE,
    ordre       INTEGER NOT NULL,
    nom         TEXT NOT NULL,
    mime        TEXT NOT NULL CHECK (mime IN ('image/png', 'image/jpeg')),
    donnees     BLOB NOT NULL,
    CHECK ((question_id IS NULL) <> (reponse_id IS NULL))
);
CREATE INDEX image_question ON image (question_id);
CREATE INDEX image_reponse ON image (reponse_id);

-- Historique des paquets chiffrés produits pour les candidats.
CREATE TABLE export (
    id           INTEGER PRIMARY KEY,
    version      INTEGER NOT NULL,
    type_paquet  TEXT NOT NULL CHECK (type_paquet IN ('entrainement', 'examen')),
    cree_le      TEXT NOT NULL DEFAULT (datetime('now')),
    nb_questions INTEGER NOT NULL,
    empreinte    TEXT NOT NULL
);

-- Réglages du Concepteur : en-tête des PDF, options par défaut…
CREATE TABLE parametre (
    cle    TEXT PRIMARY KEY,
    valeur TEXT NOT NULL
);
"#;

/// Version 2 : le corrigé de chaque paquet, pour corriger les copies d'examen.
const SCHEMA_V2: &str = r#"
ALTER TABLE export ADD COLUMN id_paquet TEXT;
ALTER TABLE export ADD COLUMN corrige BLOB;
CREATE UNIQUE INDEX export_id_paquet ON export (id_paquet);
"#;

/// Version 3 : sons et vidéos, rattachés comme les images à une question ou à une proposition.
const SCHEMA_V3: &str = r#"
CREATE TABLE media (
    id          INTEGER PRIMARY KEY,
    question_id INTEGER REFERENCES question(id) ON DELETE CASCADE,
    reponse_id  INTEGER REFERENCES reponse(id) ON DELETE CASCADE,
    ordre       INTEGER NOT NULL,
    nom         TEXT NOT NULL,
    mime        TEXT NOT NULL,
    donnees     BLOB NOT NULL,
    CHECK ((question_id IS NULL) <> (reponse_id IS NULL))
);
CREATE INDEX media_question ON media (question_id);
CREATE INDEX media_reponse ON media (reponse_id);
"#;

/// Paramètre qui retient le plus grand identifiant de question déjà supprimé. Un identifiant
/// n'est jamais réattribué : un sujet PDF déjà imprimé ne peut pas être corrigé avec une
/// autre question que la sienne.
const PARAMETRE_DERNIER_ID: &str = "dernier_id_question";

/// Critères de recherche des questions dans le Concepteur.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FiltreQuestions {
    pub domaine_id: Option<i64>,
    pub niveau_min: Option<u32>,
    pub niveau_max: Option<u32>,
    pub actives_seulement: bool,
    /// `None` : les deux types de questions.
    pub type_question: Option<TypeQuestion>,
}

/// Nombre de questions actives pour un domaine et un niveau.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigneBilan {
    pub domaine_id: i64,
    pub domaine: String,
    pub niveau: u32,
    pub nombre: usize,
}

/// Un paquet produit pour les candidats, tel que l'historique le retient.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LigneExport {
    pub id: i64,
    pub version: u32,
    pub type_paquet: String,
    pub cree_le: String,
    pub nb_questions: usize,
    pub empreinte: String,
}

/// Un paquet qui vient d'être produit.
#[derive(Debug, Clone)]
pub struct NouvelExport<'a> {
    pub version: u32,
    pub type_paquet: &'a str,
    pub cree_le: &'a str,
    pub nb_questions: usize,
    pub empreinte: &'a str,
    pub id_paquet: &'a str,
    pub corrige: &'a [u8],
}

/// Une ligne de la liste des questions du Concepteur.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumeQuestion {
    /// Identifiant interne : fixe, il rattache les PDF et les copies déjà produits.
    pub id: i64,
    /// Numéro d'ordre dans la base, de 1 au nombre de questions. Il est calculé à la
    /// lecture : supprimer une question renumérote donc les suivantes.
    pub numero: usize,
    pub domaine_id: i64,
    pub niveau: u32,
    pub type_question: TypeQuestion,
    pub enonce: String,
    pub active: bool,
    /// Date de dernière modification, en temps universel (AAAA-MM-JJ HH:MM:SS).
    pub modifie_le: String,
    pub nb_reponses: usize,
    pub nb_images: usize,
    pub nb_medias: usize,
}

pub struct Base {
    conn: Connection,
}

impl Base {
    /// Ouvre la base (la crée si le fichier n'existe pas) et met son schéma à jour.
    pub fn ouvrir(chemin: impl AsRef<Path>) -> Resultat<Self> {
        Self::preparer(Connection::open(chemin)?)
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }

    /// Base temporaire en mémoire, pour les essais et les tests.
    pub fn en_memoire() -> Resultat<Self> {
        Self::preparer(Connection::open_in_memory()?)
    }

    fn preparer(conn: Connection) -> Resultat<Self> {
        conn.pragma_update(None, "foreign_keys", true)?;
        let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
        if version > VERSION_SCHEMA {
            return Err(Erreur::BasePlusRecente {
                trouve: version,
                attendu: VERSION_SCHEMA,
            });
        }
        if version < 1 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V1} PRAGMA user_version = 1; COMMIT;"
            ))?;
        }
        if version < 2 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V2} PRAGMA user_version = 2; COMMIT;"
            ))?;
        }
        if version < 3 {
            conn.execute_batch(&format!(
                "BEGIN; {SCHEMA_V3} PRAGMA user_version = 3; COMMIT;"
            ))?;
        }
        Ok(Base { conn })
    }

    // ---------------------------------------------------------------- domaines

    pub fn creer_domaine(&self, nom: &str, description: &str) -> Resultat<Domaine> {
        let nom = nom.trim();
        if nom.is_empty() {
            return Err(Erreur::NomDomaineVide);
        }
        if self.domaine_par_nom(nom)?.is_some() {
            return Err(Erreur::DomaineExiste(nom.to_string()));
        }
        self.conn.execute(
            "INSERT INTO domaine (nom, description) VALUES (?1, ?2)",
            params![nom, description.trim()],
        )?;
        Ok(Domaine {
            id: self.conn.last_insert_rowid(),
            nom: nom.to_string(),
            description: description.trim().to_string(),
        })
    }

    pub fn domaines(&self) -> Resultat<Vec<Domaine>> {
        let mut req = self
            .conn
            .prepare("SELECT id, nom, description FROM domaine ORDER BY nom COLLATE NOCASE")?;
        let lignes = req.query_map([], |r| {
            Ok(Domaine {
                id: r.get(0)?,
                nom: r.get(1)?,
                description: r.get(2)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    pub fn domaine(&self, id: i64) -> Resultat<Domaine> {
        self.conn
            .query_row(
                "SELECT id, nom, description FROM domaine WHERE id = ?1",
                [id],
                |r| {
                    Ok(Domaine {
                        id: r.get(0)?,
                        nom: r.get(1)?,
                        description: r.get(2)?,
                    })
                },
            )
            .optional()?
            .ok_or(Erreur::Introuvable {
                objet: "domaine",
                id,
            })
    }

    /// Identifiant du domaine de ce nom (sans tenir compte des majuscules), s'il existe.
    pub fn domaine_par_nom(&self, nom: &str) -> Resultat<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM domaine WHERE nom = ?1 COLLATE NOCASE",
                [nom],
                |r| r.get(0),
            )
            .optional()?)
    }

    pub fn modifier_domaine(&self, domaine: &Domaine) -> Resultat<()> {
        let nom = domaine.nom.trim();
        if nom.is_empty() {
            return Err(Erreur::NomDomaineVide);
        }
        if let Some(autre) = self.domaine_par_nom(nom)? {
            if autre != domaine.id {
                return Err(Erreur::DomaineExiste(nom.to_string()));
            }
        }
        let modifies = self.conn.execute(
            "UPDATE domaine SET nom = ?1, description = ?2 WHERE id = ?3",
            params![nom, domaine.description.trim(), domaine.id],
        )?;
        if modifies == 0 {
            return Err(Erreur::Introuvable {
                objet: "domaine",
                id: domaine.id,
            });
        }
        Ok(())
    }

    /// Supprime un domaine vide. Un domaine qui contient des questions est refusé.
    pub fn supprimer_domaine(&self, id: i64) -> Resultat<()> {
        let questions: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM question WHERE domaine_id = ?1",
            [id],
            |r| r.get(0),
        )?;
        if questions > 0 {
            return Err(Erreur::DomaineNonVide {
                questions: questions as usize,
            });
        }
        if self
            .conn
            .execute("DELETE FROM domaine WHERE id = ?1", [id])?
            == 0
        {
            return Err(Erreur::Introuvable {
                objet: "domaine",
                id,
            });
        }
        Ok(())
    }

    // --------------------------------------------------------------- questions

    /// Vérifie et enregistre une nouvelle question ; renvoie son identifiant.
    pub fn creer_question(&mut self, question: &Question) -> Resultat<i64> {
        valider(question).map_err(Erreur::Validation)?;
        self.domaine(question.domaine_id)?;
        let tx = self.conn.transaction()?;
        let id = dernier_id_question(&tx)? + 1;
        tx.execute(
            "INSERT INTO question (id, domaine_id, niveau, type, enonce, explication, active)
             VALUES (?7, ?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                question.domaine_id,
                question.niveau,
                question.type_question.code(),
                question.enonce,
                question.explication,
                question.active,
                id,
            ],
        )?;
        inserer_contenu(&tx, id, question)?;
        tx.commit()?;
        Ok(id)
    }

    /// Remplace entièrement une question existante (énoncé, réponses et images).
    ///
    /// Les réponses et les images reçoivent de nouveaux identifiants.
    pub fn modifier_question(&mut self, question: &Question) -> Resultat<()> {
        let id = question.id.ok_or(Erreur::QuestionNonEnregistree)?;
        valider(question).map_err(Erreur::Validation)?;
        self.domaine(question.domaine_id)?;
        let tx = self.conn.transaction()?;
        let modifiees = tx.execute(
            "UPDATE question SET domaine_id = ?1, niveau = ?2, type = ?3, enonce = ?4,
                    explication = ?5, active = ?6, modifie_le = datetime('now')
             WHERE id = ?7",
            params![
                question.domaine_id,
                question.niveau,
                question.type_question.code(),
                question.enonce,
                question.explication,
                question.active,
                id,
            ],
        )?;
        if modifiees == 0 {
            return Err(Erreur::Introuvable {
                objet: "question",
                id,
            });
        }
        // Les médias déjà enregistrés ne sont ni relus ni réécrits : ils sont d'abord rattachés à
        // la question, le temps de remplacer ses réponses, puis à leur place par `inserer_contenu`.
        tx.execute(
            "UPDATE media SET question_id = ?1, reponse_id = NULL
             WHERE reponse_id IN (SELECT id FROM reponse WHERE question_id = ?1)",
            [id],
        )?;
        let gardes: Vec<i64> = question
            .medias
            .iter()
            .chain(question.reponses.iter().flat_map(|r| &r.medias))
            .filter(|m| m.donnees.is_none())
            .filter_map(|m| m.id)
            .collect();
        let presents = tx
            .prepare("SELECT id FROM media WHERE question_id = ?1")?
            .query_map([id], |r| r.get(0))?
            .collect::<Result<Vec<i64>, _>>()?;
        for media in presents.iter().filter(|m| !gardes.contains(m)) {
            tx.execute("DELETE FROM media WHERE id = ?1", [media])?;
        }
        // Les images des réponses partent avec les réponses (ON DELETE CASCADE).
        tx.execute("DELETE FROM reponse WHERE question_id = ?1", [id])?;
        tx.execute("DELETE FROM image WHERE question_id = ?1", [id])?;
        inserer_contenu(&tx, id, question)?;
        tx.commit()?;
        Ok(())
    }

    /// Change le domaine et/ou le niveau de plusieurs questions (`None` : inchangé). Tout est
    /// modifié, ou rien si une question est introuvable ou une valeur refusée.
    pub fn classer_questions(
        &mut self,
        ids: &[i64],
        domaine_id: Option<i64>,
        niveau: Option<u32>,
    ) -> Resultat<()> {
        if niveau == Some(0) {
            return Err(Erreur::Validation(vec![ErreurValidation::NiveauInvalide]));
        }
        if let Some(id) = domaine_id {
            self.domaine(id)?;
        }
        let tx = self.conn.transaction()?;
        {
            let mut req = tx.prepare(
                "UPDATE question
                 SET domaine_id = COALESCE(?1, domaine_id), niveau = COALESCE(?2, niveau),
                     modifie_le = datetime('now')
                 WHERE id = ?3",
            )?;
            for &id in ids {
                if req.execute(params![domaine_id, niveau, id])? == 0 {
                    return Err(Erreur::Introuvable {
                        objet: "question",
                        id,
                    });
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Supprime une question. Les numéros des suivantes diminuent de un ; leurs identifiants
    /// ne changent pas.
    pub fn supprimer_question(&self, id: i64) -> Resultat<()> {
        self.retenir_dernier_id()?;
        if self
            .conn
            .execute("DELETE FROM question WHERE id = ?1", [id])?
            == 0
        {
            return Err(Erreur::Introuvable {
                objet: "question",
                id,
            });
        }
        Ok(())
    }

    /// À appeler avant de supprimer des questions : leurs identifiants ne resserviront pas.
    pub(crate) fn retenir_dernier_id(&self) -> Resultat<()> {
        let dernier = dernier_id_question(&self.conn)?;
        self.definir_parametre(PARAMETRE_DERNIER_ID, &dernier.to_string())
    }

    /// Active ou désactive une question sans la supprimer.
    pub fn definir_active(&self, id: i64, active: bool) -> Resultat<()> {
        let modifiees = self.conn.execute(
            "UPDATE question SET active = ?1, modifie_le = datetime('now') WHERE id = ?2",
            params![active, id],
        )?;
        if modifiees == 0 {
            return Err(Erreur::Introuvable {
                objet: "question",
                id,
            });
        }
        Ok(())
    }

    pub fn question(&self, id: i64) -> Resultat<Question> {
        let mut question = self
            .conn
            .query_row(
                "SELECT id, domaine_id, niveau, type, enonce, explication, active
                 FROM question WHERE id = ?1",
                [id],
                |r| {
                    let code: String = r.get(3)?;
                    Ok(Question {
                        id: Some(r.get(0)?),
                        domaine_id: r.get(1)?,
                        niveau: r.get(2)?,
                        type_question: TypeQuestion::depuis_code(&code).ok_or_else(|| {
                            rusqlite::Error::InvalidColumnType(
                                3,
                                "type".into(),
                                rusqlite::types::Type::Text,
                            )
                        })?,
                        enonce: r.get(4)?,
                        explication: r.get(5)?,
                        active: r.get(6)?,
                        reponses: Vec::new(),
                        images: Vec::new(),
                        medias: Vec::new(),
                    })
                },
            )
            .optional()?
            .ok_or(Erreur::Introuvable {
                objet: "question",
                id,
            })?;

        question.images = self.images("question_id", id)?;
        question.medias = self.medias("question_id", id)?;
        let mut req = self.conn.prepare(
            "SELECT id, texte, correcte FROM reponse WHERE question_id = ?1 ORDER BY ordre",
        )?;
        let reponses = req
            .query_map([id], |r| {
                Ok(Reponse {
                    id: Some(r.get(0)?),
                    texte: r.get(1)?,
                    correcte: r.get(2)?,
                    images: Vec::new(),
                    medias: Vec::new(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        for mut reponse in reponses {
            reponse.images = self.images("reponse_id", reponse.id.unwrap_or_default())?;
            reponse.medias = self.medias("reponse_id", reponse.id.unwrap_or_default())?;
            question.reponses.push(reponse);
        }
        Ok(question)
    }

    fn images(&self, colonne: &'static str, id: i64) -> Resultat<Vec<Image>> {
        // `colonne` est toujours une constante du code, jamais une saisie.
        let mut req = self.conn.prepare(&format!(
            "SELECT id, nom, mime, donnees FROM image WHERE {colonne} = ?1 ORDER BY ordre"
        ))?;
        let images = req
            .query_map([id], |r| {
                let mime: String = r.get(2)?;
                Ok(Image {
                    id: Some(r.get(0)?),
                    nom: r.get(1)?,
                    format: FormatImage::depuis_mime(&mime).ok_or_else(|| {
                        rusqlite::Error::InvalidColumnType(
                            2,
                            "mime".into(),
                            rusqlite::types::Type::Text,
                        )
                    })?,
                    donnees: r.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(images)
    }

    /// Les médias d'une question ou d'une réponse, sans leur contenu.
    fn medias(&self, colonne: &'static str, id: i64) -> Resultat<Vec<Media>> {
        // `colonne` est toujours une constante du code, jamais une saisie.
        let mut req = self.conn.prepare(&format!(
            "SELECT id, nom, mime, length(donnees) FROM media WHERE {colonne} = ?1 ORDER BY ordre"
        ))?;
        let medias = req
            .query_map([id], |r| {
                let mime: String = r.get(2)?;
                Ok(Media {
                    id: Some(r.get(0)?),
                    nom: r.get(1)?,
                    format: FormatMedia::depuis_mime(&mime).ok_or_else(|| {
                        rusqlite::Error::InvalidColumnType(
                            2,
                            "mime".into(),
                            rusqlite::types::Type::Text,
                        )
                    })?,
                    taille: r.get::<_, i64>(3)? as usize,
                    donnees: None,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(medias)
    }

    /// Le contenu d'un son ou d'une vidéo.
    pub fn contenu_media(&self, id: i64) -> Resultat<Vec<u8>> {
        self.conn
            .query_row("SELECT donnees FROM media WHERE id = ?1", [id], |r| {
                r.get(0)
            })
            .optional()?
            .ok_or(Erreur::Introuvable {
                objet: "média", id
            })
    }

    /// Signature des fichiers joints de chaque question qui en a, identique à celle de
    /// [`Question::signature_fichiers`] mais sans lire leur contenu.
    pub fn signatures_fichiers(&self) -> Resultat<HashMap<i64, String>> {
        let mut req = self.conn.prepare(
            "SELECT COALESCE(f.question_id, r.question_id), f.nom, f.taille
             FROM (SELECT question_id, reponse_id, nom, length(donnees) AS taille FROM image
                   UNION ALL
                   SELECT question_id, reponse_id, nom, length(donnees) FROM media) f
             LEFT JOIN reponse r ON r.id = f.reponse_id",
        )?;
        let mut lignes = req.query([])?;
        let mut fichiers: HashMap<i64, Vec<String>> = HashMap::new();
        while let Some(l) = lignes.next()? {
            let nom: String = l.get(1)?;
            fichiers
                .entry(l.get(0)?)
                .or_default()
                .push(signature(&nom, l.get::<_, i64>(2)? as usize));
        }
        Ok(fichiers
            .into_iter()
            .map(|(id, mut f)| {
                f.sort();
                (id, f.join("\n"))
            })
            .collect())
    }

    /// Identifiants des questions correspondant au filtre, par domaine, niveau puis création.
    pub fn ids_questions(&self, filtre: &FiltreQuestions) -> Resultat<Vec<i64>> {
        let mut req = self.conn.prepare(
            "SELECT id FROM question
             WHERE (?1 IS NULL OR domaine_id = ?1)
               AND (?2 IS NULL OR niveau >= ?2)
               AND (?3 IS NULL OR niveau <= ?3)
               AND (?4 = 0 OR active = 1)
               AND (?5 IS NULL OR type = ?5)
             ORDER BY domaine_id, niveau, id",
        )?;
        let ids = req
            .query_map(
                params![
                    filtre.domaine_id,
                    filtre.niveau_min,
                    filtre.niveau_max,
                    filtre.actives_seulement,
                    filtre.type_question.map(TypeQuestion::code)
                ],
                |r| r.get(0),
            )?
            .collect::<Result<_, _>>()?;
        Ok(ids)
    }

    pub fn questions(&self, filtre: &FiltreQuestions) -> Resultat<Vec<Question>> {
        self.ids_questions(filtre)?
            .into_iter()
            .map(|id| self.question(id))
            .collect()
    }

    /// Résumé des questions pour la liste du Concepteur, dans l'ordre de leurs numéros et
    /// sans charger les images. Le filtre ne change pas les numéros.
    pub fn resumes(&self, filtre: &FiltreQuestions) -> Resultat<Vec<ResumeQuestion>> {
        let mut req = self.conn.prepare(
            "SELECT q.id, q.domaine_id, q.niveau, q.type, q.enonce, q.active, q.modifie_le,
                    (SELECT COUNT(*) FROM reponse r WHERE r.question_id = q.id),
                    (SELECT COUNT(*) FROM image i WHERE i.question_id = q.id)
                  + (SELECT COUNT(*) FROM image i JOIN reponse r ON r.id = i.reponse_id
                     WHERE r.question_id = q.id),
                    q.numero,
                    (SELECT COUNT(*) FROM media m WHERE m.question_id = q.id)
                  + (SELECT COUNT(*) FROM media m JOIN reponse r ON r.id = m.reponse_id
                     WHERE r.question_id = q.id)
             FROM (SELECT *, ROW_NUMBER() OVER (ORDER BY id) AS numero FROM question) q
             WHERE (?1 IS NULL OR q.domaine_id = ?1)
               AND (?2 IS NULL OR q.niveau >= ?2)
               AND (?3 IS NULL OR q.niveau <= ?3)
               AND (?4 = 0 OR q.active = 1)
             ORDER BY q.numero",
        )?;
        let resumes = req
            .query_map(
                params![
                    filtre.domaine_id,
                    filtre.niveau_min,
                    filtre.niveau_max,
                    filtre.actives_seulement
                ],
                |r| {
                    let code: String = r.get(3)?;
                    Ok(ResumeQuestion {
                        id: r.get(0)?,
                        numero: r.get::<_, i64>(9)? as usize,
                        domaine_id: r.get(1)?,
                        niveau: r.get(2)?,
                        type_question: TypeQuestion::depuis_code(&code)
                            .unwrap_or(TypeQuestion::Unique),
                        enonce: r.get(4)?,
                        active: r.get(5)?,
                        modifie_le: r.get(6)?,
                        nb_reponses: r.get::<_, i64>(7)? as usize,
                        nb_images: r.get::<_, i64>(8)? as usize,
                        nb_medias: r.get::<_, i64>(10)? as usize,
                    })
                },
            )?
            .collect::<Result<_, _>>()?;
        Ok(resumes)
    }

    /// Textes des propositions de chaque question, dans leur ordre.
    pub fn textes_propositions(&self) -> Resultat<HashMap<i64, Vec<String>>> {
        let mut req = self
            .conn
            .prepare("SELECT question_id, texte FROM reponse ORDER BY question_id, ordre")?;
        let mut lignes = req.query([])?;
        let mut textes: HashMap<i64, Vec<String>> = HashMap::new();
        while let Some(l) = lignes.next()? {
            textes.entry(l.get(0)?).or_default().push(l.get(1)?);
        }
        Ok(textes)
    }

    /// Nombre de questions actives qu'un candidat peut obtenir avec ce domaine, ces niveaux
    /// et, s'il est précisé, ce type de questions.
    pub fn compter_disponibles(
        &self,
        domaine_id: i64,
        niveau_min: u32,
        niveau_max: u32,
        type_question: Option<TypeQuestion>,
    ) -> Resultat<usize> {
        let nombre: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM question
             WHERE domaine_id = ?1 AND niveau BETWEEN ?2 AND ?3 AND active = 1
               AND (?4 IS NULL OR type = ?4)",
            params![
                domaine_id,
                niveau_min,
                niveau_max,
                type_question.map(TypeQuestion::code)
            ],
            |r| r.get(0),
        )?;
        Ok(nombre as usize)
    }

    /// Nombre de questions actives par domaine et par niveau.
    pub fn bilan(&self) -> Resultat<Vec<LigneBilan>> {
        let mut req = self.conn.prepare(
            "SELECT d.id, d.nom, q.niveau, COUNT(*)
             FROM question q JOIN domaine d ON d.id = q.domaine_id
             WHERE q.active = 1
             GROUP BY d.id, q.niveau
             ORDER BY d.nom COLLATE NOCASE, q.niveau",
        )?;
        let lignes = req
            .query_map([], |r| {
                Ok(LigneBilan {
                    domaine_id: r.get(0)?,
                    domaine: r.get(1)?,
                    niveau: r.get(2)?,
                    nombre: r.get::<_, i64>(3)? as usize,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(lignes)
    }

    /// Tire une série de questions actives, sans doublon, avec les propositions mélangées.
    pub fn tirer_serie<R: Rng + ?Sized>(
        &self,
        critere: &CritereSerie,
        rng: &mut R,
    ) -> Resultat<Vec<Question>> {
        critere.verifier()?;
        let disponibles = self.ids_questions(&FiltreQuestions {
            domaine_id: Some(critere.domaine_id),
            niveau_min: Some(critere.niveau_min),
            niveau_max: Some(critere.niveau_max),
            actives_seulement: true,
            type_question: critere.type_question,
        })?;
        tirer(&disponibles, critere.nombre, rng)?
            .into_iter()
            .map(|id| {
                let mut question = self.question(id)?;
                question.reponses.shuffle(rng);
                Ok(question)
            })
            .collect()
    }

    // ---------------------------------------------------------------- exports

    /// Date et heure locales, au format « AAAA-MM-JJ HH:MM ».
    pub fn horodatage(&self) -> Resultat<String> {
        Ok(self.conn.query_row(
            "SELECT strftime('%Y-%m-%d %H:%M', 'now', 'localtime')",
            [],
            |r| r.get(0),
        )?)
    }

    /// Numéro du prochain paquet : un de plus que le dernier exporté.
    pub fn prochaine_version(&self) -> Resultat<u32> {
        let derniere: Option<i64> =
            self.conn
                .query_row("SELECT MAX(version) FROM export", [], |r| r.get(0))?;
        Ok(derniere.map_or(1, |v| v as u32 + 1))
    }

    /// Retient un paquet produit et son corrigé. `type_paquet` vaut « entrainement » ou « examen ».
    pub fn enregistrer_export(&self, export: &NouvelExport<'_>) -> Resultat<i64> {
        self.conn.execute(
            "INSERT INTO export
               (version, type_paquet, cree_le, nb_questions, empreinte, id_paquet, corrige)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                export.version,
                export.type_paquet,
                export.cree_le,
                export.nb_questions as i64,
                export.empreinte,
                export.id_paquet,
                export.corrige
            ],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Le corrigé d'un paquet exporté depuis cette base.
    pub fn corrige_export(&self, id_paquet: &str) -> Resultat<Option<Vec<u8>>> {
        Ok(self
            .conn
            .query_row(
                "SELECT corrige FROM export WHERE id_paquet = ?1",
                [id_paquet],
                |r| r.get::<_, Option<Vec<u8>>>(0),
            )
            .optional()?
            .flatten())
    }

    /// Les paquets produits, du plus récent au plus ancien.
    pub fn exports(&self) -> Resultat<Vec<LigneExport>> {
        let mut req = self.conn.prepare(
            "SELECT id, version, type_paquet, cree_le, nb_questions, empreinte
             FROM export ORDER BY version DESC, id DESC",
        )?;
        let lignes = req.query_map([], |r| {
            Ok(LigneExport {
                id: r.get(0)?,
                version: r.get(1)?,
                type_paquet: r.get(2)?,
                cree_le: r.get(3)?,
                nb_questions: r.get::<_, i64>(4)? as usize,
                empreinte: r.get(5)?,
            })
        })?;
        Ok(lignes.collect::<Result<_, _>>()?)
    }

    // -------------------------------------------------------------- paramètres

    pub fn parametre(&self, cle: &str) -> Resultat<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT valeur FROM parametre WHERE cle = ?1", [cle], |r| {
                r.get(0)
            })
            .optional()?)
    }

    pub fn definir_parametre(&self, cle: &str, valeur: &str) -> Resultat<()> {
        self.conn.execute(
            "INSERT INTO parametre (cle, valeur) VALUES (?1, ?2)
             ON CONFLICT (cle) DO UPDATE SET valeur = excluded.valeur",
            params![cle, valeur],
        )?;
        Ok(())
    }
}

/// Le plus grand identifiant de question attribué dans cette base, supprimées comprises.
fn dernier_id_question(conn: &Connection) -> Resultat<i64> {
    Ok(conn.query_row(
        "SELECT MAX(
            (SELECT COALESCE(MAX(id), 0) FROM question),
            COALESCE((SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle = ?1), 0))",
        [PARAMETRE_DERNIER_ID],
        |r| r.get(0),
    )?)
}

/// Insère les réponses et les images d'une question déjà présente dans `question`.
fn inserer_contenu(tx: &Transaction<'_>, question_id: i64, question: &Question) -> Resultat<()> {
    for (ordre, image) in question.images.iter().enumerate() {
        inserer_image(tx, "question_id", question_id, ordre, image)?;
    }
    for (ordre, media) in question.medias.iter().enumerate() {
        placer_media(tx, question_id, None, ordre, media)?;
    }
    for (ordre, reponse) in question.reponses.iter().enumerate() {
        tx.execute(
            "INSERT INTO reponse (question_id, ordre, texte, correcte) VALUES (?1, ?2, ?3, ?4)",
            params![question_id, ordre as i64, reponse.texte, reponse.correcte],
        )?;
        let reponse_id = tx.last_insert_rowid();
        for (ordre_image, image) in reponse.images.iter().enumerate() {
            inserer_image(tx, "reponse_id", reponse_id, ordre_image, image)?;
        }
        for (ordre_media, media) in reponse.medias.iter().enumerate() {
            placer_media(tx, question_id, Some(reponse_id), ordre_media, media)?;
        }
    }
    Ok(())
}

fn inserer_image(
    tx: &Transaction<'_>,
    colonne: &'static str,
    proprietaire: i64,
    ordre: usize,
    image: &Image,
) -> Resultat<()> {
    // `colonne` est toujours une constante du code, jamais une saisie.
    tx.execute(
        &format!(
            "INSERT INTO image ({colonne}, ordre, nom, mime, donnees) VALUES (?1, ?2, ?3, ?4, ?5)"
        ),
        params![
            proprietaire,
            ordre as i64,
            image.nom,
            image.format.mime(),
            image.donnees
        ],
    )?;
    Ok(())
}

/// Enregistre un nouveau média ou, s'il est déjà dans la base, le remet à sa place. Un média ne
/// change jamais de question.
fn placer_media(
    tx: &Transaction<'_>,
    question_id: i64,
    reponse_id: Option<i64>,
    ordre: usize,
    media: &Media,
) -> Resultat<()> {
    let ordre = ordre as i64;
    // Un média appartient à la question ou à une proposition, jamais aux deux.
    let question = reponse_id.is_none().then_some(question_id);
    if let Some(donnees) = &media.donnees {
        tx.execute(
            "INSERT INTO media (question_id, reponse_id, ordre, nom, mime, donnees)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                question,
                reponse_id,
                ordre,
                media.nom,
                media.format.mime(),
                donnees
            ],
        )?;
        return Ok(());
    }
    let id = media.id.unwrap_or_default();
    let place = tx.execute(
        "UPDATE media SET question_id = ?1, reponse_id = ?2, ordre = ?3
         WHERE id = ?4 AND question_id = ?5",
        params![question, reponse_id, ordre, id, question_id],
    )?;
    if place == 0 {
        return Err(Erreur::Introuvable {
            objet: "média", id
        });
    }
    Ok(())
}
