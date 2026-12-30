// Appareil et présentation : ordinateur ou mobile, petit ou grand écran.
import { onBackButtonPress } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { dossiers } from "./dossiers.svelte";

/** En dessous de cette largeur, la présentation « petit écran » est choisie d'office. */
const LARGEUR_MINIMALE = 960;
/** Largeur donnée à la page quand on demande le grand écran sur un appareil plus étroit. */
const LARGEUR_GRAND = 1180;

export const appareil = $state({ systeme: "", petit: false });

export const estMobile = () => appareil.systeme === "android" || appareil.systeme === "ios";

function largeurEcran() {
  const cotes = [screen.width, screen.height];
  // iOS donne toujours les dimensions de l'appareil debout.
  return matchMedia("(orientation: portrait)").matches ? Math.min(...cotes) : Math.max(...cotes);
}

/** Applique le réglage « Affichage » (automatique, petit écran, grand écran). */
export function adapterAffichage() {
  const choix = estMobile() ? (dossiers.affichage ?? "auto") : "auto";
  const ecran = largeurEcran();
  const reduire = choix === "grand" && ecran < LARGEUR_GRAND;
  const page = `${reduire ? `width=${LARGEUR_GRAND}` : "width=device-width, initial-scale=1.0"}, viewport-fit=cover`;
  const balise = document.querySelector<HTMLMetaElement>("meta[name=viewport]")!;
  if (balise.content !== page) balise.content = page;
  // En quittant « Grand écran », iOS donne encore un moment à la page son ancienne largeur, sans
  // toujours prévenir quand elle change : celle de l'écran tranche alors.
  const largeur = estMobile() ? Math.min(ecran, window.innerWidth) : window.innerWidth;
  appareil.petit = choix === "petit" || (choix === "auto" && largeur < LARGEUR_MINIMALE);
  // Les marges de la barre d'état ne suivent pas la réduction de la page.
  document.documentElement.style.setProperty("--reduction", String(reduire ? LARGEUR_GRAND / ecran : 1));
  document.documentElement.classList.toggle("petit", appareil.petit);
  document.documentElement.classList.toggle("ios", appareil.systeme === "ios");
}

/** Au démarrage, une fois les réglages lus. */
export async function reconnaitreAppareil() {
  appareil.systeme = await invoke<string>("systeme");
  adapterAffichage();
  window.addEventListener("resize", adapterAffichage);
}

// ------------------------------------------------------- bouton « Retour » d'Android

let pile = $state.raw<(() => void)[]>([]);

/** Tant que `actif`, « Retour » appelle `fermer` au lieu de quitter l'application. */
export function surRetour(actif: () => boolean, fermer: () => void) {
  $effect(() => {
    if (!actif()) return;
    const entree = () => fermer();
    // Hors du suivi de l'effet : seul `actif` doit le relancer.
    queueMicrotask(() => (pile = [...pile, entree]));
    return () => queueMicrotask(() => (pile = pile.filter((f) => f !== entree)));
  });
}

/** Appelé une fois par la fenêtre principale. */
export function ecouterRetour() {
  const utile = $derived(appareil.systeme === "android" && pile.length > 0);
  $effect(() => {
    if (!utile) return;
    const ecoute = onBackButtonPress(() => pile[pile.length - 1]?.());
    return () => void ecoute.then((e) => e.unregister());
  });
}
