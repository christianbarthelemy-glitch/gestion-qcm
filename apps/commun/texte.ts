/** Un paragraphe d'énoncé, de proposition ou d'explication. */
export interface Bloc {
  texte: string;
  /** Affiché en police à chasse fixe, avec ses retours à la ligne et son indentation. */
  code: boolean;
}

/**
 * Découpe un texte en paragraphes, séparés par une ligne vide. Un paragraphe de plusieurs
 * lignes, ou dont une ligne commence par une espace ou une tabulation, est du code.
 * Même règle que `blocs` dans crates/qcm-pdf/src/texte.rs.
 */
export function blocs(texte: string): Bloc[] {
  const normalise = texte.replace(/\r\n?/g, "\n").replace(/\t/g, "    ");
  return normalise
    .split(/\n[ \t]*\n/)
    .map((p) => p.replace(/^(?:[ \t]*\n)+/, "").replace(/\s+$/, ""))
    .filter((p) => p.trim() !== "")
    .map((p) => ({ texte: p, code: p.includes("\n") || /^[ \t]/.test(p) }));
}

/** Vrai si le texte contient au moins un paragraphe de code. */
export function contientCode(texte: string | null | undefined): boolean {
  return !!texte && blocs(texte).some((b) => b.code);
}
