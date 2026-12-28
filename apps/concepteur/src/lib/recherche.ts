// Recherche par mots clés dans les questions.
//
// Une recherche est une suite de groupes reliés par OU ; dans un groupe, tous les termes
// doivent être présents (ET). `boucle while | "pour chaque"` se lit donc :
// (boucle ET while) OU « pour chaque ».

/** Séparateurs proposés dans les réglages ; le premier est celui par défaut. */
export const SEPARATEURS = ["|", ";", ",", "/"] as const;
export const SEPARATEUR_DEFAUT: string = SEPARATEURS[0];

/** Où chercher les mots clés. */
export type Portee = "tout" | "enonce" | "propositions";

export interface Terme {
  /** Texte tel que saisi, sans les guillemets. */
  texte: string;
  expression: boolean;
}

/** Groupes reliés par OU ; les termes d'un groupe sont reliés par ET. */
export type Requete = Terme[][];

const OUVRANTS = '"“«';
const FERMANTS = '"”»';

/** Minuscules, sans accents, espaces et retours à la ligne réduits à une espace. */
export function normaliser(texte: string): string {
  return texte
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase()
    .replace(/œ/g, "oe")
    .replace(/æ/g, "ae")
    .replace(/’/g, "'")
    .replace(/\s+/g, " ")
    .trim();
}

/**
 * Lit une recherche. Le séparateur et le mot OU (en majuscules) séparent les groupes ;
 * un espace ou le mot ET relie les termes. Entre guillemets, tout est pris tel quel.
 * Un guillemet n'est spécial qu'au début d'un terme : `class="menu"` se cherche tel quel.
 */
export function analyser(saisie: string, separateur: string = SEPARATEUR_DEFAUT): Requete {
  const groupes: Requete = [[]];
  const ajouter = (texte: string, expression: boolean) => {
    if (normaliser(texte)) groupes[groupes.length - 1].push({ texte: texte.trim(), expression });
  };
  const finDeTerme = (c: string | undefined) => c === undefined || c === separateur || /\s/.test(c);

  let i = 0;
  while (i < saisie.length) {
    const c = saisie[i];
    if (c === separateur) {
      groupes.push([]);
      i++;
    } else if (/\s/.test(c)) {
      i++;
    } else if (OUVRANTS.includes(c)) {
      // L'expression finit au guillemet suivi d'une fin de terme, ou à la fin de la saisie.
      let fin = i + 1;
      while (fin < saisie.length && !(FERMANTS.includes(saisie[fin]) && finDeTerme(saisie[fin + 1]))) fin++;
      ajouter(saisie.slice(i + 1, fin), true);
      i = fin + 1;
    } else {
      let fin = i;
      while (!finDeTerme(saisie[fin])) fin++;
      const mot = saisie.slice(i, fin);
      if (mot === "OU") groupes.push([]);
      else if (mot !== "ET") ajouter(mot, false);
      i = fin;
    }
  }
  return groupes.filter((g) => g.length > 0);
}

/** La recherche en toutes lettres, pour montrer comment elle a été comprise. */
export function decrire(requete: Requete): string {
  return requete
    .map((groupe) => {
      const termes = groupe.map((t) => (t.expression ? `« ${t.texte} »` : t.texte)).join(" ET ");
      return groupe.length > 1 && requete.length > 1 ? `(${termes})` : termes;
    })
    .join(" OU ");
}

/** Texte d'une question prêt à être comparé, selon la portée choisie. */
export function texteCherchable(q: { enonce: string; propositions: string[] }, portee: Portee): string {
  const champs = [
    ...(portee === "propositions" ? [] : [q.enonce]),
    ...(portee === "enonce" ? [] : q.propositions),
  ];
  // Le retour à la ligne, absent des textes normalisés, empêche une expression de
  // déborder d'une proposition sur la suivante.
  return champs.map(normaliser).join("\n");
}

/** `texte` vient de `texteCherchable`. Une requête vide ne correspond à rien. */
export function correspond(texte: string, requete: Requete): boolean {
  return requete.some((groupe) => groupe.every((t) => texte.includes(normaliser(t.texte))));
}
