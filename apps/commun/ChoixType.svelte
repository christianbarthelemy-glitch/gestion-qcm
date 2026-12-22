<script lang="ts">
  // Choix du type de questions d'une série : les deux, réponse unique ou réponses multiples.
  import type { ChoixType } from "./api";

  let { valeur = $bindable(null), impose = null }: { valeur?: ChoixType; impose?: ChoixType } = $props();
</script>

{#if impose}
  <p class="discret">
    Questions {impose === "unique" ? "à réponse unique" : "à réponses multiples"} seulement (choix du formateur).
  </p>
{:else}
  <label
    >Type de questions
    <select bind:value={valeur}>
      <option value={null}>Toutes</option>
      <option value="unique">Réponse unique seulement</option>
      <option value="multiple">Réponses multiples seulement</option>
    </select>
  </label>
{/if}

<style>
  label {
    display: flex;
    align-items: center;
    gap: 8px;
  }
</style>
