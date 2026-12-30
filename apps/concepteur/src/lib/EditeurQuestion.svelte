<script lang="ts">
  import { contientCode } from "@qcm/commun/texte";

  /** Nombre de lignes d'une zone de texte, pour qu'elle s'agrandisse avec son contenu. */
  const lignes = (texte: string) => Math.min(20, texte.split("\n").length + (texte.includes("\n") ? 1 : 0));
  // Création et modification d'une question : énoncé, niveau, type, propositions, images, sons
  // et vidéos.
  import { onDestroy, tick, untrack } from "svelte";
  import { api, medias, enErreur, type Domaine, type ErreurApi, type InfoBase, type Question } from "./api";
  import Images from "./Images.svelte";
  import Medias from "./Medias.svelte";

  const MIN = 2;
  const MAX = 8;

  let {
    id,
    domaines,
    domaineParDefaut,
    onTermine,
    bases = [],
    baseQuestion = "",
    numero = null,
  }: {
    /** Bases ouvertes : avec plusieurs, une nouvelle question choisit la sienne. */
    bases?: InfoBase[];
    /** Base d'une question existante (nom du fichier), affichée pour mémoire. */
    baseQuestion?: string;
    /** Numéro d'ordre d'une question existante dans sa base. */
    numero?: number | null;
    /** `null` pour une nouvelle question. */
    id: number | null;
    domaines: Domaine[];
    domaineParDefaut: number | null;
    /** Appelé après enregistrement (avec `true`) ou annulation (`false`). */
    onTermine: (enregistree: boolean) => void;
  } = $props();

  function vierge(): Question {
    return {
      id: null,
      domaine_id: domaineParDefaut ?? domaines[0]?.id ?? 0,
      niveau: 1,
      type_question: "unique",
      enonce: "",
      explication: "",
      active: true,
      reponses: [
        { id: null, texte: "", correcte: true, images: [], medias: [] },
        { id: null, texte: "", correcte: false, images: [], medias: [] },
      ],
      images: [],
      medias: [],
    };
  }

  let question = $state<Question | null>(null);
  let erreur = $state<ErreurApi | null>(null);
  let enCours = $state(false);
  let encoreUne = $state(false);
  let boiteErreur = $state<HTMLDivElement>();
  let baseCible = $state<number | null>(untrack(() => bases.find((b) => b.travail)?.uid ?? null));

  // Les fichiers choisis et non enregistrés ne servent plus une fois l'éditeur fermé.
  onDestroy(() => void medias.oublier());

  // Recharger seulement quand on change de question.
  $effect(() => {
    const idCourant = id;
    erreur = null;
    if (idCourant === null) {
      question = untrack(vierge);
    } else {
      question = null;
      api
        .question(idCourant)
        .then((q) => (question = { ...q, explication: q.explication ?? "" }))
        .catch((e) => (erreur = enErreur(e)));
    }
  });

  function changerType(type: "unique" | "multiple") {
    const q = question!;
    q.type_question = type;
    if (type === "unique") {
      // Garder au plus une bonne réponse : la première cochée.
      let vue = false;
      for (const r of q.reponses) {
        if (r.correcte && !vue) vue = true;
        else r.correcte = false;
      }
    }
  }

  function cocher(index: number, valeur: boolean) {
    const q = question!;
    if (q.type_question === "unique") {
      q.reponses.forEach((r, i) => (r.correcte = i === index));
    } else {
      q.reponses[index].correcte = valeur;
    }
  }

  function ajouterReponse() {
    question!.reponses.push({ id: null, texte: "", correcte: false, images: [], medias: [] });
  }

  function retirerReponse(index: number) {
    question!.reponses.splice(index, 1);
  }

  function deplacer(index: number, sens: -1 | 1) {
    const r = question!.reponses;
    [r[index], r[index + sens]] = [r[index + sens], r[index]];
  }

  async function enregistrer(e: SubmitEvent) {
    e.preventDefault();
    erreur = null;
    enCours = true;
    try {
      const q = $state.snapshot(question!) as Question;
      await api.enregistrerQuestion(q, id === null ? baseCible : null);
      if (encoreUne && id === null) {
        // Enchaîner : même domaine, même niveau, même type, champs vidés.
        const suivante = vierge();
        suivante.domaine_id = q.domaine_id;
        suivante.niveau = q.niveau;
        question = suivante;
        await medias.oublier();
        if (q.type_question === "multiple") changerType("multiple");
      } else {
        onTermine(true);
      }
    } catch (e) {
      erreur = enErreur(e);
      await tick();
      boiteErreur?.scrollIntoView({ behavior: "smooth", block: "center" });
    } finally {
      enCours = false;
    }
  }

  const lettre = (i: number) => String.fromCharCode(65 + i);
</script>

<section class="carte editeur">
  <header>
    <h2>{id === null ? "Nouvelle question" : `Modifier la question${numero === null ? "" : ` n° ${numero}`}`}</h2>
    <button onclick={() => onTermine(false)}>Fermer sans enregistrer</button>
  </header>

  {#if question}
    <form onsubmit={enregistrer}>
      {#if erreur}
        <div class="erreur" role="alert" bind:this={boiteErreur}>
          {erreur.message}
          {#if erreur.details.length}<ul>{#each erreur.details as d}<li>{d}</li>{/each}</ul>{/if}
        </div>
      {/if}

      {#if bases.length > 1}
        <div class="ligne">
          {#if id === null}
            <label>Base
              <select bind:value={baseCible}>
                {#each bases as b (b.uid)}<option value={b.uid}>{b.nom}</option>{/each}
              </select>
            </label>
          {:else}
            <p class="discret">Base : <strong>{baseQuestion}</strong></p>
          {/if}
        </div>
      {/if}

      <div class="ligne">
        <label>Domaine
          <select bind:value={question.domaine_id}>
            {#each domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
          </select>
        </label>
        <label>Niveau
          <input type="number" min="1" max="99" class="niveau" bind:value={question.niveau} />
        </label>
        <fieldset>
          <legend>Type</legend>
          <label class="choix">
            <input type="radio" name="type" checked={question.type_question === "unique"}
              onchange={() => changerType("unique")} /> Une seule bonne réponse
          </label>
          <label class="choix">
            <input type="radio" name="type" checked={question.type_question === "multiple"}
              onchange={() => changerType("multiple")} /> Plusieurs bonnes réponses possibles
          </label>
        </fieldset>
        <label class="choix active">
          <input type="checkbox" bind:checked={question.active} /> Active (peut être tirée)
        </label>
      </div>

      <p class="discret aide-saisie">Chaque texte peut tenir sur plusieurs lignes. Pour du code, séparez-le de la phrase par une ligne vide : un paragraphe de plusieurs lignes, ou qui commence par une espace, s'affiche en police à chasse fixe, avec son indentation.</p>
      <label class="bloc">Énoncé
        <textarea rows={Math.max(3, lignes(question.enonce))} bind:value={question.enonce} placeholder="Texte de la question"
          class={{ code: contientCode(question.enonce) }}></textarea>
      </label>
      <Images bind:images={question.images} libelle="Image pour l'énoncé" />
      <Medias bind:medias={question.medias} libelle="Son ou vidéo pour l'énoncé" />

      <div class="propositions">
        <h3>Propositions <span class="discret">({question.reponses.length} sur {MAX} au maximum ; cochez la ou les bonnes réponses)</span></h3>
        {#each question.reponses as reponse, i (i)}
          <div class={["proposition", { correcte: reponse.correcte }]}>
            <span class="lettre">{lettre(i)}</span>
            <label class="bonne" title="Bonne réponse">
              <input
                type={question.type_question === "unique" ? "radio" : "checkbox"}
                name="bonne"
                checked={reponse.correcte}
                onchange={(e) => cocher(i, e.currentTarget.checked)}
              />
              Bonne
            </label>
            <div class="contenu">
              <textarea bind:value={reponse.texte} placeholder="Texte de la proposition {lettre(i)}"
                aria-label="Texte de la proposition {lettre(i)}" rows={lignes(reponse.texte)}
                class={{ code: contientCode(reponse.texte) }}></textarea>
              <Images bind:images={reponse.images} libelle="Image" petit />
              <Medias bind:medias={reponse.medias} />
            </div>
            <div class="outils">
              <button type="button" title="Monter" aria-label="Monter la proposition {lettre(i)}"
                disabled={i === 0} onclick={() => deplacer(i, -1)}>↑</button>
              <button type="button" title="Descendre" aria-label="Descendre la proposition {lettre(i)}"
                disabled={i === question.reponses.length - 1} onclick={() => deplacer(i, 1)}>↓</button>
              <button type="button" class="danger" title="Retirer" aria-label="Retirer la proposition {lettre(i)}"
                disabled={question.reponses.length <= MIN} onclick={() => retirerReponse(i)}>×</button>
            </div>
          </div>
        {/each}
        <button type="button" onclick={ajouterReponse} disabled={question.reponses.length >= MAX}>
          + Ajouter une proposition
        </button>
      </div>

      <label class="bloc"><span>Explication <span class="discret">(facultative, affichée au candidat avec la correction)</span></span>
        <textarea rows={Math.max(2, lignes(question.explication ?? ""))} bind:value={question.explication}
          class={{ code: contientCode(question.explication) }}></textarea>
      </label>

      <footer>
        {#if id === null}
          <label class="choix"><input type="checkbox" bind:checked={encoreUne} /> Enchaîner avec une nouvelle question</label>
        {/if}
        <button type="button" onclick={() => onTermine(false)}>Annuler</button>
        <button type="submit" class="principal" disabled={enCours}>Enregistrer</button>
      </footer>
    </form>
  {:else if erreur}
    <p class="erreur">{erreur.message}</p>
  {:else}
    <p class="discret">Chargement…</p>
  {/if}
</section>

<style>
  section {
    padding: 16px 20px;
    overflow-y: auto;
    min-height: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 16px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 980px;
  }
  .ligne {
    display: flex;
    flex-wrap: wrap;
    gap: 20px;
    align-items: flex-end;
  }
  .ligne > label {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .ligne > label.choix {
    flex-direction: row;
    padding-bottom: 6px;
  }
  .niveau {
    width: 80px;
  }
  fieldset {
    border: none;
    padding: 0;
    margin: 0;
    display: flex;
    gap: 14px;
  }
  legend {
    color: var(--discret);
    margin-bottom: 4px;
    padding: 0;
  }
  .choix {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--texte);
  }
  .bloc {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  textarea {
    resize: vertical;
    tab-size: 4;
  }
  textarea.code {
    font-family: var(--police-code);
    font-size: 13px;
    white-space: pre;
    overflow-x: auto;
  }
  .aide-saisie {
    margin: 0;
    font-size: 13px;
  }
  h3 {
    font-size: 14px;
    margin-bottom: 8px;
  }
  h3 .discret {
    font-weight: 400;
  }
  .propositions {
    display: flex;
    flex-direction: column;
    gap: 8px;
    align-items: flex-start;
  }
  .proposition {
    width: 100%;
    display: grid;
    grid-template-columns: 28px 80px 1fr auto;
    gap: 10px;
    align-items: start;
    padding: 10px;
    border: 1px solid var(--bordure);
    border-radius: var(--rayon);
  }
  .proposition.correcte {
    background: var(--succes-clair);
    border-color: var(--succes);
  }
  .lettre {
    font-weight: 600;
    padding-top: 6px;
    text-align: center;
  }
  .bonne {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-top: 6px;
    color: var(--texte);
  }
  .contenu {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-width: 0;
  }
  .outils {
    display: flex;
    gap: 4px;
  }
  .outils button {
    padding: 4px 9px;
  }
  footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    position: sticky;
    bottom: -16px;
    background: var(--surface);
    padding: 12px 0;
    border-top: 1px solid var(--bordure);
  }
  footer .choix {
    margin-right: auto;
  }
</style>
