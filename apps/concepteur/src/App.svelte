<script lang="ts">
  // Fenêtre principale du Concepteur.
  import { onMount } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { api, enErreur, type Domaine, type InfoBase, type Resume } from "./lib/api";
  import Bilan from "./lib/Bilan.svelte";
  import Domaines from "./lib/Domaines.svelte";
  import EditeurQuestion from "./lib/EditeurQuestion.svelte";
  import ListeQuestions from "./lib/ListeQuestions.svelte";
  import Paquet from "./lib/Paquet.svelte";
  import Pdf from "./lib/Pdf.svelte";
  import Tester from "./lib/passation/Tester.svelte";

  const FILTRES = [{ name: "Base de QCM", extensions: ["db"] }];

  let base = $state<InfoBase | null>(null);
  let domaines = $state<Domaine[]>([]);
  let resumes = $state<Resume[]>([]);
  let domaineChoisi = $state<number | null>(null);
  let onglet = $state<"questions" | "bilan" | "tester" | "pdf" | "paquet">("questions");
  /** `undefined` : pas d'édition en cours ; `null` : nouvelle question. */
  let edition = $state<number | null | undefined>(undefined);
  let erreur = $state("");

  const nombres = $derived.by(() => {
    const m = new Map<number, number>();
    for (const r of resumes) m.set(r.domaine_id, (m.get(r.domaine_id) ?? 0) + 1);
    return m;
  });

  async function recharger() {
    try {
      [domaines, resumes] = await Promise.all([api.domaines(), api.resumes({})]);
      if (domaineChoisi !== null && !domaines.some((d) => d.id === domaineChoisi)) {
        domaineChoisi = null;
      }
      erreur = "";
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function utiliser(chemin: string | null) {
    if (!chemin) return;
    try {
      base = await api.ouvrirBase(chemin);
      domaineChoisi = null;
      edition = undefined;
      await recharger();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function ouvrirBase() {
    const chemin = await open({ title: "Ouvrir une base de QCM", filters: FILTRES, multiple: false });
    await utiliser(typeof chemin === "string" ? chemin : null);
  }

  async function nouvelleBase() {
    let chemin = await save({ title: "Créer une nouvelle base de QCM", filters: FILTRES, defaultPath: "banque-qcm.db" });
    if (chemin && !chemin.toLowerCase().endsWith(".db")) chemin += ".db";
    await utiliser(chemin);
  }

  function fermerEdition(enregistree: boolean) {
    edition = undefined;
    if (enregistree) recharger();
  }

  onMount(async () => {
    base = await api.baseActuelle();
    if (base) await recharger();
  });
</script>

<div class="application">
  <header class="barre">
    <h1>QCM Concepteur</h1>
    <nav class="onglets" aria-label="Sections">
      <button class={{ actif: onglet === "questions" }} onclick={() => (onglet = "questions")}>Questions</button>
      <button class={{ actif: onglet === "bilan" }} onclick={() => { onglet = "bilan"; edition = undefined; }}>Bilan</button>
      <button class={{ actif: onglet === "tester" }} onclick={() => { onglet = "tester"; edition = undefined; }}>Tester comme un candidat</button>
      <button class={{ actif: onglet === "pdf" }} onclick={() => { onglet = "pdf"; edition = undefined; }}>PDF</button>
      <button class={{ actif: onglet === "paquet" }} onclick={() => { onglet = "paquet"; edition = undefined; }}>Paquet candidat</button>
    </nav>
    <div class="base">
      {#if base}<span class="discret" title={base.chemin}>Base : <strong>{base.nom}</strong></span>{/if}
      <button onclick={ouvrirBase}>Ouvrir une base…</button>
      <button onclick={nouvelleBase}>Nouvelle base…</button>
    </div>
  </header>

  {#if erreur}<p class="erreur bandeau">{erreur}</p>{/if}

  {#if !base}
    <main class="accueil carte">
      <h2>Aucune base ouverte</h2>
      <p>Créez une nouvelle base de questions ou ouvrez une base existante.</p>
      <div>
        <button class="principal" onclick={nouvelleBase}>Nouvelle base…</button>
        <button onclick={ouvrirBase}>Ouvrir une base…</button>
      </div>
    </main>
  {:else if onglet === "pdf"}
    <main class="seul">{#key base}<Pdf {domaines} />{/key}</main>
  {:else if onglet === "paquet"}
    <main class="seul">{#key base}<Paquet {domaines} />{/key}</main>
  {:else if onglet === "tester"}
    <main class="seul"><Tester {domaines} /></main>
  {:else if onglet === "bilan"}
    <main class="seul">{#key resumes}<Bilan />{/key}</main>
  {:else}
    <main class="questions">
      <Domaines
        {domaines}
        {nombres}
        selection={domaineChoisi}
        onSelectionner={(id) => { domaineChoisi = id; }}
        onModifie={recharger}
      />
      {#if edition !== undefined}
        <EditeurQuestion id={edition} {domaines} domaineParDefaut={domaineChoisi} onTermine={fermerEdition} />
      {:else}
        <ListeQuestions
          {resumes}
          {domaines}
          {domaineChoisi}
          onNouvelle={() => (edition = null)}
          onModifier={(id) => (edition = id)}
          onModifie={recharger}
        />
      {/if}
    </main>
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
  .base {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .base span {
    max-width: 280px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bandeau {
    margin: 12px 20px 0;
  }
  main {
    flex: 1;
    min-height: 0;
    padding: 16px 20px;
  }
  .questions {
    display: grid;
    grid-template-columns: 260px 1fr;
    gap: 16px;
  }
  .seul {
    display: flex;
    flex-direction: column;
  }
  .accueil {
    flex: none;
    margin: 60px auto;
    max-width: 480px;
    text-align: center;
    padding: 32px;
  }
  .accueil div {
    display: flex;
    gap: 8px;
    justify-content: center;
  }
</style>
