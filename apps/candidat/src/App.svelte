<script lang="ts">
  // Fenêtre du logiciel Candidat.
  import { onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import Resultat from "@qcm/commun/Resultat.svelte";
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

  async function importer() {
    erreur = "";
    message = "";
    const chemin = await open({
      title: "Installer un paquet de questions",
      filters: [{ name: "Paquet de QCM", extensions: ["qcmp"] }],
      multiple: false,
    });
    if (typeof chemin !== "string") return;
    try {
      info = await candidat.importer(chemin);
      recommencer();
      message = `Paquet n° ${info.paquet?.version} installé.`;
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  const enSerie = $derived(serie !== null && bilan === null);
</script>

<div class="application">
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
  </header>

  {#if erreur}<p class="erreur bandeau">{erreur}</p>{/if}
  {#if message}<p class="succes bandeau">{message}</p>{/if}

  <main>
    {#if info === null}
      <p class="discret">…</p>
    {:else if !info.paquet}
      <section class="carte accueil">
        <h2>Aucun paquet de questions installé</h2>
        <p>Demandez à votre formateur le fichier de questions (.qcmp) puis installez-le.</p>
        <button class="principal" onclick={importer}>Installer un paquet…</button>
      </section>
    {:else if onglet === "resultats"}
      <Historique />
    {:else if serie && bilan?.copie}
      <section class="carte accueil">
        <h2>Copie enregistrée</h2>
        <p>Vos réponses ont été enregistrées et chiffrées dans le fichier :</p>
        <p class="chemin">{bilan.copie}</p>
        <p class="discret">Remettez ce fichier à votre formateur : lui seul peut l'ouvrir et le corriger.</p>
        <button class="principal" onclick={recommencer}>Terminé</button>
      </section>
    {:else if serie && bilan}
      <Resultat {serie} {bilan} onRecommencer={recommencer} />
    {:else if serie}
      <SerieEnCours {serie} onTerminee={(b) => (bilan = b)} onAbandon={abandonner} />
    {:else}
      <Preparation paquet={info.paquet} onDemarrer={(s) => { serie = s; message = ""; }} />
    {/if}
  </main>

  {#if info && !enSerie}
    <footer class="discret">
      {#if info.paquet}
        <span>Paquet n° {info.paquet.version} du {info.paquet.cree_le} – {info.paquet.nb_questions} questions</span>
      {/if}
      <span>Organisation : <span class="empreinte">{info.empreinte}</span>{#if info.demonstration} (version de démonstration){/if}</span>
      {#if info.paquet}<button onclick={importer}>Installer un paquet plus récent…</button>{/if}
    </footer>
  {/if}
</div>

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
  .empreinte {
    font-family: ui-monospace, Consolas, monospace;
  }
</style>
