<script lang="ts">
  // Liste des domaines : sélection, ajout, renommage et suppression (si vide).
  import { surRetour } from "./appareil.svelte";
  import { api, enErreur, type Domaine } from "./api";
  import Confirmation from "@qcm/commun/Confirmation.svelte";

  let {
    domaines,
    selection,
    nombres,
    onSelectionner,
    onModifie,
  }: {
    domaines: Domaine[];
    selection: number | null;
    /** Nombre de questions par domaine (toutes, actives ou non). */
    nombres: Map<number, number>;
    onSelectionner: (id: number | null) => void;
    onModifie: () => void;
  } = $props();

  let nouveau = $state("");
  let enEdition = $state<number | null>(null);
  let nomEdite = $state("");
  let aSupprimer = $state<Domaine | null>(null);
  let erreur = $state("");
  surRetour(() => aSupprimer !== null, () => (aSupprimer = null));

  const total = $derived([...nombres.values()].reduce((a, b) => a + b, 0));

  async function ajouter(e: SubmitEvent) {
    e.preventDefault();
    erreur = "";
    try {
      const d = await api.creerDomaine(nouveau);
      nouveau = "";
      onModifie();
      onSelectionner(d.id);
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  function commencerEdition(d: Domaine) {
    enEdition = d.id;
    nomEdite = d.nom;
    erreur = "";
  }

  async function renommer(d: Domaine) {
    try {
      await api.modifierDomaine({ ...d, nom: nomEdite });
      enEdition = null;
      onModifie();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function supprimer() {
    const d = aSupprimer!;
    aSupprimer = null;
    try {
      await api.supprimerDomaine(d.id);
      if (selection === d.id) onSelectionner(null);
      onModifie();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }
</script>

<nav class="carte">
  <h2>Domaines</h2>
  <ul>
    <li>
      <button class={["ligne", { choisi: selection === null }]} onclick={() => onSelectionner(null)}>
        <span>Tous les domaines</span><span class="badge">{total}</span>
      </button>
    </li>
    {#each domaines as d (d.id)}
      <li>
        {#if enEdition === d.id}
          <form class="edition" onsubmit={(e) => { e.preventDefault(); renommer(d); }}>
            <!-- svelte-ignore a11y_autofocus -->
            <input bind:value={nomEdite} aria-label="Nouveau nom du domaine" autofocus />
            <button type="submit" class="principal">OK</button>
            <button type="button" onclick={() => (enEdition = null)}>Annuler</button>
          </form>
        {:else}
          <div class="avec-actions">
            <button class={["ligne", { choisi: selection === d.id }]} onclick={() => onSelectionner(d.id)}>
              <span>{d.nom}</span><span class="badge">{nombres.get(d.id) ?? 0}</span>
            </button>
            <span class="actions">
              <button class="lien" title="Renommer" onclick={() => commencerEdition(d)}>Renommer</button>
              <button
                class="lien danger"
                title={(nombres.get(d.id) ?? 0) > 0 ? "Le domaine doit être vide pour être supprimé" : "Supprimer"}
                disabled={(nombres.get(d.id) ?? 0) > 0}
                onclick={() => (aSupprimer = d)}>Supprimer</button
              >
            </span>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  <form class="ajout" onsubmit={ajouter}>
    <input bind:value={nouveau} placeholder="Nouveau domaine" aria-label="Nom du nouveau domaine" />
    <button type="submit" disabled={!nouveau.trim()}>Ajouter</button>
  </form>
  {#if erreur}<p class="erreur">{erreur}</p>{/if}
</nav>

{#if aSupprimer}
  <Confirmation
    titre="Supprimer le domaine ?"
    message={`Le domaine « ${aSupprimer.nom} » sera supprimé définitivement.`}
    onConfirmer={supprimer}
    onAnnuler={() => (aSupprimer = null)}
  />
{/if}

<style>
  nav {
    padding: 16px 12px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  h2 {
    font-size: 15px;
    padding: 0 6px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    flex: 1;
  }
  .ligne {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 8px;
    border: none;
    background: none;
    text-align: left;
    padding: 8px;
  }
  .ligne span:first-child {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .ligne:hover {
    background: var(--fond);
  }
  .ligne.choisi {
    background: var(--accent-clair);
    color: var(--accent);
    font-weight: 600;
  }
  .avec-actions .actions {
    display: none;
    padding: 0 4px 4px;
    font-size: 12px;
  }
  .avec-actions:hover .actions,
  .avec-actions:focus-within .actions {
    display: flex;
    gap: 4px;
  }
  /* Au doigt, pas de survol : les actions restent affichées. */
  @media (hover: none) {
    .avec-actions .actions {
      display: flex;
      gap: 4px;
    }
  }
  .lien.danger {
    color: var(--danger);
  }
  .edition,
  .ajout {
    display: flex;
    gap: 6px;
  }
  .edition input,
  .ajout input {
    flex: 1;
    min-width: 0;
  }
  .edition {
    padding: 4px 0;
  }
  .erreur {
    margin: 0;
  }
</style>
