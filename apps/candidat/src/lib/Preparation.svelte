<script lang="ts">
  // Choix de la série. Les réglages (correction, chronomètre) sont ceux du paquet.
  import { untrack } from "svelte";
  import ChoixType from "@qcm/commun/ChoixType.svelte";
  import { candidat, enErreur, type InfoPaquet, type Serie, type ChoixType as ChoixTypeValeur } from "./api";

  let { paquet, onDemarrer }: { paquet: InfoPaquet; onDemarrer: (serie: Serie) => void } = $props();

  const dernier = (l: number[]) => l[l.length - 1] ?? 1;
  let domaineId = $state(untrack(() => paquet.domaines[0]?.id ?? 0));
  const domaine = $derived(paquet.domaines.find((d) => d.id === domaineId));
  const niveaux = $derived(domaine?.niveaux ?? []);
  let niveauMin = $state(untrack(() => paquet.domaines[0]?.niveaux[0] ?? 1));
  let niveauMax = $state(untrack(() => dernier(paquet.domaines[0]?.niveaux ?? [1])));
  let nombre = $state(10);
  let nom = $state("");
  let prenom = $state("");
  let typeQuestion = $state<ChoixTypeValeur>(null);
  let disponibles = $state<number | null>(null);
  let erreur = $state("");

  function changerDomaine() {
    niveauMin = niveaux[0] ?? 1;
    niveauMax = dernier(niveaux);
  }

  $effect(() => {
    const [d, min, max, t] = [domaineId, niveauMin, niveauMax, typeQuestion];
    if (max < min) {
      disponibles = 0;
      return;
    }
    candidat
      .disponibles(d, min, max, t)
      .then((n) => {
        disponibles = n;
        if (nombre > n) nombre = n;
      })
      .catch((e) => (erreur = enErreur(e).message));
  });

  const identifie = $derived(!paquet.examen || (nom.trim() !== "" && prenom.trim() !== ""));
  const valide = $derived(disponibles !== null && nombre >= 1 && nombre <= disponibles && identifie);
  const r = $derived(paquet.reglages);

  async function demarrer(e: SubmitEvent) {
    e.preventDefault();
    erreur = "";
    try {
      onDemarrer(
        await candidat.demarrer(
          { domaine_id: domaineId, niveau_min: niveauMin, niveau_max: niveauMax, nombre, type_question: typeQuestion },
          paquet.examen ? { nom, prenom } : null,
        ),
      );
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }
</script>

<section class="carte">
  <h2>{paquet.examen ? "Examen" : "Nouvelle série d'entraînement"}</h2>
  <form onsubmit={demarrer}>
    {#if paquet.examen}
      <fieldset>
        <legend>Candidat</legend>
        <div class="ligne">
          <label>Nom <input bind:value={nom} autocomplete="off" autocorrect="off" spellcheck="false" /></label>
          <label>Prénom <input bind:value={prenom} autocomplete="off" autocorrect="off" spellcheck="false" /></label>
        </div>
      </fieldset>
    {/if}

    <fieldset>
      <legend>Série</legend>
      <label>Domaine
        <select bind:value={domaineId} onchange={changerDomaine}>
          {#each paquet.domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
        </select>
      </label>
      <div class="ligne">
        <label>Niveaux de
          <select bind:value={niveauMin}>{#each niveaux as n}<option value={n}>{n}</option>{/each}</select>
        </label>
        <label>à
          <select bind:value={niveauMax}>{#each niveaux as n}<option value={n} disabled={n < niveauMin}>{n}</option>{/each}</select>
        </label>
      </div>
      <ChoixType bind:valeur={typeQuestion} impose={paquet.type_impose} />
      <label>Nombre de questions
        <input type="number" min="1" max={disponibles ?? undefined} bind:value={nombre} class="court" />
        <span class="discret">sur {disponibles ?? "…"} disponible{(disponibles ?? 0) > 1 ? "s" : ""}</span>
      </label>
      {#if disponibles !== null && nombre > disponibles}
        <p class="erreur">Au plus {disponibles} : une question n'est jamais posée deux fois dans une série.</p>
      {/if}
    </fieldset>

    <p class="discret reglages">
      {#if paquet.examen}
        Vous verrez votre score auprès du formateur : la copie est enregistrée chiffrée à la fin de l'examen.
      {:else if r.mode === "immediate"}
        Vous saurez après chaque question si votre réponse est juste.
      {:else}
        Votre résultat s'affichera quand vous rendrez la série.
      {/if}
      {#if r.duree_minutes}<strong>Durée limitée à {r.duree_minutes} minutes.</strong>{/if}
    </p>

    {#if erreur}<p class="erreur">{erreur}</p>{/if}
    <div><button type="submit" class="principal" disabled={!valide}>Commencer</button></div>
  </form>
</section>

<style>
  section {
    padding: 20px 24px;
    max-width: 680px;
    overflow-y: auto;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-top: 12px;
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
    flex-wrap: wrap;
    gap: 16px;
  }
  .court {
    width: 76px;
  }
  .reglages {
    margin: 0;
  }
  p.erreur {
    margin: 0;
  }
  @media (max-width: 640px) {
    section {
      padding: 14px 12px;
    }
    fieldset {
      padding: 10px 12px 12px;
      min-width: 0;
    }
    label,
    form :global(label) {
      flex-wrap: wrap;
    }
    select,
    input:not(.court) {
      max-width: 100%;
    }
    button.principal {
      width: 100%;
    }
  }
</style>
