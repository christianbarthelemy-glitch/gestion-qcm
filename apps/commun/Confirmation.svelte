<script lang="ts">
  import { horsPage } from "./horsPage";

  // Fenêtre de confirmation avant une action qui ne peut pas être annulée.
  let {
    titre,
    message,
    libelle = "Supprimer",
    danger = true,
    onConfirmer,
    onAnnuler,
  }: {
    titre: string;
    message: string;
    libelle?: string;
    /** Bouton rouge pour une action destructrice. */
    danger?: boolean;
    onConfirmer: () => void;
    onAnnuler: () => void;
  } = $props();

  function touche(e: KeyboardEvent) {
    if (e.key === "Escape") onAnnuler();
  }
</script>

<svelte:window onkeydown={touche} />

<div class="voile" role="presentation" {@attach horsPage} onclick={onAnnuler}>
  <div
    class="carte fenetre"
    role="alertdialog"
    aria-modal="true"
    aria-labelledby="confirmation-titre"
    tabindex="-1"
    onclick={(e) => e.stopPropagation()}
    onkeydown={() => {}}
  >
    <h3 id="confirmation-titre">{titre}</h3>
    <p>{message}</p>
    <div class="actions">
      <button onclick={onAnnuler}>Annuler</button>
      <button class={["principal", { "danger-plein": danger }]} onclick={onConfirmer}>{libelle}</button>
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
    width: min(440px, 90vw);
    padding: 20px;
    outline: none;
  }
  p {
    margin: 12px 0 20px;
    line-height: 1.45;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .danger-plein {
    background: var(--danger);
    border-color: var(--danger);
  }
</style>
