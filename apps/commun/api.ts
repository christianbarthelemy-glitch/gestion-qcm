// Types et appels partagés par le Concepteur et le Candidat.
// Les deux logiciels exposent les mêmes commandes de passation (repondre, effacer_reponse,
// terminer_test, abandonner_test).
import { invoke } from "@tauri-apps/api/core";

export type TypeQuestion = "unique" | "multiple";

/** Choix du type de questions d'une série ; `null` : les deux types mélangés. */
export type ChoixType = TypeQuestion | null;

export interface Critere {
  domaine_id: number;
  niveau_min: number;
  niveau_max: number;
  nombre: number;
  type_question: ChoixType;
}

export interface ImageQcm {
  id: number | null;
  nom: string;
  mime: string;
  base64: string;
}

/** Un son ou une vidéo, sans son contenu : `lireMedia` le demande au moment de le jouer. */
export interface MediaQcm {
  /** Négatif : fichier choisi dans l'éditeur, pas encore enregistré. */
  id: number;
  nom: string;
  mime: string;
  taille: number;
  avertissement: string | null;
}

/** Contenu d'un média. Les deux logiciels exposent la commande `lire_media`. */
export const lireMedia = async (id: number) => new Uint8Array(await invoke<ArrayBuffer>("lire_media", { id }));

/** Erreur renvoyée par le cœur : un message et, pour une question invalide, le détail. */
export interface ErreurApi {
  message: string;
  details: string[];
}

export function enErreur(e: unknown): ErreurApi {
  if (e && typeof e === "object" && "message" in e) {
    const err = e as Partial<ErreurApi>;
    return { message: String(err.message), details: err.details ?? [] };
  }
  return { message: String(e), details: [] };
}

export const urlImage = (image: ImageQcm) => `data:${image.mime};base64,${image.base64}`;

// ---------------------------------------------------------------- passation

export type Mode = "immediate" | "fin";

export interface Reglages {
  mode: Mode;
  /** Durée en minutes ; `null` : pas de chronomètre. */
  duree_minutes: number | null;
  afficher_corrige: boolean;
}

export interface Proposition {
  id: number;
  texte: string;
  images: ImageQcm[];
  medias: MediaQcm[];
}

/** Question telle que la voit le candidat : sans l'indication des bonnes réponses. */
export interface QuestionCandidat {
  enonce: string;
  type_question: TypeQuestion;
  images: ImageQcm[];
  medias: MediaQcm[];
  propositions: Proposition[];
}

export interface Serie {
  questions: QuestionCandidat[];
  reglages: Reglages;
}

export interface Correction {
  juste: boolean;
  bonnes_reponses: number[] | null;
  explication: string | null;
}

export interface BilanSerie {
  justes: number;
  total: number;
  pourcentage: number;
  temps_ecoule: boolean;
  lignes: { choix: number[] | null; correction: Correction }[];
  /** Candidat, examen : chemin de la copie chiffrée à remettre au formateur. */
  copie?: string | null;
}

/** Déroulement d'une série, commun aux deux logiciels. */
export const deroulement = {
  repondre: (index: number, choix: number[]) =>
    invoke<Correction | null>("repondre", { index, choix }),
  effacer: (index: number) => invoke<void>("effacer_reponse", { index }),
  terminer: () => invoke<BilanSerie>("terminer_test"),
  abandonner: () => invoke<void>("abandonner_test"),
};
