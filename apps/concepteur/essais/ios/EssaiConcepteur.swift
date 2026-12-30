import XCTest

/// Essai de bout en bout du Concepteur, comme un formateur : import d'une base, question, sujet
/// PDF, paquet, réglage de l'affichage. Lancé par essai.sh ; l'appareil est en français, debout.
final class EssaiConcepteur: XCTestCase {
    let app = XCUIApplication(bundleIdentifier: "fr.qcm.concepteur")
    let captures = URL(fileURLWithPath: ProcessInfo.processInfo.environment["CAPTURES"]!)
    let motDePasse = "essai-android"

    override func setUp() {
        continueAfterFailure = false
    }

    /// Seule la première erreur compte : décrire une application arrêtée en provoque une autre.
    var echec = false
    var partie: String { name.filter { $0.isLetter || $0.isNumber } }

    override func record(_ issue: XCTIssue) {
        if !echec {
            echec = true
            capture("echec-\(partie)")
            let etat = app.state
            let ecran = etat == .runningForeground ? app.debugDescription : "application arrêtée"
            try? "\(issue.compactDescription)\nétat \(etat.rawValue)\n\(ecran)"
                .write(to: captures.appendingPathComponent("echec-\(partie).txt"), atomically: true, encoding: .utf8)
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
        // Un bouton à deux états (« Liste », « Bases et domaines ») peut être un interrupteur.
        let types: [XCUIElement.ElementType] = type == .button ? [.button, .toggle, .switch] : [type]
        let filtre = type == .any
            ? NSPredicate(format: "label CONTAINS %@", texte)
            : NSPredicate(format: "label CONTAINS %@ AND elementType IN %@", texte, types.map { $0.rawValue })
        return app.descendants(matching: .any).matching(filtre).firstMatch
    }

    func trouver(_ texte: String, delai: TimeInterval = 20) {
        XCTAssert(element(texte).waitForExistence(timeout: delai), "« \(texte) » n'est pas à l'écran")
    }

    /// Fait défiler jusqu'à l'élément s'il est plus bas, puis le touche.
    func toucher(_ texte: String, _ type: XCUIElement.ElementType = .button) {
        let e = element(texte, type)
        XCTAssert(e.waitForExistence(timeout: 20), "« \(texte) » n'est pas à l'écran")
        amener(e)
        e.tap()
    }

    func amener(_ e: XCUIElement, bas: CGFloat = 0.93) {
        let ecran = app.frame
        var avant: CGFloat = -1
        for _ in 0..<20 {
            let y = e.frame.midY
            let visible = y > ecran.height * 0.12 && y < ecran.height * 0.93 && e.isHittable
            // En fin de page, l'élément ne monte plus : il reste où il est.
            if visible && (y < ecran.height * bas || abs(y - avant) < 2) { return }
            avant = y
            let haut = y < ecran.height * 0.5
            let de = app.coordinate(withNormalizedOffset: CGVector(dx: 0.03, dy: haut ? 0.3 : 0.5))
            let vers = app.coordinate(withNormalizedOffset: CGVector(dx: 0.03, dy: haut ? 0.5 : 0.3))
            de.press(forDuration: 0.05, thenDragTo: vers)
        }
    }

    /// Champs dans l'ordre de l'écran : XCTest les donne dans un ordre qui n'est pas celui de la page.
    func deHautEnBas(_ champs: XCUIElementQuery, auMoins nombre: Int) -> [XCUIElement] {
        XCTAssert(champs.element(boundBy: nombre - 1).waitForExistence(timeout: 20), "moins de \(nombre) champs à l'écran")
        var places: [(champ: XCUIElement, x: CGFloat, y: CGFloat)] = []
        for champ in champs.allElementsBoundByIndex {
            let cadre: CGRect = champ.frame
            places.append((champ: champ, x: cadre.minX, y: cadre.midY))
        }
        places.sort { (a, b) -> Bool in
            let ecart: CGFloat = a.y - b.y
            if abs(ecart) > 8 { return ecart < 0 }
            return a.x < b.x
        }
        return places.map { (place) -> XCUIElement in place.champ }
    }

    /// Touche le champ et attend le clavier, lent à venir sur un appareil simulé chargé.
    func ouvrirClavier(_ champ: XCUIElement) {
        for _ in 0..<4 {
            // Au bout du champ : le curseur se place ainsi après le texte déjà écrit.
            champ.coordinate(withNormalizedOffset: CGVector(dx: 0.92, dy: 0.5)).tap()
            if app.keyboards.firstMatch.waitForExistence(timeout: 5), actif(champ) { return }
        }
    }

    /// Le clavier peut être resté ouvert pour un autre champ.
    func actif(_ champ: XCUIElement) -> Bool {
        for _ in 0..<5 {
            if champ.value(forKey: "hasKeyboardFocus") as? Bool == true { return true }
            Thread.sleep(forTimeInterval: 1)
        }
        return false
    }

    func saisir(_ champ: XCUIElement, _ texte: String) {
        XCTAssert(champ.waitForExistence(timeout: 20), "champ introuvable pour « \(texte) »")
        // Assez haut pour ne pas toucher, à sa place, la barre « Enregistrer » fixée en bas.
        amener(champ, bas: 0.7)
        // Sur un Mac chargé, des frappes se perdent parfois en route : on recommence, comme on le
        // ferait à la main. Un mot de passe se lit en points, un par lettre.
        let secret = champ.elementType == .secureTextField
        func ecrit() -> Bool {
            let valeur = champ.value as? String ?? ""
            return secret ? valeur.count == texte.count : valeur == texte
        }
        for _ in 0..<3 {
            ouvrirClavier(champ)
            if let ancien = champ.value as? String, !ancien.isEmpty, ancien != champ.placeholderValue {
                champ.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: ancien.count))
            }
            champ.typeText(texte)
            for _ in 0..<20 where !ecrit() { Thread.sleep(forTimeInterval: 1) }
            if ecrit() { break }
        }
        XCTAssert(ecrit(), "« \(texte) » mal écrit : \(champ.value ?? "vide")")
        fermerClavier()
    }

    func fermerClavier() {
        for nom in ["OK", "Terminé", "Done"] {
            let ok = app.toolbars.buttons[nom]
            if ok.exists { ok.tap(); break }
        }
        if !app.keyboards.firstMatch.waitForNonExistence(timeout: 3) {
            // Toucher la marge de la page retire le clavier sans rien déclencher.
            app.coordinate(withNormalizedOffset: CGVector(dx: 0, dy: 0.3)).withOffset(CGVector(dx: 4, dy: 0)).tap()
            _ = app.keyboards.firstMatch.waitForNonExistence(timeout: 5)
        }
    }

    /// Fenêtre qui demande le nom d'un fichier, déjà rempli : on garde le nom proposé.
    func accepterNom(_ titre: String) {
        trouver(titre)
        capture("nom-\(titre)")
        let boutons = app.buttons.matching(NSPredicate(format: "label == 'Enregistrer'"))
        boutons.element(boundBy: boutons.count - 1).tap()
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

    /// Coche un bouton radio, par lui-même ou par son texte.
    func choisir(_ texte: String) {
        toucher(texte, element(texte, .radioButton).waitForExistence(timeout: 5) ? .radioButton : .staticText)
    }

    func fermerPartage(_ nom: String) {
        let partage = app.otherElements["ActivityListView"]
        XCTAssert(partage.waitForExistence(timeout: 20), "la feuille de partage doit s'ouvrir")
        // Entière et lisible, pas réduite à un coin de l'écran.
        let large = NSPredicate { _, _ in partage.exists && partage.frame.width >= 300 }
        let attente = XCTNSPredicateExpectation(predicate: large, object: nil)
        let etat = XCTWaiter().wait(for: [attente], timeout: 30)
        capture(nom)
        XCTAssertEqual(etat, .completed, "la feuille de partage doit être assez large")
        // La feuille s'ouvre et se referme lentement sur un Mac chargé : on insiste.
        for _ in 0..<4 {
            let fermer = app.buttons["header.closeButton"]
            if fermer.waitForExistence(timeout: 10) {
                avancer([fermer])
            } else {
                app.coordinate(withNormalizedOffset: CGVector(dx: 0.03, dy: 0.06)).tap()
            }
            if partage.waitForNonExistence(timeout: 20) { return }
        }
        XCTAssert(partage.waitForNonExistence(timeout: 10), "la feuille de partage doit se fermer")
    }

    /// Les parties se suivent sur les mêmes bases, dans l'ordre de leur nom ; l'échec de l'une
    /// n'empêche pas d'essayer les suivantes.
    func test1Questions() {
        // 1. Premier lancement, présentation « petit écran » choisie d'office.
        app.launch()
        trouver("Toutes les questions", delai: 60)
        capture("01-accueil")

        // 2. Import d'une base rangée dans le dossier de l'application.
        toucher("Bases et domaines")
        toucher("Ouvrir…")
        toucher("Importer un fichier")
        let base = element("essai-import", .cell)
        // Sur iPhone, le sélecteur s'ouvre sur « Récents » ; l'iPad montre déjà les emplacements.
        // Il met parfois plusieurs secondes à apparaître : on avance d'une étape à chaque tour.
        let etapes = [element("QCM Concepteur", .cell), element("Sur mon i", .cell), app.buttons["Explorer"]]
        for _ in 0..<20 where !base.waitForExistence(timeout: 4) {
            avancer(etapes)
        }
        XCTAssert(base.waitForExistence(timeout: 10), "la base n'est pas dans le sélecteur")
        capture("02-selecteur")
        base.tap()
        // La fenêtre du Concepteur, dessous, a aussi un bouton « Ouvrir », grisé.
        let ouvrir = app.buttons.matching(NSPredicate(format: "label == 'Ouvrir' AND enabled == true")).firstMatch
        if ouvrir.waitForExistence(timeout: 5) { ouvrir.tap() }
        trouver("Réseaux", delai: 30)
        capture("03-bases")
        toucher("Liste")
        trouver("Quel appareil relie plusieurs réseaux")
        capture("04-liste")

        // 3. Nouvelle question.
        toucher("Nouvelle question")
        for (rang, texte) in ["Question du mobile", "Oui", "Non"].enumerated() {
            saisir(deHautEnBas(app.textViews, auMoins: 3)[rang], texte)
        }
        capture("05-nouvelle-question")
        toucher("Enregistrer")
        trouver("Question du mobile")

        // 4. Les bases ouvertes sont retrouvées au démarrage suivant.
        app.terminate()
        app.launch()
        trouver("Quel appareil relie plusieurs réseaux", delai: 60)
    }

    func ouvrirSection(_ nom: String) {
        app.launch()
        trouver("Toutes les questions", delai: 60)
        toucher(nom)
    }

    func test2SujetPdf() {
        // 5. Sujet PDF et partage.
        ouvrirSection("PDF")
        saisir(deHautEnBas(app.textFields, auMoins: 3).last!, "3")
        toucher("Tirer les questions")
        toucher("Créer le sujet et le corrigé")
        accepterNom("Enregistrer le sujet")
        trouver("Sujet de 3 questions enregistré", delai: 30)
        trouver("Fichiers › Sur mon i")
        capture("06-sujet")
        toucher("Envoyer le sujet")
        fermerPartage("07-partage")
        // La feuille refermée ne doit rien laisser devant l'application.
        toucher("Questions")
        trouver("Toutes les questions")
    }

    func test3Paquet() {
        // 6. Paquet pour le Candidat.
        ouvrirSection("Paquet")
        // Aucun domaine, puis tous : le paquet doit bien contenir les trois questions.
        toucher("Aucun domaine")
        capture("08-aucun-domaine")
        toucher("Tous les domaines")
        saisir(deHautEnBas(app.secureTextFields, auMoins: 2)[0], motDePasse)
        saisir(deHautEnBas(app.secureTextFields, auMoins: 2)[1], motDePasse)
        toucher("Exporter le paquet n° 1")
        accepterNom("Enregistrer le paquet")
        trouver("Paquet n° 1 enregistré", delai: 60)
        capture("08-paquet")
    }

    func test4Affichage() {
        // 7. Réglage de l'affichage.
        ouvrirSection("Réglages")
        trouver("Affichage")
        capture("09-reglages")
        choisir("Grand écran")
        trouver("Tester comme un candidat")
        capture("10-grand-ecran")
        choisir("Automatique")
        capture("10-retour-automatique")
        XCTAssert(element("Tester comme un candidat").waitForNonExistence(timeout: 20))
        XCUIDevice.shared.orientation = .landscapeLeft
        toucher("Questions")
        capture("11-paysage")
        XCUIDevice.shared.orientation = .portrait
    }
}
