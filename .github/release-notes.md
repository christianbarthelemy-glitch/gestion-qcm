## Nouveautés de la version 0.8

- **Sons et vidéos** : une question et chacune de ses réponses peuvent avoir un son ou une vidéo. Le Candidat les joue avec lecture, pause, arrêt, recul et avance de 10 secondes, curseur de position et vidéo agrandie. Formats conseillés : MP3, M4A et MP4 (H.264), 100 Mo au plus par fichier.
- **Choix des questions d'un paquet** : les mêmes filtres et la même liste à cocher que dans l'onglet « Questions », et un bouton « Aucun domaine » pour partir de zéro.
- **Correction** : le logo et l'en-tête des sujets PDF sont enregistrés aussitôt et retrouvés à la session suivante, même avec plusieurs bases ouvertes.

À savoir : une base ouverte avec la version 0.8 ne s'ouvre plus avec les versions précédentes du Concepteur ; mettez à jour tous les postes des formateurs. Les paquets avec un son ou une vidéo demandent le Candidat 0.8 ; les autres paquets restent lisibles par les versions précédentes.

## Nouveautés de la version 0.7

- **Concepteur pour Android, iPhone et iPad** : rédiger et retrouver les questions, essayer une série, créer et corriger des sujets PDF, exporter des paquets et corriger des copies, sans Internet. Les bases s'importent et s'envoient par le partage de l'appareil ; ce sont les mêmes fichiers `.db` que sur ordinateur.
- **Réglage « Affichage »** sur ces appareils : automatique, petit écran (tout sur une colonne, pour un téléphone tenu debout) ou grand écran (comme sur ordinateur).
- **Photos trop lourdes** : une photo JPEG de plus de 5 Mo est réduite au lieu d'être refusée.
- Au retour d'une question, la liste se replace sur elle.

## Nouveautés de la version 0.6

- **Candidat pour iPad** : mêmes paquets, même mot de passe, mêmes copies d'examen que sur les autres appareils, toujours sans Internet.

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
| `QCM Concepteur_0.8.0_x64-setup.exe` | Les formateurs qui rédigent les questions |
| `QCM Candidat_0.8.0_x64-setup.exe` | Les postes des candidats (sans Internet) |

Double-cliquez sur l'installeur : il contient tout ce qu'il faut, aucun téléchargement pendant l'installation.

## Linux

| Fichier | Distributions |
|---|---|
| `…_amd64.deb` | Ubuntu 22.04 et plus récent, Debian 12, Linux Mint 21 et plus récent : double-cliquez, puis « Installer » |
| `….x86_64.rpm` | Fedora, openSUSE : double-cliquez, puis « Installer » |
| `…_amd64.AppImage` | Toutes les autres : clic droit, « Propriétés », cochez « Autoriser l'exécution comme un programme », puis double-cliquez |

Chaque fichier existe pour le Concepteur et pour le Candidat. Si un son ou une vidéo ne se lit pas, installez `gstreamer1.0-libav` (Ubuntu, Debian, Mint) ou `gstreamer1-plugin-libav` (Fedora). Après l'installation, « QCM Concepteur » et « QCM Candidat » apparaissent dans le menu des applications.

## Android (10 et plus, téléphone et tablette)

| Fichier | Pour qui |
|---|---|
| `QCM.Concepteur_0.8.0_android.apk` | Les formateurs qui rédigent les questions (icône verte) |
| `QCM.Candidat_0.8.0_android.apk` | Les candidats (icône bleue) |

Copiez le fichier sur l'appareil, touchez-le, puis acceptez l'installation depuis cette source quand Android le demande. Les sujets et les paquets du Concepteur sont enregistrés dans `Documents/QCM Concepteur`. Pour le Candidat, copiez aussi le paquet `.qcmp` : le formateur l'installe avec son mot de passe. Les copies d'examen sont enregistrées dans `Documents/Copies QCM`.

## iPhone et iPad (iOS et iPadOS 16.4 et plus)

| Fichier | Pour qui |
|---|---|
| `QCM.Concepteur_0.8.0_iphone-ipad.ipa` | Les formateurs, sur iPhone et iPad (icône verte) |
| `QCM.Candidat_0.8.0_ipad.ipa` | Les candidats, sur iPad (icône bleue) |

Ces fichiers ne sont pas signés : installez-les par câble depuis un ordinateur avec [iloader](https://iloader.app) et un compte Apple. Une application fonctionne un an avec un compte développeur payant, sept jours avec un compte gratuit ; il suffit ensuite de la réinstaller par-dessus, sans la supprimer.

1. Reliez l'appareil à l'ordinateur, touchez « Se fier », puis connectez iloader à votre compte Apple.
2. Dans iloader, choisissez « Importer IPA » et sélectionnez le fichier.
3. Sur l'appareil, activez Réglages › Confidentialité et sécurité › Mode développeur ; il redémarre.
4. Pour le Candidat, copiez le paquet `.qcmp` sur l'iPad : le formateur l'installe avec son mot de passe. Les copies d'examen sont dans Fichiers, sous `Sur mon iPad › QCM Candidat › Copies QCM`.

## Ce que contient cette version

- Concepteur : questions par domaine et par niveau, images, bilan, essai « comme un candidat », sujets PDF à remplir et leur correction, export de paquets chiffrés.
- Candidat : séries tirées au hasard (domaine, niveaux, nombre de questions), entraînement ou examen, chronomètre, historique.
- Paquets protégés par un mot de passe choisi à l'export et saisi une fois par le formateur sur chaque poste. Les copies d'examen sont chiffrées et corrigées dans le Concepteur.
- Séries d'un seul type de questions : toutes, réponse unique seulement ou réponses multiples seulement. Le candidat choisit en entraînement ; le Concepteur l'impose dans un paquet d'examen.
- Réglages du Concepteur (roue dentée) : en-tête des PDF, base ouverte, dossiers par défaut, fusion de plusieurs bases en une nouvelle, division d'une base par domaine ou par sélection.
- Sujets PDF avec polices intégrées (Liberation Sans) : affichage identique sur tous les postes.
- Sous Windows, installation sans compte administrateur, pour le compte Windows qui lance l'installeur. Sur un poste à plusieurs comptes, installez le Candidat sous chaque compte qui doit l'utiliser ; le paquet installé, lui, est commun à tous les comptes.

Les installeurs ne sont pas signés numériquement : Windows peut afficher « Windows a protégé votre ordinateur ». Cliquez sur « Informations complémentaires » puis « Exécuter quand même ».
