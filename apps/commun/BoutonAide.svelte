<script lang="ts">
  // Bouton « Aide » en forme de bouée.
  let { onclick }: { onclick: () => void } = $props();
</script>

<button class="bouee" title="Aide" aria-label="Aide" {onclick}>
  <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
    <circle cx="12" cy="12" r="9" fill="none" stroke="currentColor" stroke-width="2" />
    <circle cx="12" cy="12" r="4" fill="none" stroke="currentColor" stroke-width="2" />
    <path d="M5.6 5.6l3.6 3.6M14.8 14.8l3.6 3.6M18.4 5.6l-3.6 3.6M9.2 14.8l-3.6 3.6" stroke="currentColor" stroke-width="3" />
  </svg>
</button>

<style>
  .bouee {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    padding: 6px;
    color: var(--discret);
  }
  .bouee:hover {
    color: var(--accent);
    background: var(--accent-clair);
  }
</style>
