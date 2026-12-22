<script lang="ts">
  // Nombre de questions actives par domaine et par niveau.
  import { onMount } from "svelte";
  import { api, enErreur, type LigneBilan } from "./api";

  let lignes = $state<LigneBilan[]>([]);
  let erreur = $state("");

  onMount(async () => {
    try {
      lignes = await api.bilan();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  });

  const niveaux = $derived([...new Set(lignes.map((l) => l.niveau))].sort((a, b) => a - b));
  const domaines = $derived.by(() => {
    const parDomaine = new Map<number, { nom: string; parNiveau: Map<number, number> }>();
    for (const l of lignes) {
      const d = parDomaine.get(l.domaine_id) ?? { nom: l.domaine, parNiveau: new Map() };
      d.parNiveau.set(l.niveau, l.nombre);
      parDomaine.set(l.domaine_id, d);
    }
    return [...parDomaine.values()];
  });
  const somme = (m: Map<number, number>) => [...m.values()].reduce((a, b) => a + b, 0);
  const totalNiveau = (n: number) =>
    domaines.reduce((t, d) => t + (d.parNiveau.get(n) ?? 0), 0);
</script>

<section class="carte">
  <h2>Bilan des questions actives</h2>
  <p class="discret">
    Nombre de questions qu'un candidat peut obtenir, par domaine et par niveau. Les questions désactivées ne sont pas comptées.
  </p>
  {#if erreur}
    <p class="erreur">{erreur}</p>
  {:else if domaines.length === 0}
    <p class="discret">Aucune question active pour le moment.</p>
  {:else}
    <table>
      <thead>
        <tr>
          <th>Domaine</th>
          {#each niveaux as n}<th class="nombre">Niveau {n}</th>{/each}
          <th class="nombre">Total</th>
        </tr>
      </thead>
      <tbody>
        {#each domaines as d}
          <tr>
            <td>{d.nom}</td>
            {#each niveaux as n}<td class="nombre">{d.parNiveau.get(n) ?? "–"}</td>{/each}
            <td class="nombre total">{somme(d.parNiveau)}</td>
          </tr>
        {/each}
      </tbody>
      <tfoot>
        <tr>
          <td>Total</td>
          {#each niveaux as n}<td class="nombre">{totalNiveau(n)}</td>{/each}
          <td class="nombre total">{lignes.reduce((t, l) => t + l.nombre, 0)}</td>
        </tr>
      </tfoot>
    </table>
  {/if}
</section>

<style>
  section {
    padding: 16px 20px;
    overflow: auto;
  }
  p {
    margin: 4px 0 16px;
  }
  table {
    border-collapse: collapse;
    min-width: 480px;
  }
  th,
  td {
    padding: 8px 14px;
    border-bottom: 1px solid var(--bordure);
    text-align: left;
  }
  th {
    color: var(--discret);
    font-weight: 600;
  }
  .nombre {
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .total,
  tfoot td {
    font-weight: 600;
  }
</style>
