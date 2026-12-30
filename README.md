# Gestion de QCM

Logiciel de gestion de QCM en deux parties :

- **Concepteur** (Windows, Linux, Android 10 et plus, iOS et iPadOS 16.4 et plus) : crée, modifie et supprime les questions, génère les PDF remplissables et exporte un paquet chiffré pour les candidats.
- **Candidat** (Windows 10 et 11, Linux, Android 10 et plus, iPadOS 16.4 et plus, hors ligne) : propose des séries de questions à partir du paquet chiffré, sans pouvoir le déchiffrer ni l'exporter.

Technologies : Tauri 2, Rust, SQLite, Svelte. Tout est open source.

## Organisation du code

| Dossier | Contenu |
| --- | --- |
| `crates/qcm-core` | Cœur commun : modèle des questions, règles de cohérence, base SQLite, tirage sans doublon, déroulement d'une série (correction immédiate ou à la fin, chronomètre), score « tout ou rien » |
| `crates/qcm-paquet` | Paquet `.qcmp` pour le logiciel Candidat : protégé par un mot de passe (Argon2id), chaque énoncé et chaque correction chiffré à part (AES-256-GCM), fichier scellé contre toute modification (HMAC-SHA256), paquet « examen » sans aucune bonne réponse, copies d'examen chiffrées |
| `crates/qcm-pdf` | Sujet PDF à remplir (en-tête avec logo, champs Nom / Prénom / Date, boutons et cases à cocher), corrigé, lecture d'un sujet rempli pour le noter |
| `crates/qcm-interface` | Objets JSON communs aux deux logiciels |
| `apps/concepteur` | Logiciel Concepteur : interface Svelte (`src/`) et commandes Rust (`src-tauri/`) |
| `apps/candidat` | Logiciel Candidat : séries d'entraînement, examen avec copie chiffrée, historique |
| `apps/commun` | Écrans partagés : déroulement d'une série, lecteur de sons et de vidéos, résultat, confirmation |

## Pour les développeurs

Prérequis : [Rust](https://rustup.rs), [Node.js](https://nodejs.org) 22, et sous Linux les bibliothèques système de Tauri (voir `.github/workflows/tests.yml`).

```sh
# Tests du cœur et des commandes
cargo test

# Tests de la recherche par mots clés (après npm install)
npm test --workspaces --if-present

# Dépendances des interfaces (à la racine du dépôt)
npm install

# Lancer le Concepteur ou le Candidat en mode développement
cd apps/concepteur && npm run tauri dev
cd apps/candidat && npm run tauri dev

# Fabriquer l'installeur (setup.exe sous Windows ; .deb, .rpm et AppImage sous Linux)
npm run tauri build
```

Au premier lancement, le Concepteur crée une base vide `banque-qcm.db` dans le dossier de données de l'utilisateur. Plusieurs bases peuvent être ouvertes en même temps (`bases-ouvertes.json` dans le dossier de configuration les retient d'une session à l'autre) :

- chaque base reçoit un numéro tiré au hasard et retenu dans la base (paramètre `uid_base`) ; l'interface ne voit que des identifiants globaux `numéro << 32 | identifiant`, qui restent valables pour corriger un sujet PDF plus tard ;
- les domaines de même nom ne font qu'un ; les tirages (essai, PDF, paquets) puisent dans toutes les bases ouvertes, une question de même énoncé n'étant prise qu'une fois ;
- la base de travail reçoit les nouveaux domaines, l'historique des paquets et l'en-tête des PDF.

L'aide de chaque logiciel (bouton en forme de bouée) est écrite en Markdown dans `apps/concepteur/src/aide.md` et `apps/candidat/src/aide.md`.

Sous Windows, les deux installeurs s'installent sans compte administrateur, pour le compte Windows qui les lance.

Sur téléphone et tablette, les applications n'ont pas accès aux dossiers (`src-tauri/src/fichiers.rs`, `src/lib/fichiers.svelte.ts`) :

- les bases vivent dans l'application ; on en importe une copie avec le sélecteur de fichiers, et on envoie une copie par le partage du système ;
- les sujets PDF, les paquets et les copies de bases sont rangés dans `Documents/QCM Concepteur` sous Android, et dans le dossier de l'application visible depuis Fichiers sous iOS ;
- la présentation « petit écran » (classe `petit` sur `<html>`, styles dans `src/petit.css`) est choisie d'office sous 960 px de large, ou imposée dans les réglages.

## Réglages du Concepteur

La roue dentée en haut à droite ouvre les réglages :

- **Affichage** (téléphone et tablette) : automatique, petit écran ou grand écran ;
- **Base de travail** : ouvrir une autre base, en créer une, ou déplacer la base de travail dans un autre dossier ;
- **En-tête des sujets PDF** : organisme, titre, consignes et logo, enregistrés dans la base ;
- **Dossiers par défaut** pour les PDF, les bases et les paquets, retenus pour l'ordinateur (`reglages.json` dans le dossier de configuration) ;
- **Recherche de questions** : signe qui relie les mots clés par OU (`|` par défaut), retenu pour l'ordinateur ;
- **Fusionner des bases** dans une nouvelle : les domaines de même nom sont regroupés, une question identique (même domaine, même énoncé, mêmes propositions) n'est reprise qu'une fois, et une question de même énoncé mais différente est gardée et signalée « à vérifier » ;
- **Diviser la base de travail** : une nouvelle base par domaine, ou une base avec une sélection de domaines et de niveaux.

Les bases d'origine ne sont jamais modifiées : chaque fusion ou division écrit de nouveaux fichiers, et refuse d'écraser un fichier existant.

## Polices des PDF

Les sujets PDF intègrent les polices Liberation Sans (normale et grasse, `crates/qcm-pdf/polices`), sous licence SIL Open Font License 1.1 et de mêmes dimensions qu'Arial : le sujet s'affiche et s'imprime à l'identique sur tous les postes, y compris le texte saisi dans les champs Nom, Prénom et Date.

## Paquets protégés par mot de passe

L'onglet « Paquet candidat » du Concepteur exporte les paquets chiffrés et vérifie un paquet comme le ferait le logiciel Candidat.

1. Le concepteur choisit un **mot de passe** (8 caractères au moins) en exportant le paquet.
2. Le formateur installe le logiciel Candidat (installeur unique, le même pour tous), puis le paquet : « Installer un paquet… », et il saisit le mot de passe une fois sur chaque poste. Les candidats ne le connaissent pas.
3. Le mot de passe n'est pas conservé sur le poste : seule la clé qui en découle l'est, à côté du paquet (sous Windows dans `C:\ProgramData\QCM Candidat`, commun à tous les comptes).
4. À la fin d'un examen, la copie est enregistrée chiffrée dans `Documents\Copies QCM` ; le formateur la corrige dans le Concepteur (« Corriger des copies… ») sans ressaisir le mot de passe, grâce au paquet d'examen enregistré dans la base.

Un mot de passe oublié ne peut pas être retrouvé : il faut alors exporter un nouveau paquet.

Ce que garantit le paquet : sans le mot de passe, il est illisible ; une modification d'un seul octet le fait refuser ; un paquet « examen » ne contient aucune bonne réponse. Limites assumées : quelqu'un qui connaît le mot de passe peut fabriquer un faux paquet ; une personne compétente qui a accès au poste peut, avec la clé conservée et ce code source, lire les énoncés d'un paquet installé, et les corrections d'un paquet « entraînement ». Pour une épreuve, utilisez un paquet « examen ».

## Sons et vidéos

Une question et chacune de ses propositions peuvent porter des sons et des vidéos (`crates/qcm-core/src/media.rs`), rangés dans la table `media` de la base (schéma 3 ; une base plus ancienne est convertie à l'ouverture, et ne s'ouvre plus ensuite avec un Concepteur antérieur à la version 0.8). Dans un paquet, chaque média est chiffré à part et déchiffré seulement quand on l'écoute (format 4) ; un paquet sans média garde le format 3, lisible par les Candidats plus anciens. Les noms des fichiers ne sont pas transmis : ils pourraient donner la réponse.

Sous Linux, la lecture passe par GStreamer : `gstreamer1.0-plugins-good` et `gstreamer1.0-libav` sont recommandés par les paquets `.deb`, et leurs équivalents par les `.rpm`.

## Fabriquer le logiciel Candidat

`cd apps/candidat && npm run tauri build` (sous Windows) produit l'installeur `QCM Candidat_…_x64-setup.exe`. Il ne contient aucun secret : celui que produit GitHub Actions convient à tout le monde.

## Versions Android

Chaque logiciel a son projet Android dans `src-tauri/gen/android`. Deux classes y sont écrites à la main : `MainActivity.kt` (marges de l'écran) et `CopiesPlugin.kt` (Candidat : copies d'examen dans `Documents/Copies QCM`, partage) ou `PartagePlugin.kt` (Concepteur : sujets, paquets et bases dans `Documents/QCM Concepteur`, partage). Les applications ne demandent aucune permission, pas même l'accès à Internet.

GitHub Actions (`.github/workflows/android.yml`) fabrique les APK et les essaie de bout en bout sur un téléphone et une tablette simulés (`apps/*/essais/android.py`). Pour le fabriquer soi-même, avec le SDK et le NDK Android :

```sh
cd apps/candidat && npm run tauri android build -- --apk --target aarch64 armv7 x86_64
```

Un APK doit être signé pour s'installer, et toujours avec la même clé : sinon Android refuse la mise à jour. La clé n'est jamais dans le dépôt. GitHub Actions la lit dans deux secrets, `ANDROID_CLE_BASE64` (fichier PKCS12 en base64, alias `qcm`) et `ANDROID_CLE_MOT_DE_PASSE`. Sans eux, l'APK produit porte le suffixe `non-signe` et doit être signé avec `apksigner` avant de publier la release.
