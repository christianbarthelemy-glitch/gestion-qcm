<script lang="ts">
  // Liste des questions d'un sujet, à réordonner par glisser-déposer ou avec les flèches.
  // Le glisser-déposer suit le pointeur (souris, stylet ou doigt) : il fonctionne de la même
  // façon sous Windows et sous Linux.
  import type { QuestionTiree } from "./api";

  let { questions = $bindable(), plusieursBases = false }: { questions: QuestionTiree[]; plusieursBases?: boolean } = $props();

  /** Rang de la question en cours de déplacement. */
  let glissee = $state<number | null>(null);

  function deplacer(de: number, vers: number) {
    if (de === vers || vers < 0 || vers >= questions.length) return;
    const liste = [...questions];
    const [q] = liste.splice(de, 1);
    liste.splice(vers, 0, q);
    questions = liste;
  }

  function retirer(i: number) {
    questions = questions.filter((_, j) => j !== i);
  }

  function commencer(e: PointerEvent, i: number) {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
    // Au doigt, seule la poignée déplace : ailleurs, le geste fait défiler la page.
    if (e.pointerType === "touch" && !(e.target as HTMLElement).closest(".poignee")) return;
    e.preventDefault();
    glissee = i;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
  }

  function suivre(e: PointerEvent) {
    if (glissee === null) return;
    const sous = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>("[data-rang]");
    if (!sous) return;
    const rang = Number(sous.dataset.rang);
    if (rang !== glissee) {
      deplacer(glissee, rang);
      glissee = rang;
    }
  }

  function finir() {
    glissee = null;
  }
</script>

<ol class="ordre">
  {#each questions as q, i (q.id)}
    <li
      data-rang={i}
      class={{ glissee: glissee === i }}
      onpointerdown={(e) => commencer(e, i)}
      onpointermove={suivre}
      onpointerup={finir}
      onpointercancel={finir}
    >
      <span class="poignee" aria-hidden="true">⠿</span>
      <span class="numero">{i + 1}.</span>
      <span class="enonce">{q.enonce || "(énoncé sans texte)"}</span>
      <span class="infos discret">
        niv. {q.niveau} · {q.type_question === "unique" ? "unique" : "multiples"}{#if plusieursBases}{" · "}{q.base.replace(/\.db$/i, "")}{/if}{#if q.medias}{" · "}<strong title="Le PDF le signale sans le contenir : passez-le vous-même pendant l'épreuve.">son ou vidéo à passer</strong>{/if}
      </span>
      <span class="actions">
        <button title="Monter" aria-label="Monter" disabled={i === 0} onclick={() => deplacer(i, i - 1)}>↑</button>
        <button title="Descendre" aria-label="Descendre" disabled={i === questions.length - 1} onclick={() => deplacer(i, i + 1)}>↓</button>
        <button title="Retirer du sujet" onclick={() => retirer(i)}>Retirer</button>
      </span>
    </li>
  {/each}
</ol>
{#if questions.length === 0}<p class="discret">Toutes les questions ont été retirées : tirez à nouveau.</p>{/if}

<style>
  .ordre {
    list-style: none;
    margin: 8px 0 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
    user-select: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px;
    border: 1px solid var(--bordure);
    border-radius: 6px;
    background: var(--surface);
    cursor: grab;
  }
  li.glissee {
    cursor: grabbing;
    border-color: var(--accent);
    background: var(--accent-clair);
    box-shadow: 0 2px 8px rgba(0, 0, 0, 0.12);
  }
  .poignee {
    touch-action: none;
    color: var(--discret);
  }
  .numero {
    width: 28px;
    text-align: right;
    font-weight: 600;
  }
  .enonce {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .infos {
    font-size: 12px;
    white-space: nowrap;
  }
  .actions {
    display: flex;
    gap: 4px;
  }
  .actions button {
    padding: 2px 8px;
  }
</style>
