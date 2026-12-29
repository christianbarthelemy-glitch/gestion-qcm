<script lang="ts">
  // Mode « Tester comme un candidat » : réglages, série, puis résultat.
  import { onDestroy } from "svelte";
  import Confirmation from "@qcm/commun/Confirmation.svelte";
  import { surRetour } from "../appareil.svelte";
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

  let confirmer = $state(false);
  surRetour(() => serie !== null && bilan === null, () => {
    // Une confirmation de la série est déjà affichée : « Retour » la ferme.
    if (document.querySelector("[aria-modal=true]")) window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    else confirmer = true;
  });
  surRetour(() => serie !== null && bilan !== null, recommencer);

  // Quitter l'onglet abandonne la série en cours.
  onDestroy(() => {
    if (serie && !bilan) passation.abandonner();
  });
</script>

{#if serie && bilan}
  <Resultat {serie} {bilan} onRecommencer={recommencer} />
{:else if serie}
  <SerieEnCours {serie} onTerminee={(b) => (bilan = b)} onAbandon={abandonner} />
  {#if confirmer}
    <Confirmation
      titre="Abandonner la série ?"
      message="Vos réponses ne seront pas enregistrées."
      libelle="Abandonner"
      onConfirmer={() => { confirmer = false; abandonner(); }}
      onAnnuler={() => (confirmer = false)}
    />
  {/if}
{:else}
  <Preparation {domaines} onDemarrer={(s) => (serie = s)} />
{/if}
