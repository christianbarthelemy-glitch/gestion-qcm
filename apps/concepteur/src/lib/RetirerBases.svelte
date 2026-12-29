<script lang="ts">
  // Choix des bases à retirer de la liste. Les fichiers ne sont ni modifiés ni supprimés.
  import type { InfoBase } from "./api";

  let {
    bases,
    onRetirer,
    onAnnuler,
  }: {
    bases: InfoBase[];
    onRetirer: (uids: number[]) => void;
    onAnnuler: () => void;
  } = $props();

  let choix = $state<number[]>([]);
  const toutes = $derived(choix.length === bases.length);
  /** Sans cela, les lecteurs d'écran restent sur la page dessous. */
  const prendreFocus = (fenetre: HTMLElement) => fenetre.focus();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onAnnuler()} />

<div class="voile" role="presentation" onclick={onAnnuler}>
  <div class="carte fenetre" role="dialog" aria-modal="true" aria-labelledby="retrait-titre" tabindex="-1"
    {@attach prendreFocus}
    onclick={(e) => e.stopPropagation()} onkeydown={() => {}}>
    <h3 id="retrait-titre">Retirer des bases de la liste</h3>
    <p class="discret">Cochez les bases à retirer. Leurs fichiers restent sur l'appareil : «&nbsp;Ouvrir…&nbsp;» les remet dans la liste.</p>
    <ul>
      {#each bases as b (b.uid)}
        <li>
          <label title={b.chemin}>
            <input type="checkbox" value={b.uid} bind:group={choix} />
            <span class="nom">{b.nom}</span>
            <span class="discret">{b.questions} question{b.questions > 1 ? "s" : ""}</span>
          </label>
        </li>
      {/each}
    </ul>
    <div class="actions">
      <button class="tout" onclick={() => (choix = toutes ? [] : bases.map((b) => b.uid))}>{toutes ? "Tout décocher" : "Tout cocher"}</button>
      <button onclick={onAnnuler}>Annuler</button>
      <button class="principal" disabled={choix.length === 0} onclick={() => onRetirer($state.snapshot(choix))}>
        Retirer{choix.length ? ` (${choix.length})` : ""}
      </button>
    </div>
  </div>
</div>

<style>
  .voile {
    position: fixed;
    inset: 0;
    background: rgba(20, 24, 32, 0.35);
    display: grid;
    place-items: center;
    z-index: 10;
  }
  .fenetre {
    width: min(520px, 90vw);
    max-height: 85vh;
    outline: none;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  p {
    margin: 0;
    line-height: 1.45;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    border: 1px solid var(--bordure);
    border-radius: 6px;
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    color: var(--texte);
    cursor: pointer;
  }
  label:hover {
    background: var(--accent-clair);
  }
  .nom {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .tout {
    margin-right: auto;
  }
</style>
