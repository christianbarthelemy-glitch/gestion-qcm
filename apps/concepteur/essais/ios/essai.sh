#!/bin/bash
# Essai de bout en bout du Concepteur sur un appareil simulé (macOS, Xcode et XcodeGen) :
#   apps/concepteur/essais/ios/essai.sh "QCM Concepteur.app" "iPhone 17" dossier-des-captures
set -euo pipefail
APPLI=$1 MODELE=$2
mkdir -p "$3"
CAPTURES=$(cd "$3" && pwd)
ICI=$(cd "$(dirname "$0")" && pwd)
OUTIL=(cargo run -q -p qcm-paquet --example essai_android --)

appareil=$(xcrun simctl create essai-qcm "$MODELE")
trap 'xcrun simctl delete "$appareil"' EXIT
xcrun simctl bootstatus "$appareil" -b >/dev/null
# En français, comme sur le terrain ; pris en compte au redémarrage.
xcrun simctl spawn "$appareil" defaults write "Apple Global Domain" AppleLanguages -array fr-FR
xcrun simctl spawn "$appareil" defaults write "Apple Global Domain" AppleLocale fr_FR
xcrun simctl shutdown "$appareil"
defaults write com.apple.iphonesimulator ConnectHardwareKeyboard -bool false
xcrun simctl bootstatus "$appareil" -b >/dev/null

xcrun simctl install "$appareil" "$APPLI"
documents=$(xcrun simctl get_app_container "$appareil" fr.qcm.concepteur data)/Documents
mkdir -p "$documents"
"${OUTIL[@]}" base "$documents/essai-import.db"

# Le tout premier lancement peut dépasser le délai de XCTest sur un appareil simulé froid.
xcrun simctl launch "$appareil" fr.qcm.concepteur
sleep 15
xcrun simctl terminate "$appareil" fr.qcm.concepteur

# Après un échec : l'écran, puis ce que l'application a écrit et les rapports d'arrêt.
expliquer() {
  cat "$CAPTURES"/echec-*.txt || true
  echo "--- journal de l'application"
  xcrun simctl spawn "$appareil" log show --last 10m --style compact \
    --predicate 'process == "QCM Concepteur" AND (messageType == error OR messageType == fault)' | tail -40 || true
  echo "--- rapports d'arrêt"
  find ~/Library/Logs/DiagnosticReports -name 'QCM*' -print -exec head -c 12000 {} \; || true
  echo "--- nouveau lancement"
  xcrun simctl launch --console --terminate-running-process "$appareil" fr.qcm.concepteur &
  sleep 15
  kill $! || true
}

(cd "$ICI" && xcodegen -q)
essayer() {
  TEST_RUNNER_CAPTURES="$CAPTURES" xcodebuild test -quiet -project "$ICI/EssaiConcepteur.xcodeproj" \
    -scheme EssaiConcepteur -destination "id=$appareil" -derivedDataPath /tmp/essai-xcode \
    CODE_SIGNING_ALLOWED=NO
}
# Sur un Mac chargé, XCTest renonce parfois avant même d'ouvrir l'application : dans ce seul cas,
# sans capture de l'accueil, on recommence une fois.
jamais_ouverte() {
  [ ! -f "$CAPTURES/01-accueil.png" ] || return 1
  ! ls "$CAPTURES"/echec*.txt >/dev/null 2>&1 || grep -q "Failed to launch" "$CAPTURES"/echec*.txt || return 1
  rm -f "$CAPTURES"/echec*
}
essayer || { jamais_ouverte && essayer; } || { expliquer; exit 1; }

# Les fichiers produits, pris dans le dossier visible depuis Fichiers.
ls -R "$documents"
[ -f "$documents/Bases/essai-import.db" ]
sujets=("$documents/Sujets PDF/"*.pdf)
[ ${#sujets[@]} -eq 2 ]
resultat=$("${OUTIL[@]}" verifier "$documents/Paquets/"*.qcmp)
echo "Paquet : $resultat"
[ "$resultat" = "3 questions" ]
echo "Essai $MODELE réussi"
