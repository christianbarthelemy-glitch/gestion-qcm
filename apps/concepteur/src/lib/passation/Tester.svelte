<script lang="ts">
  // Mode « Tester comme un candidat » : réglages, série, puis résultat.
  import { onDestroy } from "svelte";
  import { passation, type BilanSerie, type Domaine, type Serie } from "../api";
  import Preparation from "./Preparation.svelte";
  import Resultat from "@qcm/commun/Resultat.svelte";
  import SerieEnCours from "@qcm/commun/Serie.svelte";

  let { domaines }: { domaines: Domaine[] } = $props();

  let serie = $state<Serie | null>(null);
  let bilan = $state<BilanSerie | null>(null);

  function recommencer() {
    serie = null;
    bilan = null;
  }

  function abandonner() {
    passation.abandonner();
    recommencer();
  }

  // Quitter l'onglet abandonne la série en cours.
  onDestroy(() => {
    if (serie && !bilan) passation.abandonner();
  });
</script>

{#if serie && bilan}
  <Resultat {serie} {bilan} onRecommencer={recommencer} />
{:else if serie}
  <SerieEnCours {serie} onTerminee={(b) => (bilan = b)} onAbandon={abandonner} />
{:else}
  <Preparation {domaines} onDemarrer={(s) => (serie = s)} />
{/if}
