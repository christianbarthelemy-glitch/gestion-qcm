# Gestion de QCM

Logiciel de gestion de QCM en deux parties :

- **Concepteur** (Windows, Linux, macOS) : crée, modifie et supprime les questions, génère les PDF remplissables et exporte un paquet chiffré pour les candidats.
- **Candidat** (Windows 10 et 11, hors ligne) : propose des séries de questions à partir du paquet chiffré, sans pouvoir le déchiffrer ni l'exporter.

Technologies : Tauri 2, Rust, SQLite, Svelte. Tout est open source.

## Organisation du code

| Dossier | Contenu |
| --- | --- |
| `crates/qcm-core` | Cœur commun : modèle des questions, règles de cohérence, base SQLite, tirage sans doublon, déroulement d'une série (correction immédiate ou à la fin, chronomètre), score « tout ou rien » |
| `crates/qcm-paquet` | Paquet `.qcmp` pour le logiciel Candidat : chaque énoncé et chaque correction chiffré à part (AES-256-GCM), fichier signé (Ed25519), paquet « examen » sans aucune bonne réponse, résultats d'examen scellés pour le seul Concepteur (X25519) |
| `crates/qcm-pdf` | Sujet PDF à remplir (en-tête avec logo, champs Nom / Prénom / Date, boutons et cases à cocher), corrigé, lecture d'un sujet rempli pour le noter |
| `crates/qcm-interface` | Objets JSON communs aux deux logiciels |
| `apps/concepteur` | Logiciel Concepteur : interface Svelte (`src/`) et commandes Rust (`src-tauri/`) |
| `apps/candidat` | Logiciel Candidat : séries d'entraînement, examen avec copie chiffrée, historique |
| `apps/commun` | Écrans partagés : déroulement d'une série, résultat, confirmation |

## Pour les développeurs

Prérequis : [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22, et sous Linux les bibliothèques système de Tauri (voir `.github/workflows/tests.yml`).

```sh
# Tests du cœur et des commandes
cargo test

# Dépendances des interfaces (à la racine du dépôt)
npm install

# Lancer le Concepteur ou le Candidat en mode développement
cd apps/concepteur && npm run tauri dev
cd apps/candidat && npm run tauri dev

# Fabriquer l'installeur (setup.exe sous Windows, .dmg sous macOS, AppImage sous Linux)
npm run tauri build
```

Au premier lancement, le Concepteur crée une base vide `banque-qcm.db` dans le dossier de données de l'utilisateur. Les boutons « Ouvrir une base… » et « Nouvelle base… » permettent d'en choisir une autre ; la dernière base ouverte est rouverte au démarrage suivant.

## Clés de l'organisation et paquets

L'onglet « Paquet candidat » du Concepteur crée les clés de l'organisation (une seule fois), exporte les paquets chiffrés et vérifie un paquet comme le ferait le logiciel Candidat.

- **Les clés secrètes** restent dans la base du Concepteur. « Sauvegarder les clés… » en fait une copie à ranger en lieu sûr : sans elle, une base perdue oblige à réinstaller tous les postes candidats.
- **« Clés pour le logiciel Candidat… »** écrit `cles-candidat.txt` : la clé de vérification et la clé de distribution, à intégrer au logiciel Candidat lors de sa fabrication. Ce fichier ne permet pas de fabriquer un paquet.

Ce que garantit le paquet : pris seul, il est illisible ; une modification d'un seul octet le fait refuser ; un paquet « examen » ne contient aucune bonne réponse. Limite assumée : une personne compétente qui désassemble le logiciel Candidat peut en extraire la clé de distribution et lire les énoncés d'un paquet « entraînement ». Pour une épreuve, utilisez un paquet « examen ».

## Fabriquer le logiciel Candidat de votre organisation

1. Dans le Concepteur, onglet « Paquet candidat » : « Clés pour le logiciel Candidat… » ; enregistrez le fichier sous `apps/candidat/src-tauri/cles-candidat.txt` (ou indiquez son chemin dans la variable `QCM_CLES_CANDIDAT`).
2. Facultatif : exportez un paquet et placez-le sous `apps/candidat/src-tauri/paquet.qcmp` (ou `QCM_PAQUET`) pour qu'il soit installé avec le logiciel.
3. `cd apps/candidat && npm run tauri build` (sous Windows) produit l'installeur `QCM Candidat_…_x64-setup.exe`.

Ces deux fichiers sont ignorés par git. Sans fichier de clés, le Candidat est fabriqué avec des clés de démonstration et n'ouvrira aucun vrai paquet (c'est le cas des installeurs produits par GitHub Actions).

Le candidat peut ensuite installer un paquet plus récent (bouton en bas de la fenêtre) : seul un paquet signé par votre organisation et de numéro supérieur ou égal est accepté. À la fin d'un examen, la copie est enregistrée chiffrée dans `Documents\Copies QCM` ; le formateur la corrige dans le Concepteur (« Corriger des copies… »).
