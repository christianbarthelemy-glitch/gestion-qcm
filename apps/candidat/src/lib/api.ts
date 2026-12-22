// Appels au cœur Rust du Candidat (src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";
import { deroulement, type Reglages, type Serie } from "@qcm/commun/api";

export * from "@qcm/commun/api";

export interface DomaineInfo {
  id: number;
  nom: string;
  niveaux: number[];
}

export interface InfoPaquet {
  titre: string;
  version: number;
  examen: boolean;
  cree_le: string;
  nb_questions: number;
  reglages: Reglages;
  domaines: DomaineInfo[];
  importe: boolean;
}

export interface Info {
  empreinte: string;
  demonstration: boolean;
  paquet: InfoPaquet | null;
}

export interface LigneHistorique {
  date: string;
  paquet: string;
  domaine: string;
  niveaux: string;
  justes: number | null;
  total: number;
}

export interface Critere {
  domaine_id: number;
  niveau_min: number;
  niveau_max: number;
  nombre: number;
}

export const candidat = {
  ...deroulement,
  info: () => invoke<Info>("info"),
  importer: (chemin: string) => invoke<Info>("importer_paquet", { chemin }),
  disponibles: (domaineId: number, niveauMin: number, niveauMax: number) =>
    invoke<number>("disponibles", { domaineId, niveauMin, niveauMax }),
  demarrer: (critere: Critere, identite: { nom: string; prenom: string } | null) =>
    invoke<Serie>("demarrer_test", { critere, candidat: identite }),
  historique: () => invoke<LigneHistorique[]>("historique"),
};
