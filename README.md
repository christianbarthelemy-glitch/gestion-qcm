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

## Clés de l'organisation et paquets

L'onglet « Paquet candidat » du Concepteur crée les clés de l'organisation (une seule fois), exporte les paquets chiffrés et vérifie un paquet comme le ferait le logiciel Candidat.

- **Les clés secrètes** restent dans la base du Concepteur. « Sauvegarder les clés… » en fait une copie à ranger en lieu sûr : sans elle, une base perdue oblige à réinstaller tous les postes candidats.
- **« Clés pour le logiciel Candidat… »** écrit `cles-candidat.txt` : la clé de vérification et la clé de distribution, à intégrer au logiciel Candidat lors de sa fabrication. Ce fichier ne permet pas de fabriquer un paquet.

Ce que garantit le paquet : pris seul, il est illisible ; une modification d'un seul octet le fait refuser ; un paquet « examen » ne contient aucune bonne réponse. Limite assumée : une personne compétente qui désassemble le logiciel Candidat peut en extraire la clé de distribution et lire les énoncés d'un paquet « entraînement ». Pour une épreuve, utilisez un paquet « examen ».
