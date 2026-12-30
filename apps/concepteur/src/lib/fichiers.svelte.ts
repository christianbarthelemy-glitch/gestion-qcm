// Choix des fichiers. Sur ordinateur : les fenêtres « Ouvrir » et « Enregistrer » du système.
// Sur téléphone et tablette, les applications n'ont pas accès aux dossiers : les bases restent
// dans l'application, et FenetreFichiers.svelte affiche la liste des bases ou demande un nom.
import { invoke } from "@tauri-apps/api/core";
import { open, save } from "@tauri-apps/plugin-dialog";
import { estMobile } from "./appareil.svelte";
import { dossiers, proposer } from "./dossiers.svelte";

export type Genre = "base" | "pdf" | "paquet";

export interface BaseAppareil {
  nom: string;
  chemin: string;
  ouverte: boolean;
}

/** Fichiers rendus visibles hors de l'application, prêts à être envoyés. */
export interface Publication {
  /** Où retrouver le premier fichier. */
  emplacement: string;
  adresses: string[];
}

export const mobile = {
  bases: () => invoke<BaseAppareil[]>("bases_appareil"),
  importer: (adresses: string[]) => invoke<string[]>("importer_bases", { adresses }),
  effacer: (chemin: string) => invoke<BaseAppareil[]>("effacer_base", { chemin }),
  publier: (genre: Genre, chemins: string[]) => invoke<Publication>("publier_fichiers", { genre, chemins }),
  publierBase: (uid: number) => invoke<Publication>("publier_base", { uid }),
  partager: (adresses: string[]) => invoke<void>("partager", { adresses }),
};

const FILTRES = {
  base: { name: "Base de QCM", extensions: ["db"] },
  pdf: { name: "PDF", extensions: ["pdf"] },
  paquet: { name: "Paquet de QCM", extensions: ["qcmp"] },
  copie: { name: "Copie d'examen", extensions: ["qcmr"] },
  media: { name: "Son ou vidéo", extensions: ["mp3", "m4a", "m4b", "wav", "ogg", "oga", "opus", "mp4", "m4v", "mov", "webm"] },
};

const DOSSIERS = {
  base: "dossier_bases",
  pdf: "dossier_pdf",
  paquet: "dossier_paquets",
  copie: "dossier_paquets",
  /** Le système rouvre le dernier dossier utilisé. */
  media: null,
} as const;

export interface DemandeBases {
  type: "bases";
  titre: string;
  libelle: string;
  /** Nombre de bases à cocher au moins. */
  minimum: number;
  /** Proposer aussi les bases déjà ouvertes (fusion). */
  ouvertesAussi: boolean;
  repondre: (chemins: string[]) => void;
}

export interface DemandeNom {
  type: "nom";
  titre: string;
  libelle: string;
  nom: string;
  /** Appelé avec le nom saisi ; une erreur reste affichée et laisse corriger. */
  valider: (nom: string) => Promise<void>;
  repondre: (valide: boolean) => void;
}

/** Fenêtre à afficher par FenetreFichiers.svelte, sur téléphone et tablette. */
export const demande = $state<{ courante: DemandeBases | DemandeNom | null }>({ courante: null });

export function demanderNom(d: Pick<DemandeNom, "titre" | "libelle" | "nom" | "valider">): Promise<boolean> {
  return new Promise((resolve) => {
    demande.courante = { type: "nom", ...d, repondre: (valide) => { demande.courante = null; resolve(valide); } };
  });
}

/** Une ou plusieurs bases ; liste vide si l'utilisateur renonce. */
export async function choisirBases(
  titre: string,
  { minimum = 1, ouvertesAussi = false, libelle = "Ouvrir" } = {},
): Promise<string[]> {
  if (!estMobile()) return choisirFichiers("base", titre);
  return new Promise((resolve) => {
    demande.courante = {
      type: "bases", titre, libelle, minimum, ouvertesAussi,
      repondre: (chemins) => { demande.courante = null; resolve(chemins); },
    };
  });
}

/** Fichiers choisis avec le sélecteur du système ; liste vide si l'utilisateur renonce. */
export async function choisirFichiers(genre: keyof typeof FILTRES, titre: string, multiple = true): Promise<string[]> {
  // Les téléphones ne connaissent pas nos types de fichiers et les griseraient : seuls les PDF
  // sont filtrés, le contenu des autres est vérifié à la lecture.
  const cle = DOSSIERS[genre];
  const choix = await open({
    title: titre,
    filters: estMobile() && genre !== "pdf" ? [] : [FILTRES[genre]],
    multiple,
    defaultPath: estMobile() || cle === null ? undefined : proposer(dossiers[cle]),
  });
  return Array.isArray(choix) ? choix : typeof choix === "string" ? [choix] : [];
}

/** Emplacement d'un nouveau fichier, avec son extension ; `null` si l'utilisateur renonce. */
export async function enregistrerSous(genre: Genre, titre: string, nom: string): Promise<string | null> {
  const extension = `.${FILTRES[genre].extensions[0]}`;
  if (estMobile()) {
    let chemin: string | null = null;
    await demanderNom({
      titre,
      libelle: "Enregistrer",
      nom: sansExtension(nom),
      valider: async (saisi) => { chemin = await invoke<string>("nouveau_fichier", { genre, nom: saisi }); },
    });
    return chemin;
  }
  const chemin = await save({ title: titre, filters: [FILTRES[genre]], defaultPath: proposer(dossiers[DOSSIERS[genre]], nom) });
  if (!chemin) return null;
  return chemin.toLowerCase().endsWith(extension) ? chemin : chemin + extension;
}

/** Dossier où écrire plusieurs bases ; `null` si l'utilisateur renonce. */
export async function dossierPourBases(titre: string): Promise<string | null> {
  if (estMobile()) return invoke<string>("dossier_des_bases");
  const choix = await open({ title: titre, directory: true, defaultPath: proposer(dossiers.dossier_bases) });
  return typeof choix === "string" ? choix : null;
}

export const sansExtension = (nom: string) => nom.replace(/\.[a-z]+$/i, "");

/** Chemin à afficher : complet sur ordinateur, le nom seul sur mobile (le reste ne dit rien). */
export const cheminLisible = (chemin: string) => (estMobile() ? (chemin.split("/").pop() ?? chemin) : chemin);
