// Filtres d'une liste de questions, gardés quand on ouvre une question ou un autre onglet.
// L'onglet « Questions » et le choix des questions d'un paquet ont chacun les leurs.
import { SvelteSet } from "svelte/reactivity";
import type { InfoBase, Resume } from "./api";
import { dossiers } from "./dossiers.svelte";
import { analyser, correspond, SEPARATEUR_DEFAUT, texteCherchable, type Portee } from "./recherche";

const vides = () => ({
  /** Numéro de la base ; `null` : toutes les bases ouvertes. */
  base: null as number | null,
  /** Niveaux à afficher ; vide : tous. */
  niveaux: [] as number[],
  inactives: true,
  avec: "",
  sans: "",
  portee: "tout" as Portee,
});
export type Filtres = ReturnType<typeof vides>;

export const filtres = $state(vides());

export function effacerFiltres(f: Filtres) {
  Object.assign(f, vides());
}

/** Dernière question ouverte : la liste s'y replace au retour. */
export const derniere = $state<{ id: number | null }>({ id: null });

/** Identifiants des questions cochées dans la liste, gardés quand on ouvre une question. */
export const selection = new SvelteSet<number>();

/** Questions choisies pour le prochain paquet, et les filtres qui servent à les trouver. */
export const idsPaquet = new SvelteSet<number>();
export const filtresPaquet = $state(vides());
export const choixPaquet = $state({
  domaine: null as number | null,
  /** Faux tant que rien n'a été coché ni décoché : toutes les questions sont choisies. */
  touche: false,
  /** N'afficher que les questions choisies. */
  seulementChoisies: false,
});

/** Applique des filtres à une liste de questions. */
export function creerRecherche(
  filtres: Filtres,
  source: () => { resumes: Resume[]; bases: InfoBase[]; domaine: number | null },
) {
  const resumes = $derived(source().resumes);
  const domaine = $derived(source().domaine);
  // Une base fermée ou un niveau disparu ne doit pas laisser un filtre invisible.
  const base = $derived(source().bases.some((b) => b.uid === filtres.base) ? filtres.base : null);
  const niveaux = $derived([...new Set(resumes.map((r) => r.niveau))].sort((a, b) => a - b));
  const niveauxChoisis = $derived(filtres.niveaux.filter((n) => niveaux.includes(n)));

  const separateur = $derived(dossiers.separateur_recherche ?? SEPARATEUR_DEFAUT);
  const avec = $derived(analyser(filtres.avec, separateur));
  const sans = $derived(analyser(filtres.sans, separateur));
  const textes = $derived(new Map(resumes.map((r) => [r.id, texteCherchable(r, filtres.portee)])));

  const visibles = $derived(
    resumes.filter((r) => {
      const texte = textes.get(r.id) ?? "";
      return (
        (domaine === null || r.domaine_id === domaine) &&
        (base === null || r.base_uid === base) &&
        (niveauxChoisis.length === 0 || niveauxChoisis.includes(r.niveau)) &&
        (filtres.inactives || r.active) &&
        (avec.length === 0 || correspond(texte, avec)) &&
        !correspond(texte, sans)
      );
    }),
  );
  /** Filtres actifs parmi ceux que le petit écran replie. */
  const replies = $derived(
    [domaine !== null, base !== null, niveauxChoisis.length > 0, !filtres.inactives, sans.length > 0]
      .filter(Boolean).length,
  );

  return {
    filtres,
    get visibles() { return visibles; },
    get domaine() { return domaine; },
    get base() { return base; },
    get niveaux() { return niveaux; },
    get niveauxChoisis() { return niveauxChoisis; },
    get separateur() { return separateur; },
    get avec() { return avec; },
    get sans() { return sans; },
    get replies() { return replies; },
    get filtree() { return replies > 0 || avec.length > 0; },
  };
}
export type Recherche = ReturnType<typeof creerRecherche>;
