// Appels au cœur Rust du Candidat (src-tauri/src/lib.rs).
import { invoke } from "@tauri-apps/api/core";
import { deroulement, type ChoixType, type Critere, type Reglages, type Serie } from "@qcm/commun/api";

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
  /** Type de questions imposé par le Concepteur ; `null` : au choix du candidat. */
  type_impose: ChoixType;
  domaines: DomaineInfo[];
}

export interface Info {
  paquet: InfoPaquet | null;
  /** « android » et « ios » : partage de la copie. */
  systeme: string;
}

export interface LigneHistorique {
  date: string;
  paquet: string;
  domaine: string;
  niveaux: string;
  justes: number | null;
  total: number;
}

export const candidat = {
  ...deroulement,
  info: () => invoke<Info>("info"),
  garderFichier: (chemin: string) => invoke<string>("garder_fichier", { chemin }),
  installer: (chemin: string, motDePasse: string) =>
    invoke<Info>("installer_paquet", { chemin, motDePasse }),
  disponibles: (domaineId: number, niveauMin: number, niveauMax: number, typeQuestion: ChoixType) =>
    invoke<number>("disponibles", { domaineId, niveauMin, niveauMax, typeQuestion }),
  demarrer: (critere: Critere, identite: { nom: string; prenom: string } | null) =>
    invoke<Serie>("demarrer_test", { critere, candidat: identite }),
  partagerCopie: () => invoke<void>("partager_copie"),
  historique: () => invoke<LigneHistorique[]>("historique"),
};
