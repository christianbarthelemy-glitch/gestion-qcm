<script lang="ts">
  // Résultats des séries passées sur ce poste.
  import { onMount } from "svelte";
  import { candidat, type LigneHistorique } from "./api";

  let lignes = $state<LigneHistorique[] | null>(null);
  onMount(async () => (lignes = await candidat.historique()));
</script>

<section class="carte">
  <h2>Mes résultats</h2>
  {#if lignes === null}
    <p class="discret">…</p>
  {:else if lignes.length === 0}
    <p class="discret">Aucune série terminée pour l'instant.</p>
  {:else}
    <table>
      <thead><tr><th>Date</th><th>Domaine</th><th>Niveaux</th><th>Score</th></tr></thead>
      <tbody>
        {#each lignes as l, i (i)}
          <tr>
            <td>{l.date}</td>
            <td>{l.domaine}</td>
            <td>{l.niveaux}</td>
            <td>
              {#if l.justes === null}
                <span class="discret">Examen : copie remise ({l.total} questions)</span>
              {:else}
                <strong>{l.justes} / {l.total}</strong>
                <span class="discret">({l.total ? Math.round((100 * l.justes) / l.total) : 0} %)</span>
              {/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  {/if}
</section>

<style>
  section {
    padding: 20px 24px;
    max-width: 820px;
    overflow-y: auto;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    margin-top: 10px;
  }
  th,
  td {
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--bordure);
  }
  @media (max-width: 640px) {
    section {
      padding: 14px 10px;
    }
    th,
    td {
      padding: 6px 4px;
      font-size: 14px;
    }
  }
</style>
