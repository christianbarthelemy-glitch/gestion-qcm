<script lang="ts">
  // Tableau de questions à cocher, commun à l'onglet « Questions » et au contenu d'un paquet.
  import type { Snippet } from "svelte";
  import type { Domaine, Resume } from "./api";

  let {
    visibles,
    domaines,
    montrerDomaine,
    plusieursBases,
    estCochee,
    onCocher,
    onToutCocher,
    onEnonce,
    titreEnonce,
    actions,
  }: {
    visibles: Resume[];
    domaines: Domaine[];
    montrerDomaine: boolean;
    /** Une étiquette indique alors la base de chaque question. */
    plusieursBases: boolean;
    estCochee: (id: number) => boolean;
    onCocher: (id: number, oui: boolean) => void;
    onToutCocher: (oui: boolean) => void;
    /** Clic sur l'énoncé. */
    onEnonce: (id: number) => void;
    titreEnonce: string;
    /** Boutons au bout de chaque ligne. */
    actions?: Snippet<[Resume]>;
  } = $props();

  const nomDomaine = $derived(new Map(domaines.map((d) => [d.id, d.nom])));
  const nombre = $derived(visibles.filter((r) => estCochee(r.id)).length);
</script>

<div class="defilement">
  <table>
    <thead>
      <tr>
        <th class="l-case">
          <input type="checkbox" checked={nombre === visibles.length} indeterminate={nombre > 0 && nombre < visibles.length}
            aria-label="Sélectionner toutes les questions affichées"
            onchange={(e) => onToutCocher(e.currentTarget.checked)} />
        </th>
        <th class="l-numero" title="Numéro d'ordre de la question dans sa base">N°</th>
        <th>Énoncé</th>
        {#if montrerDomaine}<th class="l-domaine">Domaine</th>{/if}
        <th class="l-niveau">Niveau</th>
        <th class="l-type">Type</th>
        <th class="l-props">Propositions</th>
        {#if actions}<th class="l-actions"></th>{/if}
      </tr>
    </thead>
    <tbody>
      {#each visibles as r (r.id)}
        <tr data-id={r.id} class={{ desactivee: !r.active, choisie: estCochee(r.id) }}>
          <td class="cocher">
            <label>
              <input type="checkbox" checked={estCochee(r.id)} aria-label={`Sélectionner la question n° ${r.numero}`}
                onchange={(e) => onCocher(r.id, e.currentTarget.checked)} />
            </label>
          </td>
          <td class="numero">{r.numero}</td>
          <td class="enonce">
            <button type="button" class="lien" onclick={() => onEnonce(r.id)} title={titreEnonce}>
              {r.enonce || "(énoncé sans texte)"}
            </button>
            {#if !r.active}<span class="badge inactive">désactivée</span>{/if}
            {#if plusieursBases}<span class="badge base" title={`Base : ${r.base}`}>{r.base.replace(/\.db$/i, "")}</span>{/if}
            {#if r.nb_images > 0}<span class="badge">{r.nb_images} image{r.nb_images > 1 ? "s" : ""}</span>{/if}
            {#if r.nb_medias > 0}<span class="badge">{r.nb_medias} son{r.nb_medias > 1 ? "s" : ""} ou vidéo{r.nb_medias > 1 ? "s" : ""}</span>{/if}
          </td>
          {#if montrerDomaine}<td class="c-domaine">{nomDomaine.get(r.domaine_id)}</td>{/if}
          <td class="c-niveau">{r.niveau}</td>
          <td class="c-type">{r.type_question === "unique" ? "Réponse unique" : "Réponses multiples"}</td>
          <td class="c-props">{r.nb_reponses}</td>
          {#if actions}<td class="actions">{@render actions(r)}</td>{/if}
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .defilement {
    overflow: auto;
    flex: 1;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    /* Colonnes de largeur fixe : l'énoncé prend la place qui reste, sans déborder. */
    table-layout: fixed;
  }
  .l-case {
    width: 40px;
  }
  /* Toute la cellule se clique, pas seulement la petite case. */
  .cocher {
    padding: 0;
  }
  .cocher label {
    display: block;
    padding: 8px;
    cursor: pointer;
  }
  .l-case input,
  .cocher input {
    width: 16px;
    height: 16px;
    margin: 0;
    vertical-align: middle;
  }
  .choisie td {
    background: var(--accent-clair);
  }
  .l-numero {
    width: 52px;
  }
  .numero {
    color: var(--discret);
    font-variant-numeric: tabular-nums;
  }
  .l-domaine {
    width: 130px;
  }
  .l-niveau {
    width: 64px;
  }
  .l-type {
    width: 100px;
  }
  .l-props {
    width: 100px;
  }
  .l-actions {
    width: 270px;
  }
  td {
    overflow-wrap: anywhere;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--surface);
    text-align: left;
    font-weight: 600;
    color: var(--discret);
    border-bottom: 1px solid var(--bordure);
    padding: 8px;
  }
  td {
    border-bottom: 1px solid var(--bordure);
    padding: 8px;
    vertical-align: top;
  }
  .enonce .lien {
    text-align: left;
    color: var(--texte);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    padding: 0;
  }
  .enonce .lien:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  .enonce .badge {
    margin-top: 4px;
    margin-right: 4px;
  }
  .desactivee td {
    color: var(--discret);
  }
  .actions {
    white-space: nowrap;
    text-align: right;
  }
  .badge.base {
    background: var(--accent-clair);
    color: var(--accent);
  }
  .actions :global(button) {
    padding: 3px 8px;
    font-size: 13px;
  }
</style>
