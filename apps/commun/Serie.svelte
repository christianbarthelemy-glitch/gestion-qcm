<script lang="ts">
  import Texte from "./Texte.svelte";
  // Une série en cours : une question à la fois, chronomètre, correction selon le mode.
  import { onDestroy, onMount, tick, untrack } from "svelte";
  import { deroulement, enErreur, urlImage, type BilanSerie, type Correction, type Serie } from "./api";
  import Confirmation from "./Confirmation.svelte";
  import Lecteur from "./Lecteur.svelte";

  let {
    serie,
    onTerminee,
    onAbandon,
  }: {
    serie: Serie;
    onTerminee: (bilan: BilanSerie) => void;
    onAbandon: () => void;
  } = $props();

  // Une série ne change pas pendant qu'elle se déroule : on fige sa valeur de départ.
  const depart = untrack(() => serie);
  const total = depart.questions.length;
  const immediate = depart.reglages.mode === "immediate";

  let index = $state(0);
  let choix = $state<number[][]>(depart.questions.map(() => []));
  let corrections = $state<(Correction | null)[]>(depart.questions.map(() => null));
  let restant = $state<number | null>(
    depart.reglages.duree_minutes ? depart.reglages.duree_minutes * 60 : null,
  );
  let confirmerRemise = $state(false);
  let erreur = $state("");
  let enCours = $state(false);
  let boiteRetour = $state<HTMLDivElement>();
  let progression = $state<HTMLDivElement>();
  let minuteur: ReturnType<typeof setInterval> | undefined;

  const question = $derived(serie.questions[index]);
  const correction = $derived(corrections[index]);
  const verrouillee = $derived(immediate && correction !== null);
  const repondues = $derived(
    immediate ? corrections.filter((c) => c !== null).length : choix.filter((c) => c.length > 0).length,
  );

  onMount(() => {
    if (restant !== null) {
      const fin = Date.now() + restant * 1000;
      minuteur = setInterval(() => {
        restant = Math.max(0, Math.ceil((fin - Date.now()) / 1000));
        if (Date.now() >= fin) remettre(true);
      }, 250);
    }
  });
  onDestroy(() => clearInterval(minuteur));

  // Sur téléphone, les numéros tiennent sur une ligne qui défile : la question courante reste visible.
  $effect(() => {
    progression?.children[index]?.scrollIntoView({ block: "nearest", inline: "center" });
  });

  async function basculer(id: number) {
    if (verrouillee) return;
    const actuel = choix[index];
    if (question.type_question === "unique") {
      choix[index] = [id];
    } else {
      choix[index] = actuel.includes(id) ? actuel.filter((c) => c !== id) : [...actuel, id];
    }
    if (!immediate) {
      // En mode « à la fin », chaque changement est transmis aussitôt au cœur.
      try {
        if (choix[index].length) await deroulement.repondre(index, choix[index]);
        else await deroulement.effacer(index);
      } catch (e) {
        erreur = enErreur(e).message;
      }
    }
  }

  async function valider() {
    erreur = "";
    try {
      corrections[index] = await deroulement.repondre(index, choix[index]);
      await tick();
      boiteRetour?.scrollIntoView({ behavior: "smooth", block: "nearest" });
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function remettre(finDuTemps = false) {
    if (enCours) return;
    enCours = true;
    clearInterval(minuteur);
    confirmerRemise = false;
    try {
      const bilan = await deroulement.terminer();
      onTerminee(finDuTemps ? { ...bilan, temps_ecoule: true } : bilan);
    } catch (e) {
      erreur = enErreur(e).message;
      enCours = false;
    }
  }

  function demanderRemise() {
    if (repondues < total) confirmerRemise = true;
    else remettre(false);
  }

  function etatProposition(id: number): string {
    if (!correction?.bonnes_reponses) return "";
    if (correction.bonnes_reponses.includes(id)) return "bonne";
    return choix[index].includes(id) ? "fausse" : "";
  }

  const horloge = (s: number) => `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
  const lettre = (i: number) => String.fromCharCode(65 + i);
</script>

<section class="carte">
  <header>
    <div>
      <strong>Question {index + 1} sur {total}</strong>
      <span class="discret"> · {repondues} répondue{repondues > 1 ? "s" : ""}</span>
    </div>
    {#if restant !== null}
      <div class={["chrono", { urgent: restant <= 60 }]} role="timer" aria-live="off">
        Temps restant {horloge(restant)}
      </div>
    {/if}
    <button onclick={onAbandon}>Abandonner</button>
  </header>

  <div class="progression" aria-hidden="true" bind:this={progression}>
    {#each serie.questions as _, i}
      <button
        class={[
          "point",
          {
            courant: i === index,
            repondu: immediate ? corrections[i] !== null : choix[i].length > 0,
            juste: immediate && corrections[i]?.juste === true,
            faux: immediate && corrections[i]?.juste === false,
          },
        ]}
        tabindex="-1"
        title="Question {i + 1}"
        onclick={() => (index = i)}>{i + 1}</button
      >
    {/each}
  </div>

  <article>
    <p class="consigne">
      {question.type_question === "unique" ? "Une seule réponse possible" : "Plusieurs réponses possibles"}
    </p>
    {#if question.enonce}<h2 class="enonce"><Texte texte={question.enonce} /></h2>{/if}
    {#each question.images as image}
      <img class="illustration" src={urlImage(image)} alt={image.nom} />
    {/each}
    {#each question.medias as media (media.id)}
      <div class="media"><Lecteur {media} /></div>
    {/each}

    <ul class="propositions">
      {#each question.propositions as p, i (p.id)}
        <li>
          <label class={["proposition", etatProposition(p.id), { choisie: choix[index].includes(p.id), verrouillee }]}>
            <input
              type={question.type_question === "unique" ? "radio" : "checkbox"}
              name="proposition"
              checked={choix[index].includes(p.id)}
              disabled={verrouillee}
              onchange={() => basculer(p.id)}
            />
            <span class="lettre">{lettre(i)}</span>
            <span class="contenu">
              {#if p.texte}<Texte texte={p.texte} />{:else if p.medias.length && !p.images.length}<span class="discret">{p.medias[0].mime.startsWith("video/") ? "Vidéo" : "Son"} ci-dessous</span>{/if}
              {#each p.images as image}<img src={urlImage(image)} alt={image.nom} />{/each}
            </span>
          </label>
          <!-- Hors de l'étiquette : écouter une proposition ne la choisit pas. -->
          {#each p.medias as media (media.id)}
            <div class="media-proposition">
              <Lecteur {media} libelle={`${media.mime.startsWith("video/") ? "Vidéo" : "Son"} de la proposition ${lettre(i)}`} />
            </div>
          {/each}
        </li>
      {/each}
    </ul>

    {#if correction}
      <div class={["retour", correction.juste ? "juste" : "faux"]} role="status" bind:this={boiteRetour}>
        <strong>{correction.juste ? "Juste" : "Faux"}</strong>
        {#if correction.explication}<div class="explication"><Texte texte={correction.explication} /></div>{/if}
      </div>
    {/if}
    {#if erreur}<p class="erreur">{erreur}</p>{/if}
  </article>

  <footer>
    <button onclick={() => (index -= 1)} disabled={index === 0}>← Précédente</button>
    {#if immediate && !verrouillee}
      <button class="principal" onclick={valider} disabled={choix[index].length === 0}>Valider ma réponse</button>
    {:else if index < total - 1}
      <button class="principal" onclick={() => (index += 1)}>Suivante →</button>
    {/if}
    <button class={index === total - 1 || repondues === total ? "principal" : ""} onclick={demanderRemise} disabled={enCours}>
      {immediate ? "Voir mon résultat" : "Remettre la série"}
    </button>
  </footer>
</section>

{#if confirmerRemise}
  <Confirmation
    titre="Remettre la série ?"
    message={`${total - repondues} question${total - repondues > 1 ? "s sont" : " est"} sans réponse et ${total - repondues > 1 ? "seront comptées" : "sera comptée"} comme fausse${total - repondues > 1 ? "s" : ""}.`}
    libelle="Remettre"
    danger={false}
    onConfirmer={() => remettre(false)}
    onAnnuler={() => (confirmerRemise = false)}
  />
{/if}

<style>
  section {
    padding: 16px 24px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-height: 0;
    max-width: 960px;
    width: 100%;
    margin: 0 auto;
  }
  header {
    display: flex;
    align-items: center;
    gap: 16px;
  }
  header > div:first-child {
    margin-right: auto;
  }
  .chrono {
    font-variant-numeric: tabular-nums;
    font-weight: 600;
    padding: 4px 10px;
    border-radius: 6px;
    background: var(--fond);
  }
  .chrono.urgent {
    background: var(--danger-clair);
    color: var(--danger);
  }
  .progression {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .point {
    width: 30px;
    height: 26px;
    padding: 0;
    font-size: 12px;
    color: var(--discret);
  }
  .point.repondu {
    background: var(--accent-clair);
    color: var(--accent);
    border-color: transparent;
  }
  .point.juste {
    background: var(--succes-clair);
    color: var(--succes);
  }
  .point.faux {
    background: var(--danger-clair);
    color: var(--danger);
  }
  .point.courant {
    border: 2px solid var(--accent);
  }
  article {
    overflow-y: auto;
    flex: 1;
  }
  .consigne {
    margin: 0 0 6px;
    color: var(--discret);
    font-size: 13px;
  }
  .enonce {
    font-size: 18px;
    line-height: 1.4;
    margin-bottom: 12px;
  }
  .enonce :global(.code) {
    font-size: 15px;
  }
  .illustration {
    display: block;
    max-width: 100%;
    max-height: 280px;
    margin-bottom: 12px;
    border-radius: 6px;
  }
  .media {
    margin-bottom: 12px;
  }
  .media-proposition {
    margin: 6px 0 4px 14px;
  }
  .propositions {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .proposition {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px 14px;
    border: 1px solid var(--bordure);
    border-radius: var(--rayon);
    cursor: pointer;
    color: var(--texte);
  }
  /* Au doigt, le survol resterait affiché et ferait croire à une réponse choisie. */
  @media (hover: hover) {
    .proposition:hover:not(.verrouillee) {
      border-color: var(--accent);
    }
  }
  .proposition.choisie {
    background: var(--accent-clair);
    border-color: var(--accent);
  }
  .proposition.bonne {
    background: var(--succes-clair);
    border-color: var(--succes);
  }
  .proposition.fausse {
    background: var(--danger-clair);
    border-color: var(--danger);
  }
  .proposition.verrouillee {
    cursor: default;
  }
  .lettre {
    font-weight: 600;
  }
  .contenu {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
    flex: 1;
  }
  .contenu img {
    max-width: 320px;
    max-height: 160px;
    border-radius: 4px;
  }
  .retour {
    margin-top: 14px;
    padding: 12px 14px;
    border-radius: var(--rayon);
  }
  .retour.juste {
    background: var(--succes-clair);
    color: var(--succes);
  }
  .retour.faux {
    background: var(--danger-clair);
    color: var(--danger);
  }
  .retour .explication {
    margin: 6px 0 0;
    color: var(--texte);
  }
  footer {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
    border-top: 1px solid var(--bordure);
    padding-top: 12px;
  }
  footer button:first-child {
    margin-right: auto;
  }
  @media (pointer: coarse) {
    .point {
      min-width: 40px;
      min-height: 36px;
      font-size: 14px;
    }
  }
  /* Téléphone, debout ou couché : tout défile ensemble, seuls les boutons du bas restent en place. */
  @media (max-width: 640px), (max-height: 480px) {
    section {
      padding: 12px 12px 0;
      gap: 10px;
      overflow-y: auto;
      flex: 1;
    }
    header {
      flex-wrap: wrap;
      gap: 8px;
    }
    .progression {
      flex-wrap: nowrap;
      flex-shrink: 0;
      overflow-x: auto;
      scrollbar-width: none;
    }
    .point {
      flex-shrink: 0;
    }
    article {
      overflow-y: visible;
      flex: 1 0 auto;
    }
    .contenu img {
      max-width: 100%;
    }
    footer {
      position: sticky;
      bottom: 0;
      background: var(--surface);
      padding: 8px 0;
    }
  }
  @media (max-width: 640px) {
    footer {
      flex-wrap: wrap;
    }
    footer button {
      flex: 1 1 40%;
    }
  }
</style>
