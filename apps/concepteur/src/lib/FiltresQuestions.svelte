<script lang="ts">
  // Filtres et recherche par mots clés d'une liste de questions.
  import type { Snippet } from "svelte";
  import { appareil } from "./appareil.svelte";
  import type { Domaine, InfoBase } from "./api";
  import type { Recherche } from "./filtres.svelte";
  import { decrire } from "./recherche";

  let {
    recherche,
    domaines,
    bases,
    onDomaine,
    children,
  }: {
    recherche: Recherche;
    domaines: Domaine[];
    bases: InfoBase[];
    onDomaine: (id: number | null) => void;
    /** Remplace la case « Afficher les questions désactivées ». */
    children?: Snippet;
  } = $props();

  // svelte-ignore state_referenced_locally
  const filtres = recherche.filtres;
  const plusieursBases = $derived(bases.length > 1);
  /** Petit écran : seul « Contient » reste affiché quand les autres filtres sont repliés. */
  let deplies = $state(false);

  function basculerNiveau(n: number) {
    filtres.niveaux = filtres.niveaux.includes(n) ? filtres.niveaux.filter((x) => x !== n) : [...filtres.niveaux, n];
  }

  /** Dans un formulaire, Entrée après des mots clés ne doit pas l'envoyer. */
  function sansValider(e: KeyboardEvent) {
    if (e.key === "Enter") e.preventDefault();
  }
</script>

<div class={["filtres", { repli: !deplies }]}>
  <label>Domaine
    <select value={recherche.domaine ?? ""} onchange={(e) => onDomaine(e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}>
      <option value="">Tous</option>
      {#each domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
    </select>
  </label>
  {#if plusieursBases}
    <label>Base
      <select value={recherche.base ?? ""} onchange={(e) => (filtres.base = e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}>
        <option value="">Toutes</option>
        {#each bases as b (b.uid)}<option value={b.uid}>{b.nom.replace(/\.db$/i, "")}</option>{/each}
      </select>
    </label>
  {/if}
  {#if recherche.niveaux.length > 1}
    <div class="niveaux" role="group" aria-label="Niveaux">
      <span class="discret">Niveau</span>
      <button type="button" class={{ actif: recherche.niveauxChoisis.length === 0 }} aria-pressed={recherche.niveauxChoisis.length === 0}
        onclick={() => (filtres.niveaux = [])}>Tous</button>
      {#each recherche.niveaux as n (n)}
        <button type="button" class={{ actif: recherche.niveauxChoisis.includes(n) }} aria-pressed={recherche.niveauxChoisis.includes(n)}
          title="Vous pouvez choisir plusieurs niveaux" onclick={() => basculerNiveau(n)}>{n}</button>
      {/each}
    </div>
  {/if}
  {#if children}{@render children()}{:else}<label class="case"><input type="checkbox" bind:checked={filtres.inactives} /> Afficher les questions désactivées</label>{/if}
</div>

<div class="filtres mots-cles">
  <label class="mots">Contient
    <input type="search" onkeydown={sansValider} bind:value={filtres.avec} placeholder={`boucle while ${recherche.separateur} "pour chaque"`} />
  </label>
  {#if appareil.petit}
    <button type="button" aria-expanded={deplies} onclick={() => (deplies = !deplies)}>Filtres{recherche.replies ? ` (${recherche.replies})` : ""}</button>
  {/if}
  <label class={["mots", { repli: !deplies }]}>Ne contient pas
    <input type="search" onkeydown={sansValider} bind:value={filtres.sans} placeholder={`mots interdits, séparés par ${recherche.separateur}`} />
  </label>
</div>
<div class={["filtres", { repli: !deplies }]}>
  <p class="discret comprise" aria-live="polite">
    {#if recherche.avec.length || recherche.sans.length}
      {#if recherche.avec.length}Contient : <strong>{decrire(recherche.avec)}</strong>.{/if}
      {#if recherche.sans.length}Ne contient pas : <strong>{decrire(recherche.sans)}</strong>.{/if}
    {:else}
      Un espace veut dire ET, {recherche.separateur} veut dire OU, les guillemets cherchent une expression exacte.
    {/if}
  </p>
  <label>Chercher dans
    <select bind:value={filtres.portee}>
      <option value="tout">Énoncé et propositions</option>
      <option value="enonce">Énoncé seulement</option>
      <option value="propositions">Propositions seulement</option>
    </select>
  </label>
</div>

<style>
  .filtres {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
  }
  .filtres select {
    max-width: 220px;
    margin-left: 4px;
  }
  .mots {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .mots input {
    flex: 1;
    min-width: 160px;
  }
  .niveaux {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .niveaux button {
    padding: 4px 10px;
  }
  .niveaux button.actif {
    background: var(--accent-clair);
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .comprise {
    flex: 1;
    margin: 0;
    font-size: 13px;
  }
  .case {
    display: flex;
    align-items: center;
    gap: 6px;
  }
</style>
