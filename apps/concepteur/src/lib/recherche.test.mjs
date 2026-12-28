import assert from "node:assert/strict";
import test from "node:test";
import { analyser, correspond, decrire, texteCherchable } from "./recherche.ts";

const q = {
  enonce: "Quelle requête affiche les clients ?\n\nSELECT nom\n  FROM client;",
  propositions: ["Une boucle while", "Une boucle for", 'La balise <a class="menu">'],
};
const trouve = (saisie, portee = "tout", separateur = "|") =>
  correspond(texteCherchable(q, portee), analyser(saisie, separateur));

test("le séparateur et OU relient des alternatives", () => {
  assert.ok(trouve("absent | boucle"));
  assert.ok(trouve("absent OU boucle"));
  assert.ok(!trouve("absent | introuvable"));
});

test("l'espace et ET exigent tous les mots, dans n'importe quel ordre", () => {
  assert.ok(trouve("while requête"));
  assert.ok(trouve("while ET requête"));
  assert.ok(!trouve("while absent"));
  assert.ok(trouve("while absent | boucle for"));
});

test("une expression entre guillemets est cherchée telle quelle", () => {
  assert.ok(trouve('"boucle while"'));
  assert.ok(!trouve('"while boucle"'));
  assert.ok(trouve("« boucle for »"));
  assert.deepEqual(analyser('"a | b"'), [[{ texte: "a | b", expression: true }]]);
  assert.deepEqual(analyser('"ET"'), [[{ texte: "ET", expression: true }]]);
});

test("une expression ne déborde pas d'une proposition sur la suivante", () => {
  assert.ok(!trouve('"while une boucle"'));
});

test("majuscules, accents et retours à la ligne sont ignorés", () => {
  assert.ok(trouve("REQUETE"));
  assert.ok(trouve('"select nom from client"'));
});

test("un guillemet au milieu d'un mot fait partie du mot", () => {
  assert.ok(trouve('class="menu"'));
  assert.ok(!trouve('class="autre"'));
});

test("la portée limite la recherche", () => {
  assert.ok(!trouve("boucle", "enonce"));
  assert.ok(trouve("boucle", "propositions"));
  assert.ok(!trouve("clients", "propositions"));
});

test("un autre séparateur rend « | » ordinaire", () => {
  assert.ok(trouve("absent ; boucle", "tout", ";"));
  assert.ok(!trouve("absent | boucle", "tout", ";"));
});

test("les saisies vides ou incomplètes ne donnent aucun terme en trop", () => {
  for (const s of ["", "  ", "|", " | | ", '"', '""', "OU", "ET"]) assert.deepEqual(analyser(s), [], s);
  assert.equal(analyser("| boucle |").length, 1);
  assert.ok(trouve('"boucle wh'));
});

test("la recherche est décrite en toutes lettres", () => {
  assert.equal(decrire(analyser('boucle while | "pour chaque"')), "(boucle ET while) OU « pour chaque »");
  assert.equal(decrire(analyser("a b")), "a ET b");
});
