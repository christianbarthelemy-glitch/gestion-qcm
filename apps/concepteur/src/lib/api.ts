// Appels au cœur Rust. Chaque fonction correspond à une commande de src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";
import { deroulement, type Reglages, type Serie } from "@qcm/commun/api";
import type { ImageQcm, TypeQuestion } from "@qcm/commun/api";

export * from "@qcm/commun/api";

export interface InfoBase {
  chemin: string;
  nom: string;
}

export interface Domaine {
  id: number;
  nom: string;
  description: string;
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

// ---------------------------------------------------------------- passation

export interface Critere {
  domaine_id: number;
  niveau_min: number;
  niveau_max: number;
  nombre: number;
}

export const passation = {
  ...deroulement,
  disponibles: (domaineId: number, niveauMin: number, niveauMax: number) =>
    invoke<number>("disponibles", { domaineId, niveauMin, niveauMax }),
  demarrer: (critere: Critere, reglages: Reglages) =>
    invoke<Serie>("demarrer_test", { critere, reglages }),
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

export interface CopieCorrigee {
  fichier: string;
  erreur: string | null;
  nom: string;
  prenom: string;
  remise_le: string;
  domaine: string;
  niveaux: string;
  version: number;
  justes: number;
  total: number;
  temps_ecoule: boolean;
}

export const paquets = {
  corrigerCopies: (chemins: string[]) => invoke<CopieCorrigee[]>("corriger_copies", { chemins }),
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

// ------------------------------------------------------------------------- PDF

export interface EnTetePdf {
  organisme: string;
  titre: string;
  consignes: string;
  logo: ImageQcm | null;
}

export interface PdfProduits {
  sujet: string;
  corrige: string;
  questions: number;
}

export interface PdfCorrige {
  fichier: string;
  erreur: string | null;
  nom: string;
  prenom: string;
  date: string;
  justes: number;
  total: number;
  modifiees: number[];
}

export const pdf = {
  enTete: () => invoke<EnTetePdf>("en_tete_pdf"),
  generer: (critere: Critere, enTete: EnTetePdf, chemin: string) =>
    invoke<PdfProduits>("generer_pdf", { critere, enTete, chemin }),
  corriger: (chemins: string[]) => invoke<PdfCorrige[]>("corriger_pdf", { chemins }),
};
