## Nouveautés de la version 0.5

- **Modifier plusieurs questions à la fois** dans le Concepteur : cochez des questions dans la liste, ou « Tout sélectionner » après avoir filtré, puis changez leur domaine, leur niveau ou les deux. La modification peut être annulée.
- **Candidat pour Android**, sur téléphone et tablette : mêmes paquets, même mot de passe, mêmes copies d'examen que sous Windows et Linux, toujours sans Internet.
- L'écran du Candidat s'adapte aux petites fenêtres et aux écrans tactiles.

## Nouveautés de la version 0.4

- **Numéro de question** : dans le Concepteur, chaque question porte son numéro d'ordre dans sa base. Il s'affiche dans la liste, filtrée ou non, et en haut de la question en cours de modification. Supprimer une question renumérote les suivantes, sans gêner la correction des sujets PDF et des copies d'examen déjà produits.
- **Retirer une base de la liste** : le bouton **Retirer…** permet de cocher une ou plusieurs bases, et la croix **×** de chaque ligne est plus grande. Les fichiers sont conservés, et « Annuler le retrait » remet la base dans la liste.

Les bases existantes sont numérotées automatiquement et restent utilisables avec la version 0.3.

## Nouveautés de la version 0.3

- **Filtres de la liste des questions** dans le Concepteur : par domaine, par base et par niveau (un ou plusieurs), à combiner librement.
- **Recherche par mots clés** dans l'énoncé, les propositions ou les deux : un espace veut dire ET, `|` veut dire OU, et les guillemets cherchent une expression exacte. Exemple : `boucle while | "pour chaque"`.
- **Mots clés interdits** : un second champ, écrit de la même façon, masque les questions qui les contiennent.
- **Réglage** : le signe `|` peut être remplacé par `;`, `,` ou `/`.

Les bases de questions et les paquets de la version 0.2 restent compatibles.

## Windows (10 et 11)

| Fichier | Pour qui |
|---|---|
| `QCM Concepteur_0.5.0_x64-setup.exe` | Les formateurs qui rédigent les questions |
| `QCM Candidat_0.5.0_x64-setup.exe` | Les postes des candidats (sans Internet) |

Double-cliquez sur l'installeur : il contient tout ce qu'il faut, aucun téléchargement pendant l'installation.

## Linux

| Fichier | Distributions |
|---|---|
| `…_amd64.deb` | Ubuntu 22.04 et plus récent, Debian 12, Linux Mint 21 et plus récent : double-cliquez, puis « Installer » |
| `….x86_64.rpm` | Fedora, openSUSE : double-cliquez, puis « Installer » |
| `…_amd64.AppImage` | Toutes les autres : clic droit, « Propriétés », cochez « Autoriser l'exécution comme un programme », puis double-cliquez |

Chaque fichier existe pour le Concepteur et pour le Candidat. Après l'installation, « QCM Concepteur » et « QCM Candidat » apparaissent dans le menu des applications.

## Android (10 et plus, téléphone et tablette)

Le fichier `QCM.Candidat_0.5.0_android.apk` contient le Candidat seulement. Copiez-le sur l'appareil, touchez-le, puis acceptez l'installation depuis cette source quand Android le demande. Copiez aussi le paquet `.qcmp` : le formateur l'installe avec son mot de passe. Les copies d'examen sont enregistrées dans `Documents/Copies QCM`.

## Ce que contient cette version

- Concepteur : questions par domaine et par niveau, images, bilan, essai « comme un candidat », sujets PDF à remplir et leur correction, export de paquets chiffrés.
- Candidat : séries tirées au hasard (domaine, niveaux, nombre de questions), entraînement ou examen, chronomètre, historique.
- Paquets protégés par un mot de passe choisi à l'export et saisi une fois par le formateur sur chaque poste. Les copies d'examen sont chiffrées et corrigées dans le Concepteur.
- Séries d'un seul type de questions : toutes, réponse unique seulement ou réponses multiples seulement. Le candidat choisit en entraînement ; le Concepteur l'impose dans un paquet d'examen.
- Réglages du Concepteur (roue dentée) : en-tête des PDF, base ouverte, dossiers par défaut, fusion de plusieurs bases en une nouvelle, division d'une base par domaine ou par sélection.
- Sujets PDF avec polices intégrées (Liberation Sans) : affichage identique sur tous les postes.
- Sous Windows, installation sans compte administrateur, pour le compte Windows qui lance l'installeur. Sur un poste à plusieurs comptes, installez le Candidat sous chaque compte qui doit l'utiliser ; le paquet installé, lui, est commun à tous les comptes.

Les installeurs ne sont pas signés numériquement : Windows peut afficher « Windows a protégé votre ordinateur ». Cliquez sur « Informations complémentaires » puis « Exécuter quand même ».
