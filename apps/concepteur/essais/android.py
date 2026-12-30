"""Essai de bout en bout du Concepteur Android, sur un appareil ou un émulateur, sans réseau.

Pilote l'APK livré par l'accessibilité d'Android (pip install uiautomator2), comme un formateur :
import d'une base, nouvelle question, sujet PDF, paquet, fusion de bases, réglage de l'affichage.

    python apps/concepteur/essais/android.py concepteur.apk dossier-des-captures

L'APK peut avoir été signé avec n'importe quelle clé. L'appareil doit être en anglais.
"""

import re
import subprocess
import sys
import time
from pathlib import Path

import uiautomator2 as u2

APK, CAPTURES = sys.argv[1], Path(sys.argv[2])
APPLI = "fr.qcm.concepteur"
MOT_DE_PASSE = "essai-android"
DOCUMENTS = "/sdcard/Documents/QCM Concepteur"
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
        assert "QCM" not in alerte.get_text(), "le Concepteur ne répond plus"
        d(text="Wait").click_exists(timeout=2)


def chercher(texte, exact=False):
    """Dernier élément à l'écran qui porte ce texte : une fenêtre passe avant la page dessous.

    Un bouton passe avant un texte qui le cite (« Bases et domaines », « Envoyer une copie… »).
    « Liste » et « Bases et domaines » sont des boutons à deux états, d'où « ToggleButton ».
    """
    for classe in ({"classNameMatches": r"android\.widget\.(Toggle)?Button"}, {}):
        for critere in ("text", "description") if exact else ("textContains", "descriptionContains"):
            elements = d(**{critere: texte}, **classe)
            if elements.count:
                return elements[elements.count - 1]
    return None


def trouver(texte, delai=20, exact=False):
    debut, relance = time.time(), False
    while time.time() < debut + delai or not relance:
        element = chercher(texte, exact)
        if element:
            return element
        ecarter_alerte_systeme()
        time.sleep(0.5)
        # Android garde parfois une ancienne description de la page web : l'outil la relit.
        if not relance and time.time() > debut + delai / 2:
            relance = True
            print("(description de l'écran relue)", flush=True)
            d.reset_uiautomator()
            if d.app_current()["package"] == APPLI:
                d.press("home")
                time.sleep(1)
                d.app_start(APPLI)
                time.sleep(2)
            debut = time.time() - delai / 2
    raise AssertionError(f"« {texte} » n'est pas à l'écran")


def zone():
    """Haut et bas de la partie qui défile, sans les barres du logiciel."""
    hauteur = d.window_size()[1]
    return hauteur * 0.24, hauteur * 0.84


def amener(texte, exact=False, sens="up"):
    """Fait défiler la page jusqu'à ce que l'élément soit bien visible."""
    haut, bas = zone()
    precedent = None
    for _ in range(25):
        element = chercher(texte, exact)
        if element:
            try:
                b = element.info["bounds"]
            except u2.exceptions.UiObjectNotFoundError:
                continue
            milieu = (b["top"] + b["bottom"]) / 2
            if b["bottom"] - b["top"] > 20 and haut < milieu < bas:
                return element
            # En bout de page, l'élément ne bouge plus : il suffit qu'il soit au-dessus du bord.
            if milieu == precedent and haut / 2 < milieu < d.window_size()[1] * 0.94:
                return element
            precedent = milieu
            if b["bottom"] - b["top"] > 20:
                sens = "up" if milieu >= bas else "down"
        d.swipe_ext(sens, scale=0.4)
        time.sleep(1)
    raise AssertionError(f"« {texte} » reste introuvable en faisant défiler")


def toucher(texte, delai=20, exact=False):
    # Pendant une animation, l'élément trouvé peut disparaître avant d'être touché.
    for reste in (2, 1, 0):
        try:
            trouver(texte, delai, exact).click()
            break
        except (u2.exceptions.RPCError, u2.exceptions.UiObjectNotFoundError):
            if reste == 0:
                raise
            time.sleep(1)
    time.sleep(0.8)


def capture(nom):
    time.sleep(1)
    d.screenshot(str(CAPTURES / f"{nom}.png"))
    print("✓", nom, flush=True)


def fermer_clavier():
    if "mInputShown=true" in adb("shell", "dumpsys", "input_method"):
        d.press("back")
        time.sleep(1)


def centre(element):
    b = element.info["bounds"]
    return (b["left"] + b["right"]) // 2, (b["top"] + b["bottom"]) // 2


def saisir(champ, texte):
    """Remplit un champ, donné par son élément ou par sa position."""
    # Le texte passe par le presse-papiers et peut se perdre si le clavier n'est pas encore prêt.
    # Le champ n'est cherché qu'une fois : rempli, il ne porte plus le texte qui l'a fait trouver.
    x, y = champ if isinstance(champ, tuple) else centre(champ)
    d.click(x, y)
    for _ in range(4):
        time.sleep(1)
        d.send_keys(texte, clear=True)
        time.sleep(1)
        actif = d(className="android.widget.EditText", focused=True)
        ecrit = actif.get_text() or "" if actif.exists else ""
        # Un champ vide donne parfois son texte d'aide ; un mot de passe se lit en points.
        if texte in ecrit or set(ecrit) == {"•"}:
            fermer_clavier()
            return
        ecarter_alerte_systeme()
        # Le clavier a pu faire défiler la page : on ne touche de nouveau qu'une fois rangé.
        if not actif.exists:
            fermer_clavier()
            d.click(x, y)
    raise AssertionError(f"« {texte} » n'a pas pu être saisi ; le champ contient « {ecrit} »")


def champ_apres(libelle, exact=False):
    """Position du champ de saisie à droite de ce libellé, sinon du premier en dessous."""
    b = amener(libelle, exact).info["bounds"]
    haut = b["top"]
    champs = d(className="android.widget.EditText")
    positions = [centre(champs[i]) for i in range(champs.count)]
    # L'étiquette peut englober son champ, d'où la comparaison avec son bord gauche.
    a_droite = [(x, y) for x, y in positions if haut <= y <= b["bottom"] and x > b["left"]]
    if a_droite:
        return min(a_droite)
    apres = [(y, x) for x, y in positions if y > haut]
    assert apres, f"aucun champ après « {libelle} »"
    y, x = min(apres)
    return x, y


def champ_au_dessus(position):
    """Position du champ de saisie juste au-dessus de celui-ci."""
    champs = d(className="android.widget.EditText")
    avant = [(y, x) for x, y in (centre(champs[i]) for i in range(champs.count)) if y < position[1]]
    assert avant, "aucun champ au-dessus"
    y, x = max(avant)
    return x, y


def nommer(nom, bouton="Enregistrer"):
    """Fenêtre qui demande le nom d'un fichier : son champ est le dernier de la page."""
    trouver("Nom", exact=True)
    time.sleep(2)  # le clavier s'ouvre et déplace la fenêtre
    champs = d(className="android.widget.EditText")
    saisir(champs[champs.count - 1], nom)
    toucher(bouton, exact=True)


def toucher_si_present(delai, **selecteur):
    # Le volet du sélecteur glisse : l'élément trouvé peut disparaître avant d'être touché.
    try:
        d(**selecteur).click_exists(timeout=delai)
    except (u2.exceptions.RPCError, u2.exceptions.UiObjectNotFoundError):
        time.sleep(1)


def choisir_dans_android(fichier):
    """Sélecteur de fichiers du système, ouvert sur les fichiers récents ou un dossier."""
    for _ in range(6):
        if d(textContains=fichier).wait(timeout=5):
            break
        ecarter_alerte_systeme()
        if not d(text="Downloads").exists:
            toucher_si_present(1, description="Show roots")
        toucher_si_present(3, text="Downloads")
    toucher(fichier)
    for _ in range(4):
        if d.app_current()["package"] == APPLI:
            return
        toucher_si_present(2, textMatches="(?i)open|select")
        if d.app_current()["package"] != APPLI:
            toucher_si_present(2, textContains=fichier)
        time.sleep(2)
    raise AssertionError("le sélecteur de fichiers est resté ouvert")


def onglet(nom):
    toucher(nom if petit else {"Paquet": "Paquet candidat"}.get(nom, nom), exact=True)


def partager_puis_revenir(bouton, nom):
    toucher(bouton)
    time.sleep(3)
    assert d.app_current()["package"] != APPLI, "le partage d'Android doit s'ouvrir"
    capture(nom)
    d.press("back")
    trouver("Envoyer")


def fichiers(dossier):
    liste = adb("shell", f"ls -1 '{DOCUMENTS}/{dossier}'", verifier=False)
    return [f for f in liste.splitlines() if f]


def essai():
    global petit
    # 1. Premier lancement : une base vide, prête à servir.
    d.app_start(APPLI)
    trouver("Toutes les questions", 60)
    petit = bool(d(text="Bases et domaines").exists)  # sinon relu à chaque usage
    print("Présentation :", "petit écran" if petit else "grand écran")
    capture("01-accueil")

    # 2. Import d'une base reçue.
    if petit:
        toucher("Bases et domaines")
    toucher("Ouvrir…")
    trouver("Toutes les bases de cet appareil sont déjà ouvertes")
    toucher("Importer un fichier")
    choisir_dans_android("essai-import.db")
    trouver("Réseaux", 30)
    capture("02-bases")
    if petit:
        toucher("Liste", exact=True)
    trouver("Quel appareil relie plusieurs réseaux")
    capture("03-liste")

    # 3. Modifier une question ; « Retour » demande avant de fermer.
    toucher("Quel appareil relie plusieurs réseaux")
    trouver("Modifier la question n° 1")
    capture("04-question")
    d.press("back")
    trouver("Fermer sans enregistrer ?")
    capture("05-retour")
    toucher("Fermer", exact=True)
    trouver("Toutes les questions")

    # 4. Nouvelle question.
    toucher("Nouvelle question")
    trouver("Propositions (2 sur 8")  # la liste a aussi un choix « Énoncé et propositions »
    # Texte exact : la recherche ignore les majuscules et trouverait « + Image pour l'énoncé ».
    saisir(champ_apres("Énoncé", exact=True), "Question du telephone")
    for lettre, texte in (("A", "Oui"), ("B", "Non")):
        # L'étiquette du champ n'est pas lue par toutes les versions : il suit le bouton « Retirer ».
        saisir(champ_apres(f"Retirer la proposition {lettre}"), texte)
    capture("06-nouvelle-question")
    toucher("Enregistrer", exact=True)
    amener("Question du telephone")
    capture("07-liste-completee")

    # 5. Les bases ouvertes sont retrouvées au démarrage suivant.
    d.app_stop(APPLI)
    d.app_start(APPLI)
    trouver("Quel appareil relie plusieurs réseaux", 60)

    # 6. Sujet PDF : tirage, nom, dossier Documents, partage, puis correction du fichier.
    onglet("PDF")
    saisir(champ_apres("Nombre de questions"), "3")
    toucher("Tirer les questions")
    amener("Créer le sujet et le corrigé")
    capture("08-ordre")
    toucher("Créer le sujet et le corrigé")
    nommer("Sujet du mobile")
    trouver("Sujet de 3 questions enregistré", 30)
    capture("09-sujet")
    assert fichiers("Sujets PDF") == ["Sujet du mobile-corrige.pdf", "Sujet du mobile.pdf"], fichiers("Sujets PDF")
    partager_puis_revenir("Envoyer le sujet", "10-partage")
    adb("pull", f"{DOCUMENTS}/Sujets PDF/Sujet du mobile.pdf", "/tmp/essai/sujet.pdf")
    assert Path("/tmp/essai/sujet.pdf").read_bytes().startswith(b"%PDF")
    adb("push", "/tmp/essai/sujet.pdf", "/sdcard/Download/rendu.pdf")
    amener("Corriger des PDF…").click()
    choisir_dans_android("rendu.pdf")
    amener("0 / 3")
    assert chercher("rendu.pdf"), "le nom du fichier corrigé doit s'afficher"
    capture("11-correction")

    # 7. Paquet pour le Candidat, relu avec le code du Candidat.
    onglet("Paquet")
    # Le titre du cadre s'appelle aussi « Mot de passe » : on part du second champ.
    saisir(champ_au_dessus(champ_apres("Confirmation", exact=True)), MOT_DE_PASSE)
    saisir(champ_apres("Confirmation", exact=True), MOT_DE_PASSE)
    # Aucun domaine, puis tous : le paquet doit bien contenir les trois questions.
    amener("Aucun domaine").click()
    time.sleep(1)
    capture("12-aucun-domaine")
    amener("Tous les domaines").click()
    time.sleep(1)
    amener("Exporter le paquet n° 1").click()
    nommer("Paquet du mobile")
    trouver("Paquet n° 1 enregistré", 60)
    capture("12-paquet")
    assert fichiers("Paquets") == ["Paquet du mobile.qcmp"], fichiers("Paquets")
    adb("pull", f"{DOCUMENTS}/Paquets/Paquet du mobile.qcmp", "/tmp/essai/mobile.qcmp")
    resultat = outil("verifier", "/tmp/essai/mobile.qcmp")
    assert resultat == "3 questions", resultat

    # 8. Réglages : affichage, envoi d'une base, fusion.
    toucher("Réglages", exact=True)
    trouver("Affichage")
    capture("13-reglages")
    toucher("Grand écran")
    time.sleep(2)
    capture("14-grand-ecran")
    toucher("Petit écran")
    trouver("Paquet", exact=True)
    petit = True
    toucher("Questions", exact=True)
    trouver("Bases et domaines")
    capture("15-petit-ecran")
    toucher("Réglages", exact=True)
    toucher("Automatique")
    amener("Envoyer une copie").click()
    time.sleep(4)
    assert d.app_current()["package"] != APPLI, "le partage d'Android doit s'ouvrir"
    d.press("back")
    trouver("Base enregistrée dans", 30)
    assert fichiers("Bases") == ["essai-import.db"], fichiers("Bases")
    amener("Fusionner des bases…").click()
    trouver("Bases à fusionner")
    toucher("banque-qcm", exact=True)
    toucher("essai-import", exact=True)
    capture("16-fusion")
    toucher("Continuer")
    nommer("Tout")
    trouver("Nouvelle base créée : 3 questions", 30)
    capture("17-fusion-faite")

    permissions = adb("shell", "dumpsys", "package", APPLI)
    assert "android.permission.INTERNET" not in permissions


Path("/tmp/essai").mkdir(exist_ok=True)
outil("base", "/tmp/essai/essai-import.db")
adb("uninstall", APPLI, verifier=False)
adb("install", APK)
# La mémoire partagée n'est montée que quelques secondes après le démarrage de l'appareil.
adb("shell", "for i in $(seq 60); do [ -d /sdcard/Download ] && break; sleep 1; done")
adb("shell", f"rm -rf '{DOCUMENTS}'")
adb("push", "/tmp/essai/essai-import.db", "/sdcard/Download/")
adb("shell", "svc wifi disable; svc data disable")
# Pas d'alerte « … isn't responding » par-dessus l'application : le réglage n'est relu qu'à un
# changement de configuration, d'où l'aller-retour par le thème sombre.
adb("shell", "settings put global hide_error_dialogs 1; cmd uimode night yes; cmd uimode night no")
adb("logcat", "-c")
d = u2.connect()
d.settings["wait_timeout"] = 20
petit = True
try:
    essai()
except BaseException:
    d.screenshot(str(CAPTURES / "echec.png"))
    ecran = d.dump_hierarchy()
    (CAPTURES / "echec.xml").write_text(ecran)
    print("À l'écran :", *re.findall(r'(?:text|content-desc)="([^"]+)"', ecran), sep="\n  ")
    # L'image et la description diffèrent parfois : de quoi savoir laquelle est en retard.
    print("WebView :", *re.findall(r"Current WebView.*", adb("shell", "dumpsys", "webviewupdate")))
    d.stop_uiautomator()
    adb("shell", "uiautomator", "dump", "/sdcard/ecran.xml", verifier=False)
    print("Relevé par Android :", *re.findall(r'(?:text|content-desc)="([^"]+)"',
          adb("shell", "cat", "/sdcard/ecran.xml", verifier=False)), sep=" | ")
    (CAPTURES / "echec.log").write_text(adb("logcat", "-d"))
    raise
print("Essai Android réussi")
