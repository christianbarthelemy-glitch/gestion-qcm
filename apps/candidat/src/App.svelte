<script lang="ts">
  // Fenêtre du logiciel Candidat.
  import { onMount } from "svelte";
  import { onBackButtonPress } from "@tauri-apps/api/app";
  import { open } from "@tauri-apps/plugin-dialog";
  import Aide from "@qcm/commun/Aide.svelte";
  import BoutonAide from "@qcm/commun/BoutonAide.svelte";
  import Confirmation from "@qcm/commun/Confirmation.svelte";
  import { horsPage } from "@qcm/commun/horsPage";
  import Resultat from "@qcm/commun/Resultat.svelte";
  import texteAide from "./aide.md?raw";
  import SerieEnCours from "@qcm/commun/Serie.svelte";
  import { candidat, enErreur, type BilanSerie, type Info, type Serie } from "./lib/api";
  import Historique from "./lib/Historique.svelte";
  import Preparation from "./lib/Preparation.svelte";

  let info = $state<Info | null>(null);
  let onglet = $state<"serie" | "resultats">("serie");
  let serie = $state<Serie | null>(null);
  let bilan = $state<BilanSerie | null>(null);
  let erreur = $state("");
  let message = $state("");
  let aide = $state(false);

  onMount(async () => {
    try {
      info = await candidat.info();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  });

  function recommencer() {
    serie = null;
    bilan = null;
  }

  async function abandonner() {
    await candidat.abandonner();
    recommencer();
  }

  // Installation d'un paquet par le formateur : fichier puis mot de passe.
  let installation = $state<{ chemin: string; nom: string; motDePasse: string; enCours: boolean } | null>(null);

  async function choisirPaquet() {
    erreur = "";
    message = "";
    const chemin = await open({
      title: "Installer un paquet de questions",
      filters: [{ name: "Paquet de QCM", extensions: ["qcmp"] }],
      multiple: false,
    });
    if (typeof chemin !== "string") return;
    try {
      installation = { chemin: await candidat.garderFichier(chemin), nom: nomFichier(chemin), motDePasse: "", enCours: false };
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function installer(e: SubmitEvent) {
    e.preventDefault();
    if (!installation) return;
    erreur = "";
    installation.enCours = true;
    try {
      info = await candidat.installer(installation.chemin, installation.motDePasse);
      installation = null;
      recommencer();
      message = `Paquet n° ${info.paquet?.version} installé.`;
    } catch (e) {
      erreur = enErreur(e).message;
      if (installation) {
        installation.enCours = false;
        installation.motDePasse = "";
      }
    }
  }

  // Android renvoie une adresse content:// qui ne contient pas toujours le nom du fichier ;
  // l'iPad, une adresse file:// où les accents et les espaces sont codés.
  function nomFichier(chemin: string): string {
    if (chemin.startsWith("file:")) return decodeURIComponent(chemin).split("/").pop() ?? chemin;
    if (!chemin.startsWith("content:")) return chemin.split(/[\\/]/).pop() ?? chemin;
    const nom = decodeURIComponent(chemin).split("/").pop() ?? "";
    return nom.endsWith(".qcmp") ? nom : "Fichier choisi";
  }

  async function partagerCopie() {
    erreur = "";
    try {
      await candidat.partagerCopie();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  const mobile = $derived(info?.systeme === "android" || info?.systeme === "ios");
  const enSerie = $derived(serie !== null && bilan === null);

  // Bouton « Retour » d'Android : il ferme ce qui est ouvert et ne quitte jamais une série sans
  // demander. À l'accueil, le système reprend la main et l'application se ferme normalement.
  let confirmerAbandon = $state(false);
  const retourUtile = $derived(
    info?.systeme === "android" && (aide || installation !== null || serie !== null || onglet !== "serie"),
  );

  function retour() {
    if (document.querySelector("[aria-modal=true]")) {
      // Aide et confirmations se ferment déjà avec Échap.
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    } else if (installation) {
      if (!installation.enCours) {
        installation = null;
        erreur = "";
      }
    } else if (enSerie) {
      confirmerAbandon = true;
    } else {
      recommencer();
      onglet = "serie";
    }
  }

  $effect(() => {
    if (!retourUtile) return;
    const ecoute = onBackButtonPress(retour);
    return () => void ecoute.then((e) => e.unregister());
  });
</script>

<!-- Le rôle compte : sans lui, les WebView d'Android oublient de décrire ce qui s'ajoute directement ici. -->
<div class={["application", { ipad: info?.systeme === "ios" }]} role="group">
  <header class="barre">
    <h1>QCM Candidat</h1>
    {#if info?.paquet && !enSerie}
      <nav class="onglets" aria-label="Sections">
        <button class={{ actif: onglet === "serie" }} onclick={() => (onglet = "serie")}>
          {info.paquet.examen ? "Examen" : "S'entraîner"}
        </button>
        <button class={{ actif: onglet === "resultats" }} onclick={() => { onglet = "resultats"; recommencer(); }}>Mes résultats</button>
      </nav>
    {/if}
    {#if info?.paquet}<span class="titre">{info.paquet.titre}</span>{/if}
    <span class="aide"><BoutonAide onclick={() => (aide = true)} /></span>
  </header>
  {#if aide}<Aide titre="Aide du QCM Candidat" texte={texteAide} onFermer={() => (aide = false)} />{/if}

  {#if erreur && !installation}<p class="erreur bandeau">{erreur}</p>{/if}
  {#if message}<p class="succes bandeau" role="status">{message}</p>{/if}

  <main>
    {#if info === null}
      <p class="discret">…</p>
    {:else if !info.paquet}
      <section class="carte accueil">
        <h2>Aucun paquet de questions installé</h2>
        <p>Votre formateur installe le fichier de questions (.qcmp) avec son mot de passe.</p>
        <button class="principal" onclick={choisirPaquet}>Installer un paquet…</button>
      </section>
    {:else if onglet === "resultats"}
      <Historique />
    {:else if serie && bilan?.copie}
      <section class="carte accueil">
        <h2>Copie enregistrée</h2>
        <p>Vos réponses ont été enregistrées et chiffrées dans le fichier :</p>
        <p class="chemin">{bilan.copie}</p>
        <p class="discret">Remettez ce fichier à votre formateur : lui seul peut l'ouvrir et le corriger.</p>
        <div class="boutons centres">
          {#if mobile}<button class="principal" onclick={partagerCopie}>Envoyer la copie…</button>{/if}
          <button class={{ principal: !mobile }} onclick={recommencer}>Terminé</button>
        </div>
      </section>
    {:else if serie && bilan}
      <Resultat {serie} {bilan} onRecommencer={recommencer} />
    {:else if serie}
      <SerieEnCours {serie} onTerminee={(b) => (bilan = b)} onAbandon={abandonner} />
    {:else}
      <Preparation paquet={info.paquet} onDemarrer={(s) => { serie = s; message = ""; }} />
    {/if}
  </main>

  {#if info?.paquet && !enSerie}
    <footer class="discret">
      <span>Paquet n° {info.paquet.version} du {info.paquet.cree_le} – {info.paquet.nb_questions} questions</span>
      <button onclick={choisirPaquet}>Installer un autre paquet…</button>
    </footer>
  {/if}
</div>

{#if confirmerAbandon && enSerie}
  <Confirmation
    titre="Abandonner la série ?"
    message="Vos réponses ne seront pas enregistrées."
    libelle="Abandonner"
    onConfirmer={() => { confirmerAbandon = false; abandonner(); }}
    onAnnuler={() => (confirmerAbandon = false)}
  />
{/if}

{#if installation}
  <div class="voile" {@attach horsPage}>
    <form class="carte dialogue" onsubmit={installer}>
      <h2>Installer le paquet</h2>
      <p class="chemin">{installation.nom}</p>
      <label>
        Mot de passe du paquet
        <!-- svelte-ignore a11y_autofocus -->
        <input type="password" bind:value={installation.motDePasse} autocomplete="off" autofocus />
      </label>
      {#if erreur}<p class="erreur">{erreur}</p>{/if}
      <p class="discret">Réservé au formateur. Le mot de passe n'est pas conservé sur ce poste.</p>
      <div class="boutons">
        <button type="button" onclick={() => { installation = null; erreur = ""; }}>Annuler</button>
        <button type="submit" class="principal" disabled={installation.motDePasse === "" || installation.enCours}>
          {installation.enCours ? "Ouverture…" : "Installer"}
        </button>
      </div>
    </form>
  </div>
{/if}

<style>
  .application {
    height: 100vh;
    display: flex;
    flex-direction: column;
  }
  .barre {
    display: flex;
    align-items: center;
    gap: 24px;
    padding: 10px 20px;
    background: var(--surface);
    border-bottom: 1px solid var(--bordure);
  }
  h1 {
    font-size: 17px;
  }
  .onglets {
    display: flex;
    gap: 4px;
  }
  .onglets button {
    border: none;
    background: none;
    padding: 8px 14px;
    border-radius: 6px;
  }
  .onglets button.actif {
    background: var(--accent-clair);
    color: var(--accent);
    font-weight: 600;
  }
  .titre {
    margin-left: auto;
    color: var(--discret);
  }
  .bandeau {
    margin: 12px 20px 0;
  }
  .succes {
    background: var(--succes-clair);
    color: var(--succes);
    border-radius: var(--rayon);
    padding: 8px 12px;
  }
  main {
    flex: 1;
    min-height: 0;
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
  }
  .accueil {
    flex: none;
    margin: 60px auto;
    max-width: 560px;
    text-align: center;
    padding: 32px;
  }
  .chemin {
    font-family: ui-monospace, Consolas, monospace;
    background: var(--fond);
    padding: 8px;
    border-radius: 6px;
    word-break: break-all;
  }
  footer {
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 8px 20px;
    border-top: 1px solid var(--bordure);
    background: var(--surface);
    font-size: 13px;
  }
  footer button {
    margin-left: auto;
  }
  .voile {
    position: fixed;
    inset: 0;
    background: rgb(0 0 0 / 35%);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .dialogue {
    width: min(420px, calc(100vw - 24px));
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .dialogue label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    color: var(--texte);
  }
  .boutons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .boutons.centres {
    justify-content: center;
    flex-wrap: wrap;
  }
  .aide {
    margin-left: auto;
  }
  .titre + .aide {
    margin-left: 8px;
  }
  @media (max-width: 640px) {
    .barre {
      gap: 8px;
      padding: 6px 12px;
      flex-wrap: wrap;
    }
    .titre {
      display: none;
    }
    .titre + .aide {
      margin-left: auto;
    }
    .onglets {
      order: 1;
      width: 100%;
    }
    .onglets button {
      flex: 1;
    }
    .bandeau {
      margin: 8px 8px 0;
    }
    main {
      padding: 8px;
    }
    .accueil {
      margin: 24px auto;
      padding: 20px 16px;
    }
    footer {
      gap: 8px;
      padding: 6px 12px;
    }
  }
  /* Téléphone couché pendant une série : la place va à la question. */
  @media (max-height: 480px) {
    .barre {
      padding: 2px 12px;
    }
    .accueil {
      margin: 8px auto;
      padding: 16px;
    }
    main {
      padding: 6px 12px;
      overflow-y: auto;
    }
    footer {
      padding: 2px 12px;
    }
  }
  /* Barre d'état et barre d'accueil de l'iPad : la page occupe tout l'écran. */
  .ipad {
    padding-left: env(safe-area-inset-left);
    padding-right: env(safe-area-inset-right);
  }
  .ipad .barre {
    padding-top: calc(10px + env(safe-area-inset-top));
  }
  .ipad footer,
  .ipad main:last-child {
    padding-bottom: calc(8px + env(safe-area-inset-bottom));
  }
</style>
