<script lang="ts">
  import { blocs } from "./texte";

  // Texte saisi dans le Concepteur : paragraphes séparés par une ligne vide, le code
  // (plusieurs lignes ou indentation) en police à chasse fixe.
  let { texte, classe = "" }: { texte: string; classe?: string } = $props();
</script>

<span class={["texte", classe]}>
  {#each blocs(texte) as b, i (i)}
    {#if b.code}
      <code class="code">{b.texte}</code>
    {:else}
      <span class="para">{b.texte}</span>
    {/if}
  {/each}
</span>

<style>
  .texte {
    display: flex;
    flex-direction: column;
    gap: 0.5em;
    min-width: 0;
  }
  .para {
    display: block;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .code {
    display: block;
    white-space: pre;
    overflow-x: auto;
    font-family: var(--police-code);
    font-size: 0.92em;
    font-weight: 400;
    line-height: 1.45;
    background: rgba(127, 127, 127, 0.1);
    border: 1px solid rgba(127, 127, 127, 0.22);
    border-radius: 4px;
    padding: 6px 9px;
    tab-size: 4;
  }
</style>
