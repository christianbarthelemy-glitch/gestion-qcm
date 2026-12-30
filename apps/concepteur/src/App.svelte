<script lang="ts">
  // Fenêtre principale du Concepteur.
  import { onMount } from "svelte";
  import { appareil, ecouterRetour, reconnaitreAppareil, surRetour } from "./lib/appareil.svelte";
  import { chargerDossiers } from "./lib/dossiers.svelte";
  import { choisirBases, enregistrerSous, sansExtension } from "./lib/fichiers.svelte";
  import { derniere } from "./lib/filtres.svelte";
  import { api, enErreur, type Domaine, type InfoBase, type Resume } from "./lib/api";
  import Aide from "@qcm/commun/Aide.svelte";
  import BoutonAide from "@qcm/commun/BoutonAide.svelte";
  import texteAide from "./aide.md?raw";
  import Bases from "./lib/Bases.svelte";
  import Bilan from "./lib/Bilan.svelte";
  import Confirmation from "@qcm/commun/Confirmation.svelte";
  import Domaines from "./lib/Domaines.svelte";
  import EditeurQuestion from "./lib/EditeurQuestion.svelte";
  import FenetreFichiers from "./lib/FenetreFichiers.svelte";
  import ListeQuestions from "./lib/ListeQuestions.svelte";
  import Paquet from "./lib/Paquet.svelte";
  import Pdf from "./lib/Pdf.svelte";
  import Reglages from "./lib/Reglages.svelte";
  import Tester from "./lib/passation/Tester.svelte";

  let bases = $state<InfoBase[]>([]);
  /** Base de travail. */
  const base = $derived(bases.find((b) => b.travail) ?? null);
  /** Change dès qu'une base est ouverte, fermée ou choisie comme base de travail. */
  const cleBases = $derived(bases.map((b) => `${b.uid}${b.travail ? "*" : ""}`).join(","));
  let aide = $state(false);
  let domaines = $state<Domaine[]>([]);
  let resumes = $state<Resume[]>([]);
  let domaineChoisi = $state<number | null>(null);
  let onglet = $state<"questions" | "bilan" | "tester" | "pdf" | "paquet" | "reglages">("questions");
  /** `undefined` : pas d'édition en cours ; `null` : nouvelle question. */
  let edition = $state<number | null | undefined>(undefined);
  let erreur = $state("");
  /** Petit écran : la colonne « Bases et domaines » prend la place des questions. */
  let voirBases = $state(false);
  let confirmerFermeture = $state(false);
  const colonneVisible = $derived(!appareil.petit || (voirBases && edition === undefined));

  const nombres = $derived.by(() => {
    const m = new Map<number, number>();
    for (const r of resumes) m.set(r.domaine_id, (m.get(r.domaine_id) ?? 0) + 1);
    return m;
  });

  async function recharger() {
    try {
      [domaines, resumes, bases] = await Promise.all([api.domaines(), api.resumes({}), api.bases()]);
      if (domaineChoisi !== null && !domaines.some((d) => d.id === domaineChoisi)) {
        domaineChoisi = null;
      }
      erreur = "";
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  /** Applique une opération sur les bases ouvertes, puis recharge domaines et questions. */
  async function changerBases(operation: () => Promise<InfoBase[]>) {
    try {
      bases = await operation();
      edition = undefined;
      await recharger();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function utiliser(chemin: string | null) {
    if (!chemin) return;
    domaineChoisi = null;
    await changerBases(() => api.ouvrirBase(chemin));
  }

  /** Ouvre une ou plusieurs bases (Ctrl + clic) ; celles déjà ouvertes le restent. */
  async function ouvrirBase() {
    for (const chemin of await choisirBases("Ouvrir une ou plusieurs bases de QCM")) await utiliser(chemin);
  }

  /** Dernières bases retirées de la liste, tant qu'on peut encore annuler. */
  let retirees = $state<{ bases: InfoBase[]; travail: number | null } | null>(null);
  let minuterie: ReturnType<typeof setTimeout> | undefined;

  function oublierRetrait() {
    clearTimeout(minuterie);
    retirees = null;
  }

  /** Retire des bases de la liste ; leurs fichiers restent intacts. */
  async function retirerBases(uids: number[]) {
    oublierRetrait();
    const avant = bases;
    await changerBases(async () => {
      let restantes = bases;
      for (const uid of uids) restantes = await api.fermerBase(uid);
      return restantes;
    });
    const parties = avant.filter((b) => !bases.some((r) => r.uid === b.uid));
    if (parties.length) {
      retirees = { bases: parties, travail: avant.find((b) => b.travail)?.uid ?? null };
      minuterie = setTimeout(oublierRetrait, 15000);
    }
  }

  async function annulerRetrait() {
    const { bases: aRouvrir, travail } = retirees!;
    oublierRetrait();
    await changerBases(async () => {
      let ouvertes = bases;
      for (const b of aRouvrir) ouvertes = await api.ouvrirBase(b.chemin);
      if (ouvertes.some((b) => b.uid === travail)) ouvertes = await api.choisirBaseTravail(travail!);
      return ouvertes;
    });
  }

  const choisirTravail = (uid: number) => changerBases(() => api.choisirBaseTravail(uid));

  async function nouvelleBase() {
    await utiliser(await enregistrerSous("base", "Créer une nouvelle base de QCM", "banque-qcm.db"));
  }

  function fermerEdition() {
    edition = undefined;
    // Même après « Fermer sans enregistrer » : des questions ont pu être créées à la chaîne.
    recharger();
  }

  function ouvrirQuestion(id: number | null) {
    derniere.id = id;
    edition = id;
  }

  // Bouton « Retour » d'Android, du moins prioritaire au plus prioritaire.
  ecouterRetour();
  surRetour(() => onglet !== "questions", () => (onglet = "questions"));
  surRetour(() => appareil.petit && voirBases && onglet === "questions" && edition === undefined, () => (voirBases = false));
  surRetour(() => edition !== undefined, () => (confirmerFermeture = true));
  surRetour(() => confirmerFermeture, () => (confirmerFermeture = false));
  surRetour(() => aide, () => (aide = false));

  onMount(async () => {
    await chargerDossiers();
    await reconnaitreAppareil();
    bases = await api.bases();
    if (bases.length) await recharger();
  });
</script>

<!-- Le rôle compte : sans lui, les WebView d'Android oublient de décrire ce qui s'ajoute directement ici. -->
<div class="application" role="group">
  <header class="barre">
    <h1>{appareil.petit && base ? sansExtension(base.nom) : "QCM Concepteur"}</h1>
    <nav class="onglets" aria-label="Sections">
      <button class={{ actif: onglet === "questions" }} onclick={() => (onglet = "questions")}>Questions</button>
      <button class={{ actif: onglet === "bilan" }} onclick={() => { onglet = "bilan"; edition = undefined; }}>Bilan</button>
      <button class={{ actif: onglet === "tester" }} onclick={() => { onglet = "tester"; edition = undefined; }}>{appareil.petit ? "Tester" : "Tester comme un candidat"}</button>
      <button class={{ actif: onglet === "pdf" }} onclick={() => { onglet = "pdf"; edition = undefined; }}>PDF</button>
      <button class={{ actif: onglet === "paquet" }} onclick={() => { onglet = "paquet"; edition = undefined; }}>{appareil.petit ? "Paquet" : "Paquet candidat"}</button>
    </nav>
    <div class="base">
      {#if base && !appareil.petit}
        <span class="discret" title={bases.map((b) => b.chemin).join("\n")}>
          {bases.length > 1 ? "Bases" : "Base"} : <strong>{base.nom}</strong>{#if bases.length > 1}{" "}et {bases.length - 1} autre{bases.length > 2 ? "s" : ""}{/if}
        </span>
      {/if}
      <BoutonAide onclick={() => (aide = true)} />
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

  {#if aide}<Aide titre="Aide du QCM Concepteur" texte={texteAide} onFermer={() => (aide = false)} />{/if}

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
    <main class="seul">{#key cleBases}<Reglages {base} {domaines} onOuvrirChemin={utiliser} onBases={(l) => changerBases(async () => l)} onOuvrir={ouvrirBase} onNouvelle={nouvelleBase} />{/key}</main>
  {:else if onglet === "pdf"}
    <main class="seul">{#key cleBases}<Pdf {domaines} plusieursBases={bases.length > 1} onReglages={() => (onglet = "reglages")} />{/key}</main>
  {:else if onglet === "paquet"}
    <main class="seul">{#key cleBases}<Paquet {domaines} {resumes} {bases} />{/key}</main>
  {:else if onglet === "tester"}
    <main class="seul"><Tester {domaines} /></main>
  {:else if onglet === "bilan"}
    <main class="seul">{#key resumes}<Bilan />{/key}</main>
  {:else}
    <main class="questions">
      {#if appareil.petit && edition === undefined}
        <div class="bascule" role="group" aria-label="Affichage">
          <button class={{ actif: !voirBases }} aria-pressed={!voirBases} onclick={() => (voirBases = false)}>Liste</button>
          <button class={{ actif: voirBases }} aria-pressed={voirBases} onclick={() => (voirBases = true)}>Bases et domaines</button>
        </div>
      {/if}
      {#if colonneVisible}
      <div class="gauche">
        <Bases {bases} onOuvrir={ouvrirBase} onNouvelle={nouvelleBase} onRetirer={retirerBases} onTravail={choisirTravail} />
        <Domaines
          {domaines}
          {nombres}
          selection={domaineChoisi}
          onSelectionner={(id) => { domaineChoisi = id; voirBases = false; }}
          onModifie={recharger}
        />
      </div>
      {/if}
      {#if edition !== undefined}
        <EditeurQuestion
          id={edition}
          {domaines}
          domaineParDefaut={domaineChoisi}
          {bases}
          baseQuestion={resumes.find((r) => r.id === edition)?.base ?? ""}
          numero={resumes.find((r) => r.id === edition)?.numero ?? null}
          onTermine={fermerEdition}
        />
      {:else if !appareil.petit || !voirBases}
        <ListeQuestions
          {resumes}
          {domaines}
          {domaineChoisi}
          {bases}
          onDomaine={(id) => (domaineChoisi = id)}
          onNouvelle={() => ouvrirQuestion(null)}
          onModifier={ouvrirQuestion}
          onModifie={recharger}
        />
      {/if}
    </main>
  {/if}

  <FenetreFichiers />

  {#if confirmerFermeture}
    <Confirmation
      titre="Fermer sans enregistrer ?"
      message="Ce que vous avez modifié dans cette question sera perdu."
      libelle="Fermer"
      onConfirmer={() => { confirmerFermeture = false; fermerEdition(); }}
      onAnnuler={() => (confirmerFermeture = false)}
    />
  {/if}

  {#if retirees}
    <div class="retrait carte" role="status">
      <span>
        {#if retirees.bases.length === 1}
          <strong>{retirees.bases[0].nom}</strong> retirée de la liste. Son fichier est conservé.
        {:else}
          <strong>{retirees.bases.length} bases</strong> retirées de la liste. Leurs fichiers sont conservés.
        {/if}
      </span>
      <button onclick={annulerRetrait}>Annuler le retrait</button>
    </div>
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
    /* Dans une fenêtre étroite, le nom de la base est coupé plutôt que les boutons. */
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .base span {
    min-width: 0;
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
    grid-template-columns: 260px minmax(0, 1fr);
    gap: 16px;
  }
  .gauche {
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  .gauche > :global(nav) {
    flex: 1;
    min-height: 0;
  }
  .seul {
    display: flex;
    flex-direction: column;
  }
  .retrait button {
    white-space: nowrap;
  }
  .retrait {
    position: fixed;
    bottom: 20px;
    left: 50%;
    transform: translateX(-50%);
    width: max-content;
    max-width: 90vw;
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 10px 16px;
    box-shadow: 0 4px 16px rgba(20, 24, 32, 0.2);
    z-index: 5;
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
