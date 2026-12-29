<script lang="ts">
  // Fenêtre d'aide : le guide d'utilisation du logiciel et son numéro de version.
  import { onMount } from "svelte";
  import { getVersion } from "@tauri-apps/api/app";
  import { marked } from "marked";
  import { horsPage } from "./horsPage";

  let { titre, texte, onFermer }: { titre: string; texte: string; onFermer: () => void } = $props();

  let version = $state("");
  // Le texte de l'aide est livré avec le logiciel : aucun contenu extérieur n'est affiché.
  const html = $derived(marked.parse(texte, { async: false }) as string);

  onMount(() => {
    getVersion()
      .then((v) => (version = v))
      .catch(() => (version = ""));
  });

  function touche(e: KeyboardEvent) {
    if (e.key === "Escape") onFermer();
  }
</script>

<svelte:window onkeydown={touche} />

<div class="voile" role="presentation" {@attach horsPage} onclick={(e) => e.target === e.currentTarget && onFermer()}>
  <div class="fenetre carte" role="dialog" aria-modal="true" aria-labelledby="titre-aide" tabindex="-1">
    <header>
      <div>
        <h2 id="titre-aide">{titre}</h2>
        {#if version}<p class="discret">Version {version}</p>{/if}
      </div>
      <button class="principal" onclick={onFermer}>Fermer</button>
    </header>
    <article class="contenu">
      {@html html}
    </article>
  </div>
</div>

<style>
  .voile {
    position: fixed;
    inset: 0;
    background: rgba(15, 23, 42, 0.45);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 50;
  }
  .fenetre {
    width: min(860px, calc(100vw - 40px));
    height: calc(100vh - 60px);
    display: flex;
    flex-direction: column;
    padding: 0;
    outline: none;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 16px 24px;
    border-bottom: 1px solid var(--bordure);
  }
  header p {
    margin: 2px 0 0;
  }
  .contenu {
    overflow-y: auto;
    padding: 8px 24px 24px;
    line-height: 1.5;
  }
  .contenu :global(h2) {
    margin: 22px 0 8px;
    font-size: 18px;
  }
  .contenu :global(h3) {
    margin: 16px 0 6px;
    font-size: 15px;
  }
  .contenu :global(p) {
    margin: 6px 0;
  }
  .contenu :global(ul),
  .contenu :global(ol) {
    margin: 6px 0;
    padding-left: 22px;
  }
  .contenu :global(li) {
    margin: 3px 0;
  }
  .contenu :global(code) {
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
    font-size: 13px;
    background: var(--fond, #f3f4f6);
    padding: 1px 4px;
    border-radius: 4px;
  }
  .contenu :global(pre) {
    background: rgba(127, 127, 127, 0.1);
    border-radius: 4px;
    padding: 8px 10px;
    font-family: var(--police-code);
    font-size: 13px;
    overflow-x: auto;
  }
  .contenu :global(pre code) {
    background: none;
    padding: 0;
  }
  .contenu :global(table) {
    border-collapse: collapse;
    margin: 8px 0;
    width: 100%;
  }
  .contenu :global(th),
  .contenu :global(td) {
    border: 1px solid var(--bordure);
    padding: 6px 8px;
    text-align: left;
    vertical-align: top;
  }
  .contenu :global(th) {
    background: var(--fond, #f3f4f6);
  }
  @media (max-width: 640px), (max-height: 480px) {
    .fenetre {
      width: 100vw;
      height: 100vh;
      border: none;
      border-radius: 0;
    }
    header {
      padding: 10px 14px;
    }
    .contenu {
      padding: 4px 14px 20px;
      overflow-wrap: anywhere;
    }
  }
</style>
