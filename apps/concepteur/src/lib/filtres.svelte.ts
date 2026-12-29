// Filtres de la liste des questions, gardés quand on ouvre une question ou un autre onglet.
import { SvelteSet } from "svelte/reactivity";
import type { Portee } from "./recherche";

const VIDES = {
  /** Numéro de la base ; `null` : toutes les bases ouvertes. */
  base: null as number | null,
  /** Niveaux à afficher ; vide : tous. */
  niveaux: [] as number[],
  inactives: true,
  avec: "",
  sans: "",
  portee: "tout" as Portee,
};

export const filtres = $state({ ...VIDES });

export function effacerFiltres() {
  Object.assign(filtres, VIDES, { niveaux: [] });
}

/** Dernière question ouverte : la liste s'y replace au retour. */
export const derniere = $state<{ id: number | null }>({ id: null });

/** Identifiants des questions cochées dans la liste, gardés quand on ouvre une question. */
export const selection = new SvelteSet<number>();
