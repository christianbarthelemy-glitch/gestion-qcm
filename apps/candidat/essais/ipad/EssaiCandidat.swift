import XCTest

/// Essai de bout en bout du Candidat sur iPad, comme un candidat : installation d'un paquet,
/// entraînement, examen, partage de la copie. Lancé par essai.sh ; l'iPad est en français.
final class EssaiCandidat: XCTestCase {
    let app = XCUIApplication(bundleIdentifier: "fr.qcm.candidat")
    let captures = URL(fileURLWithPath: ProcessInfo.processInfo.environment["CAPTURES"]!)
    let motDePasse = "essai-android"

    override func setUp() {
        continueAfterFailure = false
    }

    /// Seule la première erreur compte : décrire une application arrêtée en provoque une autre.
    var echec = false

    override func record(_ issue: XCTIssue) {
        if !echec {
            echec = true
            capture("echec")
            let ecran = app.state == .runningForeground ? app.debugDescription : "application arrêtée"
            try? "\(issue.compactDescription)\n\(ecran)"
                .write(to: captures.appendingPathComponent("echec.txt"), atomically: true, encoding: .utf8)
        }
        super.record(issue)
    }

    func capture(_ nom: String) {
        Thread.sleep(forTimeInterval: 1)
        let image = XCUIScreen.main.screenshot().pngRepresentation
        try? image.write(to: captures.appendingPathComponent("\(nom).png"))
    }

    /// Premier élément dont le libellé contient ce texte.
    func element(_ texte: String, _ type: XCUIElement.ElementType = .any) -> XCUIElement {
        app.descendants(matching: type)
            .matching(NSPredicate(format: "label CONTAINS %@", texte)).firstMatch
    }

    func trouver(_ texte: String, delai: TimeInterval = 20) {
        XCTAssert(element(texte).waitForExistence(timeout: delai), "« \(texte) » n'est pas à l'écran")
    }

    func toucher(_ texte: String, _ type: XCUIElement.ElementType = .button) {
        let e = element(texte, type)
        XCTAssert(e.waitForExistence(timeout: 20), "« \(texte) » n'est pas à l'écran")
        e.tap()
    }

    /// Touche le champ et attend le clavier, lent à venir sur un appareil simulé chargé.
    func ouvrirClavier(_ champ: XCUIElement) {
        for _ in 0..<4 {
            champ.tap()
            if app.keyboards.firstMatch.waitForExistence(timeout: 5) { return }
        }
    }

    func points(_ champ: XCUIElement, _ nombre: Int) -> Bool {
        for _ in 0..<15 {
            if (champ.value as? String ?? "").count == nombre { return true }
            Thread.sleep(forTimeInterval: 1)
        }
        return false
    }

    func valider(_ motDePasse: String) {
        let champ = app.secureTextFields.firstMatch
        XCTAssert(champ.waitForExistence(timeout: 20), "le mot de passe n'est pas demandé")
        let installer = app.buttons["Installer"]
        // Sur un Mac chargé, les lettres arrivent avec du retard ou se perdent : on attend autant de
        // points que de lettres, et on recommence s'il en manque.
        for _ in 0..<4 {
            ouvrirClavier(champ)
            champ.typeText(motDePasse)
            if points(champ, motDePasse.count) { break }
            let ecrits = (champ.value as? String ?? "").count
            champ.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: ecrits))
        }
        installer.tap()
    }

    /// Touche le premier de ces éléments qui est à l'écran et pas déjà choisi. Tout se lit sur une
    /// seule photo de l'écran : pendant une animation, l'élément peut disparaître d'un appel à l'autre.
    func avancer(_ etapes: [XCUIElement]) {
        let ecran = app.frame
        for e in etapes {
            guard e.exists, let photo = try? e.snapshot(), !photo.isSelected else { continue }
            let milieu = CGPoint(x: photo.frame.midX, y: photo.frame.midY)
            guard photo.frame.width > 1, ecran.contains(milieu) else { continue }
            app.coordinate(withNormalizedOffset: .zero)
                .withOffset(CGVector(dx: milieu.x - ecran.minX, dy: milieu.y - ecran.minY)).tap()
            return
        }
    }

    /// Le paquet est dans le dossier de l'application : Sur mon iPad › QCM Candidat.
    func choisir(_ fichier: String, bouton: String) {
        toucher(bouton)
        let paquet = element(fichier, .cell)
        // Le sélecteur met parfois plusieurs secondes à apparaître : on avance d'une étape par tour.
        let etapes = [element("QCM Candidat", .cell), element("Sur mon iPad", .cell)]
        for _ in 0..<20 where !paquet.waitForExistence(timeout: 4) {
            avancer(etapes)
        }
        XCTAssert(paquet.waitForExistence(timeout: 10), "\(fichier) n'est pas dans le sélecteur")
        capture("selecteur-\(fichier)")
        paquet.tap()
        if !app.secureTextFields.firstMatch.waitForExistence(timeout: 10) {
            let ouvrir = app.buttons["Ouvrir"]
            if ouvrir.exists { ouvrir.tap() }
        }
    }

    /// Répond juste aux deux questions, tirées dans un ordre quelconque.
    func repondre() {
        var questions = [["Un routeur"], ["Il affiche trois lignes", "Il commence à zéro"]]
        while !questions.isEmpty {
            let i = questions.firstIndex { element($0[0]).waitForExistence(timeout: 5) }
            XCTAssertNotNil(i, "aucune question à l'écran")
            for bonne in questions.remove(at: i!) { toucher(bonne, .staticText) }
            if !questions.isEmpty { toucher("Suivante") }
        }
    }

    func testCandidat() {
        // 1. Accueil, mauvais puis bon mot de passe.
        app.launch()
        trouver("Aucun paquet de questions installé", delai: 60)
        capture("01-accueil")
        choisir("entrainement", bouton: "Installer un paquet")
        valider("mauvais-mot-de-passe")
        trouver("ot de passe incorrect", delai: 30)
        capture("02-mauvais-mot-de-passe")
        valider(motDePasse)
        trouver("Paquet n° 1 installé", delai: 30)
        capture("03-paquet-installe")

        // 2. Le paquet se rouvre tout seul ; entraînement complet.
        app.terminate()
        app.launch()
        toucher("Commencer")
        trouver("Question 1 sur 2")
        capture("04-question")
        XCUIDevice.shared.orientation = .landscapeLeft
        capture("05-question-paysage")
        repondre()
        toucher("Remettre la série")
        trouver("2 / 2")
        capture("06-resultat")
        XCUIDevice.shared.orientation = .portrait

        // 3. Examen : identité, copie enregistrée et partagée.
        choisir("examen", bouton: "Installer un autre paquet")
        valider(motDePasse)
        trouver("Paquet n° 1 installé", delai: 30)
        let nom = app.textFields.element(boundBy: 0)
        ouvrirClavier(nom)
        nom.typeText("Dupont")
        let prenom = app.textFields.element(boundBy: 1)
        prenom.tap()
        prenom.typeText("Léa")
        capture("07-examen")
        toucher("Commencer")
        trouver("Question 1 sur 2")
        repondre()
        toucher("Remettre la série")
        trouver("Copie enregistrée")
        trouver("Sur mon iPad")
        capture("08-copie-enregistree")
        toucher("Envoyer la copie")
        let partage = app.otherElements["ActivityListView"]
        XCTAssert(partage.waitForExistence(timeout: 20), "la feuille de partage doit s'ouvrir")
        capture("09-partage")
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.03, dy: 0.95)).tap()
        XCTAssert(partage.waitForNonExistence(timeout: 10), "la feuille de partage doit se fermer")
        toucher("Terminé")
        toucher("Mes résultats")
        trouver("copie remise")
        capture("10-historique")

        // 4. Vidéo et son : lecture, avance, pause, arrêt.
        choisir("medias", bouton: "Installer un autre paquet")
        valider(motDePasse)
        trouver("Paquet n° 1 installé", delai: 30)
        toucher("S'entraîner")
        toucher("Commencer")
        trouver("Une mire")
        toucher("Lire : Vidéo")
        trouver("/ 0:20")
        capture("11-video")
        toucher("Avancer de 10 secondes")
        toucher("Mettre en pause : Vidéo")
        // Dix secondes d'avance et au moins une de lecture.
        XCTAssert(element("0:1").exists, "la vidéo n'a pas avancé")
        capture("12-video-avancee")
        toucher("Lire : Son de la proposition")
        Thread.sleep(forTimeInterval: 2)
        toucher("Mettre en pause : Son de la proposition")
        capture("13-son")
        XCTAssertFalse(element("ne sait pas lire").exists, "le son ou la vidéo ne se lit pas")
        toucher("Une mire", .staticText)
        toucher("Remettre la série")
        trouver("1 / 1")
    }
}
