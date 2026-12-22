// Appels au cœur Rust. Chaque fonction correspond à une commande de src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";

export type TypeQuestion = "unique" | "multiple";

export interface InfoBase {
  chemin: string;
  nom: string;
}

export interface Domaine {
  id: number;
  nom: string;
  description: string;
}

export interface ImageQcm {
  id: number | null;
  nom: string;
  mime: string;
  base64: string;
}

export interface ReponseQcm {
  id: number | null;
  texte: string;
  correcte: boolean;
  images: ImageQcm[];
}

export interface Question {
  id: number | null;
  domaine_id: number;
  niveau: number;
  type_question: TypeQuestion;
  enonce: string;
  explication: string | null;
  active: boolean;
  reponses: ReponseQcm[];
  images: ImageQcm[];
}

export interface Resume {
  id: number;
  domaine_id: number;
  niveau: number;
  type_question: TypeQuestion;
  enonce: string;
  active: boolean;
  modifie_le: string;
  nb_reponses: number;
  nb_images: number;
}

export interface Filtre {
  domaine_id?: number | null;
  niveau_min?: number | null;
  niveau_max?: number | null;
  actives_seulement?: boolean;
}

export interface LigneBilan {
  domaine_id: number;
  domaine: string;
  niveau: number;
  nombre: number;
}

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

export const api = {
  baseActuelle: () => invoke<InfoBase | null>("base_actuelle"),
  ouvrirBase: (chemin: string) => invoke<InfoBase>("ouvrir_base", { chemin }),
  domaines: () => invoke<Domaine[]>("domaines"),
  creerDomaine: (nom: string, description = "") =>
    invoke<Domaine>("creer_domaine", { nom, description }),
  modifierDomaine: (domaine: Domaine) => invoke<void>("modifier_domaine", { domaine }),
  supprimerDomaine: (id: number) => invoke<void>("supprimer_domaine", { id }),
  resumes: (filtre: Filtre) => invoke<Resume[]>("resumes", { filtre }),
  question: (id: number) => invoke<Question>("question", { id }),
  enregistrerQuestion: (question: Question) =>
    invoke<number>("enregistrer_question", { question }),
  supprimerQuestion: (id: number) => invoke<void>("supprimer_question", { id }),
  definirActive: (id: number, active: boolean) =>
    invoke<void>("definir_active", { id, active }),
  bilan: () => invoke<LigneBilan[]>("bilan"),
};

export const urlImage = (image: ImageQcm) => `data:${image.mime};base64,${image.base64}`;
