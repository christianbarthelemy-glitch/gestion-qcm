<script lang="ts">
  // Ajout, écoute et retrait de sons et de vidéos (question ou proposition de réponse).
  import Lecteur from "@qcm/commun/Lecteur.svelte";
  import { enErreur, medias as commandes, type MediaQcm } from "./api";
  import { choisirFichiers } from "./fichiers.svelte";

  let { medias = $bindable(), libelle = "Son ou vidéo" }: { medias: MediaQcm[]; libelle?: string } = $props();

  let erreurs = $state<string[]>([]);
  let enCours = $state(false);

  async function ajouter() {
    erreurs = [];
    try {
      const chemins = await choisirFichiers("media", "Choisir un son ou une vidéo");
      if (!chemins.length) return;
      enCours = true;
      const r = await commandes.importer(chemins);
      medias = [...medias, ...r.medias];
      erreurs = r.erreurs;
    } catch (e) {
      erreurs = [enErreur(e).message];
    } finally {
      enCours = false;
    }
  }

  const taille = (octets: number) =>
    octets < 1024 * 1024 ? `${Math.ceil(octets / 1024)} Ko` : `${(octets / 1024 / 1024).toFixed(1).replace(".", ",")} Mo`;
</script>

{#each medias as m (m.id)}
  <div class="media">
    <div class="titre">
      <span class="nom" title={m.nom}>{m.nom}</span>
      <span class="discret">{taille(m.taille)}</span>
      <button type="button" aria-label="Retirer {m.nom}" onclick={() => (medias = medias.filter((x) => x.id !== m.id))}>Retirer</button>
    </div>
    <Lecteur media={m} />
    {#if m.avertissement}<p class="avis">Attention : {m.avertissement}.</p>{/if}
  </div>
{/each}
<div>
  <button type="button" class="ajout" onclick={ajouter} disabled={enCours}>{enCours ? "Lecture du fichier…" : `+ ${libelle}`}</button>
</div>
{#each erreurs as e}<p class="erreur">{e}</p>{/each}

<style>
  .media {
    max-width: 560px;
  }
  .titre {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }
  .nom {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .titre button {
    margin-left: auto;
    padding: 2px 8px;
    font-size: 13px;
  }
  .ajout {
    border-style: dashed;
    color: var(--discret);
  }
  .avis {
    margin: 4px 0 0;
    padding: 6px 10px;
    border-radius: 6px;
    background: #fdf3dc;
    color: #7a4b00;
    font-size: 13px;
  }
  .erreur {
    margin: 0;
  }
</style>
