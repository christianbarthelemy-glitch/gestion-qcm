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

// ---------------------------------------------------------------- passation

export type Mode = "immediate" | "fin";

export interface Reglages {
  mode: Mode;
  /** Durée en minutes ; `null` : pas de chronomètre. */
  duree_minutes: number | null;
  afficher_corrige: boolean;
}

export interface Critere {
  domaine_id: number;
  niveau_min: number;
  niveau_max: number;
  nombre: number;
}

export interface Proposition {
  id: number;
  texte: string;
  images: ImageQcm[];
}

/** Question telle que la voit le candidat : sans l'indication des bonnes réponses. */
export interface QuestionCandidat {
  enonce: string;
  type_question: TypeQuestion;
  images: ImageQcm[];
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
}

export const passation = {
  disponibles: (domaineId: number, niveauMin: number, niveauMax: number) =>
    invoke<number>("disponibles", { domaineId, niveauMin, niveauMax }),
  demarrer: (critere: Critere, reglages: Reglages) =>
    invoke<Serie>("demarrer_test", { critere, reglages }),
  repondre: (index: number, choix: number[]) =>
    invoke<Correction | null>("repondre", { index, choix }),
  effacer: (index: number) => invoke<void>("effacer_reponse", { index }),
  terminer: () => invoke<BilanSerie>("terminer_test"),
  abandonner: () => invoke<void>("abandonner_test"),
};

// --------------------------------------------- clés et paquets pour le Candidat

export type TypePaquet = "entrainement" | "examen";

export interface InfoCles {
  /** Empreinte de la clé de signature ; `null` : pas encore de clés. */
  empreinte: string | null;
  titre: string;
  prochaine_version: number;
}

export interface DemandeExport {
  chemin: string;
  type_paquet: TypePaquet;
  titre: string;
  /** Domaines à inclure ; vide : tous. */
  domaines: number[];
  reglages: Reglages;
}

export interface LigneExport {
  version: number;
  type_paquet: string;
  cree_le: string;
  nb_questions: number;
  empreinte: string;
}

export interface PaquetVerifie {
  type_paquet: TypePaquet;
  version: number;
  titre: string;
  cree_le: string;
  nb_questions: number;
  domaines: { nom: string; questions: number }[];
  reglages: Reglages;
  empreinte: string;
  connu: boolean;
}

export const paquets = {
  infoCles: () => invoke<InfoCles>("info_cles"),
  creerCles: () => invoke<string>("creer_cles"),
  sauvegarderCles: (chemin: string) => invoke<void>("sauvegarder_cles", { chemin }),
  importerCles: (chemin: string) => invoke<string>("importer_cles", { chemin }),
  enregistrerClesCandidat: (chemin: string) =>
    invoke<void>("enregistrer_cles_candidat", { chemin }),
  exporter: (demande: DemandeExport) => invoke<LigneExport>("exporter_paquet", { demande }),
  exports: () => invoke<LigneExport[]>("exports"),
  verifier: (chemin: string) => invoke<PaquetVerifie>("verifier_paquet", { chemin }),
};
