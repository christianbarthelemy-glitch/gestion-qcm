<script lang="ts">
  // Fenêtre principale du Concepteur.
  import { onMount } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import { chargerDossiers, dossiers, proposer } from "./lib/dossiers.svelte";
  import { api, enErreur, type Domaine, type InfoBase, type Resume } from "./lib/api";
  import Bilan from "./lib/Bilan.svelte";
  import Domaines from "./lib/Domaines.svelte";
  import EditeurQuestion from "./lib/EditeurQuestion.svelte";
  import ListeQuestions from "./lib/ListeQuestions.svelte";
  import Paquet from "./lib/Paquet.svelte";
  import Pdf from "./lib/Pdf.svelte";
  import Reglages from "./lib/Reglages.svelte";
  import Tester from "./lib/passation/Tester.svelte";

  const FILTRES = [{ name: "Base de QCM", extensions: ["db"] }];

  let base = $state<InfoBase | null>(null);
  let domaines = $state<Domaine[]>([]);
  let resumes = $state<Resume[]>([]);
  let domaineChoisi = $state<number | null>(null);
  let onglet = $state<"questions" | "bilan" | "tester" | "pdf" | "paquet" | "reglages">("questions");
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
    const chemin = await open({ title: "Ouvrir une base de QCM", filters: FILTRES, multiple: false, defaultPath: proposer(dossiers.dossier_bases) });
    await utiliser(typeof chemin === "string" ? chemin : null);
  }

  async function nouvelleBase() {
    let chemin = await save({ title: "Créer une nouvelle base de QCM", filters: FILTRES, defaultPath: proposer(dossiers.dossier_bases, "banque-qcm.db") });
    if (chemin && !chemin.toLowerCase().endsWith(".db")) chemin += ".db";
    await utiliser(chemin);
  }

  function fermerEdition(enregistree: boolean) {
    edition = undefined;
    if (enregistree) recharger();
  }

  onMount(async () => {
    await chargerDossiers();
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
      <button
        class={["roue", { actif: onglet === "reglages" }]}
        title="Réglages"
        aria-label="Réglages"
        onclick={() => { onglet = "reglages"; edition = undefined; }}
      >
        <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
          <path
            fill="currentColor"
            d="M19.14 12.94a7.5 7.5 0 0 0 .05-.94 7.5 7.5 0 0 0-.05-.94l2.03-1.58a.5.5 0 0 0 .12-.64l-1.92-3.32a.5.5 0 0 0-.61-.22l-2.39.96a7.3 7.3 0 0 0-1.62-.94l-.36-2.54A.5.5 0 0 0 13.9 2h-3.84a.5.5 0 0 0-.49.42l-.36 2.54a7.3 7.3 0 0 0-1.62.94l-2.39-.96a.5.5 0 0 0-.61.22L2.67 8.48a.5.5 0 0 0 .12.64l2.03 1.58a7.5 7.5 0 0 0 0 1.88l-2.03 1.58a.5.5 0 0 0-.12.64l1.92 3.32a.5.5 0 0 0 .61.22l2.39-.96c.5.38 1.04.7 1.62.94l.36 2.54a.5.5 0 0 0 .49.42h3.84a.5.5 0 0 0 .49-.42l.36-2.54a7.3 7.3 0 0 0 1.62-.94l2.39.96a.5.5 0 0 0 .61-.22l1.92-3.32a.5.5 0 0 0-.12-.64zM12 15.5A3.5 3.5 0 1 1 12 8.5a3.5 3.5 0 0 1 0 7z"
          />
        </svg>
      </button>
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
  {:else if onglet === "reglages"}
    <main class="seul">{#key base}<Reglages {base} {domaines} onBaseChangee={(b) => utiliser(b.chemin)} onOuvrir={ouvrirBase} onNouvelle={nouvelleBase} />{/key}</main>
  {:else if onglet === "pdf"}
    <main class="seul">{#key base}<Pdf {domaines} onReglages={() => (onglet = "reglages")} />{/key}</main>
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
    white-space: nowrap;
  }
  .onglets button {
    white-space: nowrap;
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
  .roue {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 6px;
    color: var(--discret);
  }
  .roue:hover,
  .roue.actif {
    color: var(--accent);
    background: var(--accent-clair);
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
