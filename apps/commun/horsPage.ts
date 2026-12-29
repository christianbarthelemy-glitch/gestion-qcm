/**
 * Fenêtre par-dessus la page : `<div class="voile" {@attach horsPage}>`.
 *
 * Elle devient un enfant direct de <body>. Laissée dans la page, elle s'affiche mais les WebView
 * d'Android (constaté avec la 124) ne la décrivent pas aux lecteurs d'écran.
 */
export function horsPage(voile: HTMLElement) {
  const actif = document.activeElement;
  document.body.append(voile);
  // Le déplacement fait perdre le curseur. À défaut, il va au champ à remplir ou à la fenêtre.
  if (actif instanceof HTMLElement && voile.contains(actif)) actif.focus();
  else (voile.querySelector<HTMLElement>("[autofocus]") ?? voile.querySelector<HTMLElement>("[aria-modal]"))?.focus();
  // Svelte ne retire que ce qui est resté à sa place.
  return () => {
    voile.remove();
    // Retour au bouton qui a ouvert la fenêtre ; un champ rouvrirait le clavier du téléphone.
    if (actif instanceof HTMLButtonElement && actif.isConnected) actif.focus();
  };
}
