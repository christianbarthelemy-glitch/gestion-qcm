"""Essai de bout en bout du Candidat Android, sur un appareil ou un émulateur, sans réseau.

Pilote l'APK livré par l'accessibilité d'Android (pip install uiautomator2), comme un candidat :
installation d'un paquet, entraînement, examen, partage, puis correction de la copie avec le code
du Concepteur.

    python apps/candidat/essais/android.py candidat.apk dossier-des-captures

L'APK peut avoir été signé avec n'importe quelle clé. L'appareil doit être en anglais.
"""

import re
import subprocess
import sys
import time
from pathlib import Path

import uiautomator2 as u2

APK, CAPTURES = sys.argv[1], Path(sys.argv[2])
APPLI = "fr.qcm.candidat"
MOT_DE_PASSE = "essai-android"
CAPTURES.mkdir(parents=True, exist_ok=True)


def adb(*args, verifier=True):
    return subprocess.run(["adb", *args], check=verifier, capture_output=True, text=True).stdout


def outil(*args):
    commande = ["cargo", "run", "-q", "-p", "qcm-paquet", "--example", "essai_android", "--", *args]
    return subprocess.run(commande, check=True, capture_output=True, text=True).stdout.strip()


def ecarter_alerte_systeme():
    """Un émulateur lent signale parfois que son propre écran d'accueil ne répond pas."""
    alerte = d(textContains="isn't responding")
    if alerte.exists:
        assert "QCM" not in alerte.get_text(), "le Candidat ne répond plus"
        d(text="Wait").click_exists(timeout=2)


def trouver(texte, delai=20):
    """Premier élément visible dont le texte ou la description contient `texte`."""
    debut, relance = time.time(), False
    while time.time() < debut + delai or not relance:
        for critere in ("textContains", "descriptionContains"):
            element = d(**{critere: texte})
            if element.exists:
                return element
        ecarter_alerte_systeme()
        time.sleep(0.5)
        # Android garde parfois une ancienne description de la page web : l'outil la relit.
        if not relance and time.time() > debut + delai / 2:
            relance = True
            print("(description de l'écran relue)", flush=True)
            d.reset_uiautomator()
            debut = time.time() - delai / 2
    raise AssertionError(f"« {texte} » n'est pas à l'écran")


def absent(texte):
    time.sleep(1)
    return not (d(textContains=texte).exists or d(descriptionContains=texte).exists)


def toucher(texte, delai=20):
    # Pendant une animation, l'élément trouvé peut disparaître avant d'être touché.
    for reste in (2, 1, 0):
        try:
            trouver(texte, delai).click()
            break
        except (u2.exceptions.RPCError, u2.exceptions.UiObjectNotFoundError):
            if reste == 0:
                raise
            time.sleep(1)
    time.sleep(0.7)


def capture(nom):
    time.sleep(1)
    d.screenshot(str(CAPTURES / f"{nom}.png"))
    print("✓", nom, flush=True)


def saisir(champ, texte):
    # Le texte passe par le presse-papiers et peut se perdre si le clavier n'est pas encore prêt.
    for _ in range(4):
        ecarter_alerte_systeme()
        champ.click()
        time.sleep(1)
        d.send_keys(texte, clear=True)
        time.sleep(1)
        try:
            if champ.get_text():
                break
        except u2.exceptions.UiObjectNotFoundError:
            pass  # caché par une alerte du système, écartée au tour suivant


def valider_mot_de_passe(mot_de_passe):
    # Le dialogue est affiché par-dessus la page : son champ est le dernier.
    champs = d(className="android.widget.EditText")
    for _ in range(4):
        saisir(champs[champs.count - 1], mot_de_passe)
        if d(text="Installer", enabled=True).wait(timeout=3):
            break
    # Le clavier déplace le bouton : un toucher peut se perdre. Une fois l'envoi parti, le bouton
    # disparaît, ou reste grisé devant un champ vidé si le mot de passe est refusé.
    for _ in range(5):
        ecarter_alerte_systeme()
        parti = not d(text="Installer", enabled=True).click_exists(timeout=3)
        if parti and not d(textContains="isn't responding").exists:
            break
        time.sleep(2)


def toucher_si_present(delai, **selecteur):
    # Le volet du sélecteur glisse : l'élément trouvé peut disparaître avant d'être touché.
    try:
        d(**selecteur).click_exists(timeout=delai)
    except (u2.exceptions.RPCError, u2.exceptions.UiObjectNotFoundError):
        time.sleep(1)


def installer(bouton, fichier, mot_de_passe):
    toucher(bouton)
    # Le sélecteur s'ouvre sur les fichiers récents, parfois encore vides : on passe alors par
    # « Downloads », sans l'exiger, car la liste peut se remplir entre-temps.
    for _ in range(6):
        if d(textContains=fichier).wait(timeout=5):
            break
        ecarter_alerte_systeme()
        # Sur une tablette, la liste des emplacements est déjà affichée.
        if not d(text="Downloads").exists:
            toucher_si_present(1, description="Show roots")
        toucher_si_present(3, text="Downloads")
    # La liste se réorganise pendant son chargement : un toucher peut tomber à côté.
    toucher(fichier)
    for _ in range(5):
        if d(textContains="Mot de passe du paquet").wait(timeout=4):
            break
        if d(textContains=fichier).exists and d.app_current()["package"] != APPLI:
            toucher(fichier)
    trouver("Mot de passe du paquet")
    valider_mot_de_passe(mot_de_passe)


def repondre():
    """Répond juste aux deux questions, tirées dans un ordre quelconque.

    On les reconnaît à leurs propositions : les anciennes WebView ne signalent pas à
    l'accessibilité les textes modifiés sur place, comme « Question 2 sur 2 ».
    """
    questions = [["Un routeur"], ["Il affiche trois lignes", "Il commence à zéro"]]
    while questions:
        presente = None
        fin = time.time() + 20
        while presente is None:
            assert time.time() < fin, "aucune question à l'écran"
            presente = next((q for q in questions if not absent(q[0])), None)
        for bonne in presente:
            toucher(bonne)
        questions.remove(presente)
        if questions:
            toucher("Suivante")


def part_coloree():
    """Part de l'écran en couleurs vives : la mire en est pleine, l'application n'en a presque pas."""
    image = d.screenshot().convert("RGB").resize((200, 200))
    vifs = sum(max(p) > 200 and min(p) < 60 for p in image.getdata())
    return vifs / 40000


def essai():
    # 1. Accueil, mauvais puis bon mot de passe.
    d.app_start(APPLI)
    trouver("Aucun paquet de questions installé", 60)
    capture("01-accueil")
    installer("Installer un paquet", "entrainement.qcmp", "mauvais-mot-de-passe")
    trouver("ot de passe", 30)
    trouver("Annuler")
    capture("02-mauvais-mot-de-passe")
    valider_mot_de_passe(MOT_DE_PASSE)
    trouver("Paquet n° 1 installé", 30)
    capture("03-paquet-installe")

    # 2. Le paquet se rouvre tout seul ; entraînement complet.
    d.app_stop(APPLI)
    d.app_start(APPLI)
    toucher("Commencer", 60)
    trouver("Question 1 sur 2")
    capture("04-question")
    d.set_orientation("l")
    capture("05-question-autre-orientation")
    d.set_orientation("n")
    time.sleep(2)
    repondre()
    toucher("Remettre la série")
    trouver("2 / 2")
    capture("06-resultat")
    d.press("back")
    trouver("Commencer")

    # 3. Examen : identité, bouton Retour, copie enregistrée et partagée.
    installer("Installer un autre paquet", "examen.qcmp", MOT_DE_PASSE)
    trouver("Paquet n° 1 installé", 30)
    champs = d(className="android.widget.EditText")
    saisir(champs[0], "Dupont")
    saisir(champs[1], "Léa")
    d.hide_keyboard() if hasattr(d, "hide_keyboard") else d.press("back")
    capture("07-examen")
    toucher("Commencer")
    trouver("Question 1 sur 2")
    d.press("back")
    trouver("Abandonner la série ?")
    capture("08-retour-confirmation")
    d.press("back")
    assert absent("Abandonner la série ?"), "« Retour » doit fermer la confirmation"
    repondre()
    toucher("Remettre la série")
    trouver("Copie enregistrée")
    capture("09-copie-enregistree")
    toucher("Envoyer la copie")
    time.sleep(3)
    assert d.app_current()["package"] != APPLI, "le partage d'Android doit s'ouvrir"
    capture("10-partage")
    d.press("back")
    toucher("Terminé")
    toucher("Mes résultats")
    trouver("copie remise")
    capture("11-historique")

    # 4. La copie, prise dans Documents, se corrige avec le corrigé du Concepteur.
    copies = adb("shell", "ls '/sdcard/Documents/Copies QCM'").split()
    assert len(copies) == 1 and re.fullmatch(r"DUPONT-Léa-\d{8}-\d{6}\.qcmr", copies[0]), copies
    adb("pull", f"/sdcard/Documents/Copies QCM/{copies[0]}", "/tmp/essai/copie.qcmr")
    resultat = outil("corriger", "/tmp/essai/examen.corrige", "/tmp/essai/copie.qcmr")
    print("Correction :", resultat)
    assert resultat == "Dupont Léa : 2 / 2", resultat

    # 5. Vidéo et son : lecture, pause, avance, arrêt.
    installer("Installer un autre paquet", "medias.qcmp", MOT_DE_PASSE)
    trouver("Paquet n° 1 installé", 30)
    toucher("S'entraîner")
    toucher("Commencer")
    trouver("Une mire")
    assert part_coloree() < 0.02, "la vidéo ne doit pas encore s'afficher"
    toucher("Lire : Vidéo")
    time.sleep(4)
    capture("12-video")
    assert part_coloree() > 0.03, "la vidéo ne s'affiche pas"
    toucher("Avancer de 10 secondes")
    toucher("Mettre en pause : Vidéo")
    capture("13-video-avancee")
    toucher("Lire : Son de la proposition")
    time.sleep(2)
    toucher("Mettre en pause : Son de la proposition")
    capture("14-son")
    assert absent("ne sait pas lire"), "le son ou la vidéo ne se lit pas"
    toucher("Une mire")
    toucher("Remettre la série")
    trouver("1 / 1")

    permissions = adb("shell", "dumpsys", "package", APPLI)
    assert "android.permission.INTERNET" not in permissions


outil("creer", "/tmp/essai")
adb("uninstall", APPLI, verifier=False)
adb("install", APK)
# La mémoire partagée n'est montée que quelques secondes après le démarrage de l'appareil.
adb("shell", "for i in $(seq 60); do [ -d /sdcard/Download ] && break; sleep 1; done")
adb("shell", "rm -rf '/sdcard/Documents/Copies QCM'")
for paquet in ("entrainement", "examen", "medias"):
    adb("push", f"/tmp/essai/{paquet}.qcmp", "/sdcard/Download/")
adb("shell", "svc wifi disable; svc data disable")
# Pas d'alerte « … isn't responding » par-dessus l'application : le réglage n'est relu qu'à un
# changement de configuration, d'où l'aller-retour par le thème sombre.
adb("shell", "settings put global hide_error_dialogs 1; cmd uimode night yes; cmd uimode night no")
adb("logcat", "-c")
d = u2.connect()
d.settings["wait_timeout"] = 20
try:
    essai()
except BaseException:
    d.screenshot(str(CAPTURES / "echec.png"))
    ecran = d.dump_hierarchy()
    (CAPTURES / "echec.xml").write_text(ecran)
    print("À l'écran :", *re.findall(r'(?:text|content-desc)="([^"]+)"', ecran), sep="\n  ")
    (CAPTURES / "echec.log").write_text(adb("logcat", "-d"))
    raise
print("Essai Android réussi")
