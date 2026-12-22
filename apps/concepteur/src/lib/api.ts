// Appels au cœur Rust. Chaque fonction correspond à une commande de src-tauri/src/lib.rs.
import { invoke } from "@tauri-apps/api/core";
import { deroulement, type ChoixType, type Critere, type Reglages, type Serie } from "@qcm/commun/api";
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

export const passation = {
  ...deroulement,
  disponibles: (domaineId: number, niveauMin: number, niveauMax: number, typeQuestion: ChoixType) =>
    invoke<number>("disponibles", { domaineId, niveauMin, niveauMax, typeQuestion }),
  demarrer: (critere: Critere, reglages: Reglages) =>
    invoke<Serie>("demarrer_test", { critere, reglages }),
};

// ------------------------------------------------- paquets pour le Candidat

export type TypePaquet = "entrainement" | "examen";

export interface InfoExport {
  titre: string;
  prochaine_version: number;
  /** Longueur minimale du mot de passe d'un paquet. */
  mot_de_passe_min: number;
}

export interface DemandeExport {
  chemin: string;
  type_paquet: TypePaquet;
  titre: string;
  /** Domaines à inclure ; vide : tous. */
  domaines: number[];
  reglages: Reglages;
  /** Type de questions imposé dans chaque série ; `null` : au choix du candidat. */
  type_questions: ChoixType;
  mot_de_passe: string;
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
  type_impose: ChoixType;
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
  infoExport: () => invoke<InfoExport>("info_export"),
  exporter: (demande: DemandeExport) => invoke<LigneExport>("exporter_paquet", { demande }),
  exports: () => invoke<LigneExport[]>("exports"),
  verifier: (chemin: string, motDePasse: string) =>
    invoke<PaquetVerifie>("verifier_paquet", { chemin, motDePasse }),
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
  enregistrerEnTete: (enTete: EnTetePdf) => invoke<void>("enregistrer_en_tete_pdf", { enTete }),
  generer: (critere: Critere, chemin: string) => invoke<PdfProduits>("generer_pdf", { critere, chemin }),
  corriger: (chemins: string[]) => invoke<PdfCorrige[]>("corriger_pdf", { chemins }),
};

// -------------------------------------------------------------------- réglages

export interface ReglagesPoste {
  dossier_pdf: string | null;
  dossier_bases: string | null;
  dossier_paquets: string | null;
}

export interface QuestionSignalee {
  base: string;
  domaine: string;
  enonce: string;
}

export interface RapportFusion {
  chemin: string;
  questions: number;
  domaines: number;
  doublons: QuestionSignalee[];
  a_verifier: QuestionSignalee[];
}

export interface BaseProduite {
  domaine: string;
  chemin: string;
  questions: number;
}

export const reglages = {
  lire: () => invoke<ReglagesPoste>("reglages_poste"),
  enregistrer: (reglages: ReglagesPoste) => invoke<void>("enregistrer_reglages_poste", { reglages }),
  deplacerBase: (chemin: string) => invoke<InfoBase>("deplacer_base", { chemin }),
  fusionner: (sources: string[], destination: string) =>
    invoke<RapportFusion>("fusionner_bases", { sources, destination }),
  extraire: (destination: string, selection: { domaines: number[]; niveau_min: number; niveau_max: number }) =>
    invoke<number>("extraire_base", { destination, selection }),
  diviser: (dossier: string) => invoke<BaseProduite[]>("diviser_base", { dossier }),
};
