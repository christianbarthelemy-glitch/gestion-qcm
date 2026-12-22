<script lang="ts">
  // Choix de la série : domaine, tranche de niveaux, nombre de questions et réglages.
  import { untrack } from "svelte";
  import ChoixType from "@qcm/commun/ChoixType.svelte";
  import { enErreur, passation, type Domaine, type Reglages, type Serie, type ChoixType as ChoixTypeValeur } from "../api";

  let {
    domaines,
    onDemarrer,
  }: { domaines: Domaine[]; onDemarrer: (serie: Serie) => void } = $props();

  let domaineId = $state(untrack(() => domaines[0]?.id ?? 0));
  let niveauMin = $state(1);
  let niveauMax = $state(3);
  let nombre = $state(10);
  let mode = $state<"immediate" | "fin">("fin");
  let chrono = $state(false);
  let minutes = $state(20);
  let afficherCorrige = $state(false);
  let typeQuestion = $state<ChoixTypeValeur>(null);
  let disponibles = $state<number | null>(null);
  let erreur = $state("");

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

  const nombreValide = $derived(disponibles !== null && nombre >= 1 && nombre <= disponibles);

  async function demarrer(e: SubmitEvent) {
    e.preventDefault();
    erreur = "";
    const reglages: Reglages = {
      mode,
      duree_minutes: chrono ? minutes : null,
      afficher_corrige: afficherCorrige,
    };
    try {
      onDemarrer(
        await passation.demarrer(
          { domaine_id: domaineId, niveau_min: niveauMin, niveau_max: niveauMax, nombre, type_question: typeQuestion },
          reglages,
        ),
      );
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }
</script>

<section class="carte">
  <h2>Tester comme un candidat</h2>
  <p class="discret">
    Tirez une série exactement comme le fera le logiciel Candidat, pour vérifier vos questions avant de les exporter.
  </p>

  {#if domaines.length === 0}
    <p>Créez d'abord un domaine et des questions.</p>
  {:else}
    <form onsubmit={demarrer}>
      <fieldset>
        <legend>Série</legend>
        <label>Domaine
          <select bind:value={domaineId}>
            {#each domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
          </select>
        </label>
        <div class="ligne">
          <label>Niveaux de <input type="number" min="1" bind:value={niveauMin} class="court" /></label>
          <label>à <input type="number" min={niveauMin} bind:value={niveauMax} class="court" /></label>
        </div>
        <ChoixType bind:valeur={typeQuestion} />
        <label>Nombre de questions
          <input type="number" min="1" max={disponibles ?? undefined} bind:value={nombre} class="court" />
        </label>
        <p class={["info", { erreur: disponibles !== null && !nombreValide }]}>
          {#if disponibles === null}
            …
          {:else if disponibles === 0}
            Aucune question active pour ce domaine et ces niveaux.
          {:else if nombre > disponibles}
            Seulement {disponibles} question{disponibles > 1 ? "s" : ""} disponible{disponibles > 1 ? "s" : ""} : une question n'est jamais posée deux fois dans une série.
          {:else}
            {disponibles} question{disponibles > 1 ? "s" : ""} disponible{disponibles > 1 ? "s" : ""}.
          {/if}
        </p>
      </fieldset>

      <fieldset>
        <legend>Correction</legend>
        <label class="choix"><input type="radio" bind:group={mode} value="immediate" /> Immédiate : juste ou faux après chaque question</label>
        <label class="choix"><input type="radio" bind:group={mode} value="fin" /> À la fin : résultat après la remise de la série</label>
        <label class="choix"><input type="checkbox" bind:checked={afficherCorrige} /> Montrer les bonnes réponses et les explications</label>
      </fieldset>

      <fieldset>
        <legend>Chronomètre</legend>
        <label class="choix">
          <input type="checkbox" bind:checked={chrono} /> Limiter la durée à
          <input type="number" min="1" max="600" bind:value={minutes} class="court" disabled={!chrono} /> minutes
        </label>
      </fieldset>

      {#if erreur}<p class="erreur">{erreur}</p>{/if}
      <div><button type="submit" class="principal" disabled={!nombreValide}>Commencer la série</button></div>
    </form>
  {/if}
</section>

<style>
  section {
    padding: 20px 24px;
    max-width: 720px;
    overflow-y: auto;
  }
  section > p {
    margin: 4px 0 20px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  fieldset {
    border: 1px solid var(--bordure);
    border-radius: var(--rayon);
    padding: 12px 16px 14px;
    display: flex;
    flex-direction: column;
    gap: 10px;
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
  .ligne {
    display: flex;
    gap: 16px;
  }
  .court {
    width: 76px;
  }
  .info {
    margin: 0;
    color: var(--discret);
  }
  .info.erreur {
    padding: 6px 10px;
  }
</style>
