# Gestion de QCM

Logiciel de gestion de QCM en deux parties :

- **Concepteur** (Windows, Linux, macOS) : crée, modifie et supprime les questions, génère les PDF remplissables et exporte un paquet chiffré pour les candidats.
- **Candidat** (Windows 10 et 11, hors ligne) : propose des séries de questions à partir du paquet chiffré, sans pouvoir le déchiffrer ni l'exporter.

Technologies : Tauri 2, Rust, SQLite, Svelte. Tout est open source.

## Organisation du code

| Dossier | Contenu |
| --- | --- |
| `crates/qcm-core` | Cœur commun : modèle des questions, règles de cohérence, base SQLite, tirage sans doublon, déroulement d'une série (correction immédiate ou à la fin, chronomètre), score « tout ou rien » |
| `apps/concepteur` | Logiciel Concepteur : interface Svelte (`src/`) et commandes Rust (`src-tauri/`) |

## Pour les développeurs

Prérequis : [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22, et sous Linux les bibliothèques système de Tauri (voir `.github/workflows/tests.yml`).

```sh
# Tests du cœur et des commandes
cargo test

# Lancer le Concepteur en mode développement
cd apps/concepteur
npm install
npm run tauri dev

# Fabriquer l'installeur (setup.exe sous Windows, .dmg sous macOS, AppImage sous Linux)
npm run tauri build
```

Au premier lancement, le Concepteur crée une base vide `banque-qcm.db` dans le dossier de données de l'utilisateur. Les boutons « Ouvrir une base… » et « Nouvelle base… » permettent d'en choisir une autre ; la dernière base ouverte est rouverte au démarrage suivant.
