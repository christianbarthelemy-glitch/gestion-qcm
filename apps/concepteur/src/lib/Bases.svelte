<script lang="ts">
  // Bases ouvertes : en ouvrir, en créer, en fermer, choisir la base de travail.
  import type { InfoBase } from "./api";

  let {
    bases,
    onOuvrir,
    onNouvelle,
    onFermer,
    onTravail,
  }: {
    bases: InfoBase[];
    onOuvrir: () => void;
    onNouvelle: () => void;
    onFermer: (uid: number) => void;
    onTravail: (uid: number) => void;
  } = $props();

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
        <button class="fermer" title="Fermer cette base (le fichier n'est pas modifié)" aria-label={`Fermer ${b.nom}`}
          onclick={() => onFermer(b.uid)}>×</button>
      </li>
    {/each}
  </ul>
  {#if bases.length > 1}
    <p class="discret aide">★ Base de travail. Les tirages utilisent toutes les bases ouvertes.</p>
  {/if}
  <div class="boutons">
    <button onclick={onOuvrir}>Ouvrir…</button>
    <button onclick={onNouvelle}>Nouvelle…</button>
  </div>
</section>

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
    border: none;
    background: none;
    padding: 2px 8px;
    color: var(--discret);
    font-size: 16px;
  }
  .fermer:hover {
    color: var(--danger, #b42318);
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
  }
</style>
