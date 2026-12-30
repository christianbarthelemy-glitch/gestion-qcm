<script lang="ts">
  // Choix des questions d'un paquet : par domaine, ou une à une avec les mêmes filtres et le même
  // tableau que l'onglet « Questions ».
  import type { Domaine, InfoBase, Resume } from "./api";
  import FiltresQuestions from "./FiltresQuestions.svelte";
  import TableQuestions from "./TableQuestions.svelte";
  import { choixPaquet as choix, creerRecherche, effacerFiltres, filtresPaquet, idsPaquet as ids } from "./filtres.svelte";

  let {
    actives,
    domaines,
    bases,
  }: {
    /** Questions actives de toutes les bases ouvertes. */
    actives: Resume[];
    domaines: Domaine[];
    bases: InfoBase[];
  } = $props();

  const estChoisie = (id: number) => !choix.touche || ids.has(id);

  const domaine = $derived(domaines.some((d) => d.id === choix.domaine) ? choix.domaine : null);
  const recherche = creerRecherche(filtresPaquet, () => ({ resumes: actives, bases, domaine }));
  const visibles = $derived(
    choix.seulementChoisies ? recherche.visibles.filter((r) => estChoisie(r.id)) : recherche.visibles,
  );
  const choisiesVisibles = $derived(visibles.filter((r) => estChoisie(r.id)).length);
  const choisies = $derived(actives.filter((r) => estChoisie(r.id)).length);

  const parDomaine = $derived(
    domaines
      .map((d) => {
        const questions = actives.filter((r) => r.domaine_id === d.id);
        return { ...d, questions, nombre: questions.filter((r) => estChoisie(r.id)).length };
      })
      .filter((d) => d.questions.length > 0),
  );

  function changer(questions: Resume[], oui: boolean) {
    if (!choix.touche) {
      for (const r of actives) ids.add(r.id);
      choix.touche = true;
    }
    for (const r of questions) {
      if (oui) ids.add(r.id);
      else ids.delete(r.id);
    }
  }

  function basculer(id: number) {
    changer(actives.filter((r) => r.id === id), !estChoisie(id));
  }

  function toutAfficher() {
    effacerFiltres(filtresPaquet);
    choix.domaine = null;
    choix.seulementChoisies = false;
  }
</script>

<div class="choix-domaines" role="group" aria-label="Domaines du paquet">
  <div class="titre">
    <strong>Domaines</strong>
    <button type="button" onclick={() => changer(actives, true)} disabled={choisies === actives.length}>Tous les domaines</button>
    <button type="button" onclick={() => changer(actives, false)} disabled={choisies === 0}>Aucun domaine</button>
  </div>
  <div class="cases">
    {#each parDomaine as d (d.id)}
      <label class="choix">
        <input type="checkbox" checked={d.nombre === d.questions.length} indeterminate={d.nombre > 0 && d.nombre < d.questions.length}
          onchange={(e) => changer(d.questions, e.currentTarget.checked)} />
        <span>{d.nom} <span class="discret">({d.nombre} sur {d.questions.length})</span></span>
      </label>
    {/each}
  </div>
</div>

<div class="liste-questions choix-questions">
  <p class="discret">
    Pour choisir question par question, filtrez puis cochez. Une question cochée reste dans le paquet même quand un filtre la masque.
  </p>
  <FiltresQuestions {recherche} {domaines} {bases} onDomaine={(id) => (choix.domaine = id)}>
    <label class="case"><input type="checkbox" bind:checked={choix.seulementChoisies} /> Seulement les questions choisies</label>
  </FiltresQuestions>

  <div class="groupe" role="group" aria-label="Choisir les questions affichées">
    <button type="button" onclick={() => changer(visibles, true)} disabled={choisiesVisibles === visibles.length}>Tout sélectionner</button>
    <button type="button" onclick={() => changer(visibles, false)} disabled={choisiesVisibles === 0}>Tout désélectionner</button>
    <span class="discret" aria-live="polite">
      {visibles.length} affichée{visibles.length > 1 ? "s" : ""}, dont {choisiesVisibles} choisie{choisiesVisibles > 1 ? "s" : ""}
    </span>
    {#if recherche.filtree || choix.seulementChoisies}<button type="button" class="lien" onclick={toutAfficher}>Effacer les filtres</button>{/if}
  </div>

  {#if visibles.length}
    <TableQuestions
      {visibles}
      {domaines}
      montrerDomaine={domaine === null}
      plusieursBases={bases.length > 1}
      estCochee={estChoisie}
      onCocher={(id) => basculer(id)}
      onToutCocher={(oui) => changer(visibles, oui)}
      onEnonce={basculer}
      titreEnonce="Choisir ou retirer cette question"
    />
  {:else}
    <p class="discret vide">{actives.length ? "Aucune question ne correspond aux filtres." : "Aucune question active dans les bases ouvertes."}</p>
  {/if}
</div>

<style>
  .titre,
  .groupe {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
  }
  .cases {
    display: flex;
    flex-wrap: wrap;
    gap: 6px 20px;
    margin-top: 8px;
    max-height: 180px;
    overflow-y: auto;
  }
  .choix {
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--texte);
  }
  .choix-questions {
    display: flex;
    flex-direction: column;
    gap: 10px;
    border-top: 1px solid var(--bordure);
    margin-top: 6px;
    padding-top: 10px;
  }
  .choix-questions p {
    margin: 0;
  }
  .groupe {
    padding: 8px 10px;
    background: var(--fond);
    border-radius: 6px;
  }
  .choix-questions :global(.defilement) {
    max-height: 380px;
    border: 1px solid var(--bordure);
    border-radius: 6px;
  }
  .vide {
    text-align: center;
    padding: 16px 0;
  }
</style>
