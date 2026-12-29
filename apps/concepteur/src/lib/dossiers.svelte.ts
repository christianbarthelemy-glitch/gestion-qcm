// Réglages retenus pour ce poste : dossiers proposés par défaut dans les fenêtres « Ouvrir »
// et « Enregistrer », séparateur des mots clés.
import { reglages, type ReglagesPoste } from "./api";

export const dossiers = $state<ReglagesPoste>({ dossier_pdf: null, dossier_bases: null, dossier_paquets: null, separateur_recherche: null, affichage: null });

export async function chargerDossiers() {
  try {
    Object.assign(dossiers, await reglages.lire());
  } catch {
    // Sans réglages, les fenêtres s'ouvrent à l'emplacement choisi par le système.
  }
}

/** Chemin proposé : `nom` dans le dossier, ou le dossier seul. */
export function proposer(dossier: string | null, nom?: string): string | undefined {
  if (!dossier) return nom;
  if (!nom) return dossier;
  const separateur = dossier.includes("\\") ? "\\" : "/";
  return dossier.endsWith(separateur) ? dossier + nom : dossier + separateur + nom;
}
