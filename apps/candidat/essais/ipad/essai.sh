#!/bin/bash
# Essai de bout en bout du Candidat sur un iPad simulé (macOS, Xcode et XcodeGen) :
#   apps/candidat/essais/ipad/essai.sh "QCM Candidat.app" "iPad (A16)" dossier-des-captures
set -euo pipefail
APPLI=$1 MODELE=$2
mkdir -p "$3"
CAPTURES=$(cd "$3" && pwd)
ICI=$(cd "$(dirname "$0")" && pwd)
OUTIL=(cargo run -q -p qcm-paquet --example essai_android --)

ipad=$(xcrun simctl create essai-qcm "$MODELE")
trap 'xcrun simctl delete "$ipad"' EXIT
xcrun simctl bootstatus "$ipad" -b >/dev/null
# En français, comme sur le terrain ; pris en compte au redémarrage.
xcrun simctl spawn "$ipad" defaults write "Apple Global Domain" AppleLanguages -array fr-FR
xcrun simctl spawn "$ipad" defaults write "Apple Global Domain" AppleLocale fr_FR
xcrun simctl shutdown "$ipad"
defaults write com.apple.iphonesimulator ConnectHardwareKeyboard -bool false
xcrun simctl bootstatus "$ipad" -b >/dev/null

xcrun simctl install "$ipad" "$APPLI"
documents=$(xcrun simctl get_app_container "$ipad" fr.qcm.candidat data)/Documents
mkdir -p "$documents"
"${OUTIL[@]}" creer /tmp/essai
cp /tmp/essai/*.qcmp "$documents/"

(cd "$ICI" && xcodegen -q)
# Le tout premier lancement peut dépasser le délai de XCTest sur un appareil simulé froid.
xcrun simctl launch "$ipad" fr.qcm.candidat
sleep 15
xcrun simctl terminate "$ipad" fr.qcm.candidat

essayer() {
  TEST_RUNNER_CAPTURES="$CAPTURES" xcodebuild test -quiet -project "$ICI/EssaiCandidat.xcodeproj" \
    -scheme EssaiCandidat -destination "id=$ipad" -derivedDataPath /tmp/essai-xcode \
    CODE_SIGNING_ALLOWED=NO
}
# Sur un Mac chargé, XCTest renonce parfois avant même d'ouvrir l'application : dans ce seul cas,
# sans capture de l'accueil, on recommence une fois.
jamais_ouverte() {
  [ ! -f "$CAPTURES/01-accueil.png" ] || return 1
  ! ls "$CAPTURES"/echec*.txt >/dev/null 2>&1 || grep -q "Failed to launch" "$CAPTURES"/echec*.txt || return 1
  rm -f "$CAPTURES"/echec*
}
essayer || { jamais_ouverte && essayer; } || { cat "$CAPTURES/echec.txt"; exit 1; }

# La copie, prise dans le dossier visible depuis Fichiers, se corrige comme dans le Concepteur.
copies=("$documents/Copies QCM/"*.qcmr)
[ ${#copies[@]} -eq 1 ]
resultat=$("${OUTIL[@]}" corriger /tmp/essai/examen.corrige "${copies[0]}")
echo "Correction : $resultat"
[ "$resultat" = "Dupont Léa : 2 / 2" ]
echo "Essai iPad réussi"
