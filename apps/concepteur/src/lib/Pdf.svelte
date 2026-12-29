<script lang="ts">
  // Sujets PDF à remplir (à l'écran ou sur papier), corrigés, correction des PDF rendus.
  import { onMount, untrack } from "svelte";
  import ChoixType from "@qcm/commun/ChoixType.svelte";
  import { estMobile } from "./appareil.svelte";
  import { choisirFichiers, enregistrerSous, mobile, type Publication } from "./fichiers.svelte";
  import { enErreur, passation, pdf, type Domaine, type EnTetePdf, type PdfCorrige, type QuestionTiree, type ChoixType as ChoixTypeValeur } from "./api";
  import OrdreQuestions from "./OrdreQuestions.svelte";

  let {
    domaines,
    onReglages,
    plusieursBases = false,
  }: { domaines: Domaine[]; onReglages: () => void; plusieursBases?: boolean } = $props();

  /** Questions tirées, dans l'ordre du futur sujet ; `null` tant que rien n'est tiré. */
  let tirees = $state<QuestionTiree[] | null>(null);

  let enTete = $state<EnTetePdf | null>(null);
  let domaineId = $state(untrack(() => domaines[0]?.id ?? 0));
  let niveauMin = $state(1);
  let niveauMax = $state(3);
  let nombre = $state(20);
  let typeQuestion = $state<ChoixTypeValeur>(null);
  let disponibles = $state<number | null>(null);
  let message = $state("");
  let erreur = $state("");
  /** Mobile : le sujet et le corrigé, prêts à être envoyés. */
  let publies = $state<Publication | null>(null);
  let copies = $state<PdfCorrige[]>([]);

  let page = $state<HTMLDivElement>();
  // Un message apparaît en haut de la page : on y remonte pour qu'il soit vu.
  $effect(() => {
    if (message || erreur) page?.scrollTo({ top: 0, behavior: "smooth" });
  });

  onMount(async () => {
    try {
      enTete = await pdf.enTete();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  });

  $effect(() => {
    const [d, min, max, t] = [domaineId, niveauMin, niveauMax, typeQuestion];
    if (!d || min < 1 || max < min) {
      disponibles = 0;
      return;
    }
    passation
      .disponibles(d, min, max, t)
      .then((n) => (disponibles = n))
      .catch((e) => (erreur = enErreur(e).message));
  });

  const valide = $derived(disponibles !== null && nombre >= 1 && nombre <= disponibles);

  const nomFichier = (t: string) =>
    (t.trim() || "sujet").normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^A-Za-z0-9-]+/g, "-").toLowerCase();

  async function tirer(e?: SubmitEvent) {
    e?.preventDefault();
    erreur = "";
    message = "";
    try {
      tirees = await pdf.tirer({ domaine_id: domaineId, niveau_min: niveauMin, niveau_max: niveauMax, nombre, type_question: typeQuestion });
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function generer() {
    erreur = "";
    message = "";
    if (!tirees?.length) return;
    try {
      const chemin = await enregistrerSous("pdf", "Enregistrer le sujet", `${nomFichier(enTete?.titre ?? "")}.pdf`);
      if (!chemin) return;
      publies = null;
      const r = await pdf.generer(
        tirees.map((q) => q.id),
        chemin,
      );
      if (estMobile()) publies = await mobile.publier("pdf", [r.sujet, r.corrige]);
      message = `Sujet de ${r.questions} questions enregistré, avec son corrigé : ${publies ? publies.emplacement : r.corrige}`;
      tirees = null;
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function envoyer(adresse: string) {
    try {
      await mobile.partager([adresse]);
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function corriger() {
    erreur = "";
    message = "";
    try {
      const choix = await choisirFichiers("pdf", "PDF remplis à corriger");
      if (choix.length) copies = await pdf.corriger(choix);
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }
</script>

<div class="page" bind:this={page}>
  {#if message}
    <div class="succes">
      {message}
      {#if publies}
        <div class="boutons">
          <button onclick={() => envoyer(publies!.adresses[0])}>Envoyer le sujet…</button>
          <button onclick={() => envoyer(publies!.adresses[1])}>Envoyer le corrigé…</button>
        </div>
      {/if}
    </div>
  {/if}
  {#if erreur}<p class="erreur">{erreur}</p>{/if}

  <section class="carte">
    <h2>Créer un sujet PDF</h2>
    <p class="discret">
      Le sujet se remplit à l'écran (Nom, Prénom, Date et cases à cocher) ou s'imprime. Tirez les questions, mettez-les
      dans l'ordre voulu, puis créez le sujet ; son corrigé est enregistré à côté.
    </p>
    <form onsubmit={tirer}>
      <fieldset>
        <legend>En-tête</legend>
        <div class="resume-en-tete">
          {#if enTete && (enTete.organisme || enTete.titre)}
            <span>{[enTete.organisme, enTete.titre].filter(Boolean).join(" – ")}{enTete.logo ? ", avec logo" : ""}</span>
          {:else}
            <span class="discret">Aucun en-tête : le sujet commencera par les champs Nom, Prénom et Date.</span>
          {/if}
          <button type="button" onclick={onReglages}>Modifier dans les réglages…</button>
        </div>
      </fieldset>

      <fieldset>
        <legend>Série</legend>
        {#if domaines.length === 0}
          <p>Créez d'abord un domaine et des questions.</p>
        {:else}
          <label>Domaine
            <select bind:value={domaineId}>
              {#each domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
            </select>
          </label>
          <div class="ligne">
            <label>Niveaux de <input type="number" min="1" bind:value={niveauMin} class="court" /></label>
            <label>à <input type="number" min={niveauMin} bind:value={niveauMax} class="court" /></label>
            <ChoixType bind:valeur={typeQuestion} />
            <label>Nombre de questions <input type="number" min="1" max={disponibles ?? undefined} bind:value={nombre} class="court" /></label>
          </div>
          <p class={["discret", { erreur: disponibles !== null && !valide }]}>
            {disponibles ?? "…"} question{(disponibles ?? 0) > 1 ? "s" : ""} active{(disponibles ?? 0) > 1 ? "s" : ""} disponible{(disponibles ?? 0) > 1 ? "s" : ""} pour ce domaine et ces niveaux.
          </p>
        {/if}
      </fieldset>
      <div><button type="submit" class={{ principal: !tirees }} disabled={!valide}>{tirees ? "Tirer à nouveau" : "Tirer les questions"}</button></div>
    </form>
  </section>

  {#if tirees}
    <section class="carte">
      <h2>Ordre des questions</h2>
      <p class="discret">Faites glisser une question pour la placer où vous voulez, ou utilisez les flèches. Les propositions de chaque question seront mélangées dans le sujet.</p>
      <OrdreQuestions bind:questions={tirees} {plusieursBases} />
      <div class="boutons">
        <button class="principal" onclick={generer} disabled={tirees.length === 0}>Créer le sujet et le corrigé…</button>
        <button onclick={() => (tirees = null)}>Annuler</button>
      </div>
    </section>
  {/if}

  <section class="carte">
    <h2>Corriger des PDF remplis</h2>
    <p class="discret">Choisissez les sujets remplis à l'écran et rendus par les candidats ; le barème est « tout ou rien ».</p>
    <div><button onclick={corriger}>Corriger des PDF…</button></div>
    {#if copies.length > 0}
      <table>
        <thead><tr><th>Candidat</th><th>Date</th><th>Score</th><th>Fichier</th></tr></thead>
        <tbody>
          {#each copies as c, i (i)}
            {#if c.erreur}
              <tr><td colspan="4"><span class="erreur-texte">{c.fichier}</span> : {c.erreur}</td></tr>
            {:else}
              <tr>
                <td><strong>{(c.nom || "?").toUpperCase()}</strong> {c.prenom}</td>
                <td>{c.date}</td>
                <td>
                  <strong>{c.justes} / {c.total}</strong>
                  <span class="discret">({c.total ? Math.round((100 * c.justes) / c.total) : 0} %)</span>
                  {#if c.modifiees.length}
                    <div class="erreur-texte petit">Questions modifiées depuis l'impression, comptées fausses : {c.modifiees.join(", ")}</div>
                  {/if}
                </td>
                <td class="discret">{c.fichier}</td>
              </tr>
            {/if}
          {/each}
        </tbody>
      </table>
    {/if}
  </section>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 820px;
    overflow-y: auto;
    padding-bottom: 20px;
  }
  section {
    padding: 18px 24px;
  }
  p {
    margin: 6px 0;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-top: 8px;
  }
  fieldset {
    border: 1px solid var(--bordure);
    border-radius: var(--rayon);
    padding: 10px 16px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
  }
  legend {
    font-weight: 600;
    padding: 0 6px;
  }
  label {
    color: var(--texte);
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .court {
    width: 76px;
  }
  .ligne {
    display: flex;
    gap: 16px;
  }
  .resume-en-tete {
    display: flex;
    gap: 12px;
    align-items: center;
    justify-content: space-between;
  }
  .succes {
    background: var(--succes-clair);
    color: var(--succes);
    border-radius: var(--rayon);
    padding: 8px 12px;
  }
  .erreur-texte {
    color: var(--danger);
    font-weight: 600;
  }
  .petit {
    font-size: 12px;
    font-weight: 400;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    margin-top: 10px;
  }
  th,
  td {
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--bordure);
    vertical-align: top;
  }
  .boutons {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
</style>
