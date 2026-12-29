<script lang="ts">
  // Bases ouvertes : en ouvrir, en créer, en retirer de la liste, choisir la base de travail.
  import { surRetour } from "./appareil.svelte";
  import type { InfoBase } from "./api";
  import RetirerBases from "./RetirerBases.svelte";

  let {
    bases,
    onOuvrir,
    onNouvelle,
    onRetirer,
    onTravail,
  }: {
    bases: InfoBase[];
    onOuvrir: () => void;
    onNouvelle: () => void;
    /** Retire des bases de la liste, sans toucher à leurs fichiers. */
    onRetirer: (uids: number[]) => void;
    onTravail: (uid: number) => void;
  } = $props();

  let choixRetrait = $state(false);
  surRetour(() => choixRetrait, () => (choixRetrait = false));

  const sansExtension = (nom: string) => nom.replace(/\.db$/i, "");
</script>

<section class="carte">
  <h3>Bases ouvertes</h3>
  <ul>
    {#each bases as b (b.uid)}
      <li class={{ travail: b.travail }}>
        <button
          class="nom"
          title={b.travail
            ? `${b.chemin}\nBase de travail : les nouveaux domaines et questions y sont créés.`
            : `${b.chemin}\nCliquez pour en faire la base de travail.`}
          onclick={() => onTravail(b.uid)}
        >
          <span class="etoile" aria-label={b.travail ? "Base de travail" : ""}>{b.travail ? "★" : "☆"}</span>
          <span class="texte">{sansExtension(b.nom)}</span>
          <span class="compte">{b.questions}</span>
        </button>
        <button class="fermer" title="Retirer de la liste (le fichier est conservé)" aria-label={`Retirer ${b.nom} de la liste`}
          onclick={() => onRetirer([b.uid])}>×</button>
      </li>
    {/each}
  </ul>
  {#if bases.length > 1}
    <p class="discret aide">★ Base de travail. Les tirages utilisent toutes les bases ouvertes.</p>
  {/if}
  <div class="boutons">
    <button onclick={onOuvrir}>Ouvrir…</button>
    <button onclick={onNouvelle}>Nouvelle…</button>
    <button title="Retirer une ou plusieurs bases de la liste ; leurs fichiers sont conservés"
      onclick={() => (choixRetrait = true)}>Retirer…</button>
  </div>
</section>

{#if choixRetrait}
  <RetirerBases
    {bases}
    onRetirer={(uids) => { choixRetrait = false; onRetirer(uids); }}
    onAnnuler={() => (choixRetrait = false)}
  />
{/if}

<style>
  section {
    padding: 12px 14px;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  h3 {
    font-size: 15px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 180px;
    overflow-y: auto;
  }
  li {
    display: flex;
    align-items: center;
    border-radius: 6px;
  }
  li.travail {
    background: var(--accent-clair);
  }
  .nom {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    border: none;
    background: none;
    padding: 5px 6px;
    text-align: left;
  }
  .etoile {
    color: var(--accent);
  }
  .texte {
    flex: 1;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  li.travail .texte {
    font-weight: 600;
    color: var(--accent);
  }
  .compte {
    font-size: 12px;
    color: var(--discret);
  }
  .fermer {
    flex: none;
    width: 28px;
    height: 28px;
    margin-right: 2px;
    padding: 0;
    background: var(--surface);
    color: var(--discret);
    font-size: 17px;
    line-height: 1;
  }
  .fermer:hover:not(:disabled) {
    color: var(--danger);
    border-color: var(--danger);
    background: var(--danger-clair);
  }
  .aide {
    font-size: 12px;
    margin: 0;
  }
  .boutons {
    display: flex;
    gap: 6px;
  }
  .boutons button {
    flex: 1;
    padding: 6px 4px;
  }
</style>
