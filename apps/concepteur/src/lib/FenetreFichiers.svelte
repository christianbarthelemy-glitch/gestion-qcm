<script lang="ts">
  // Téléphone et tablette : liste des bases de l'appareil, et nom d'un fichier à créer.
  import { untrack } from "svelte";
  import Confirmation from "@qcm/commun/Confirmation.svelte";
  import { horsPage } from "@qcm/commun/horsPage";
  import { surRetour } from "./appareil.svelte";
  import { enErreur } from "./api";
  import { choisirFichiers, demande, mobile, sansExtension, type BaseAppareil } from "./fichiers.svelte";

  let liste = $state<BaseAppareil[] | null>(null);
  let choix = $state<string[]>([]);
  let nom = $state("");
  let erreur = $state("");
  let enCours = $state(false);
  let aEffacer = $state<BaseAppareil | null>(null);

  const d = $derived(demande.courante);
  const proposees = $derived(
    (liste ?? []).filter((b) => (d?.type === "bases" && d.ouvertesAussi) || !b.ouverte),
  );

  $effect(() => {
    if (!d) return;
    untrack(() => {
      erreur = "";
      enCours = false;
      choix = [];
      if (d.type === "nom") nom = d.nom;
      else {
        liste = null;
        action(async () => { liste = await mobile.bases(); });
      }
    });
  });

  async function action(f: () => Promise<void>) {
    erreur = "";
    enCours = true;
    try {
      await f();
    } catch (e) {
      erreur = enErreur(e).message;
    }
    enCours = false;
  }

  function annuler() {
    if (d?.type === "nom") d.repondre(false);
    else d?.repondre([]);
  }

  const importer = () => action(async () => {
    const adresses = await choisirFichiers("base", "Importer des bases");
    if (!adresses.length || d?.type !== "bases") return;
    const recues = await mobile.importer(adresses);
    choix = [...new Set([...choix, ...recues])];
    // Pour ouvrir, inutile de cocher ce qu'on vient de choisir.
    if (!d.ouvertesAussi) d.repondre($state.snapshot(choix));
    else liste = await mobile.bases();
  });

  const effacer = () => action(async () => {
    const chemin = aEffacer!.chemin;
    aEffacer = null;
    liste = await mobile.effacer(chemin);
    choix = choix.filter((c) => c !== chemin);
  });

  const valider = () => action(async () => {
    if (d?.type !== "nom") return;
    await d.valider(nom);
    d.repondre(true);
  });

  surRetour(() => d !== null, annuler);
  surRetour(() => aEffacer !== null, () => (aEffacer = null));
</script>

{#if d}
  <div class="voile" {@attach horsPage}>
    {#if d.type === "nom"}
      <div class="carte fenetre nom-fichier" role="dialog" aria-modal="true" aria-labelledby="fichiers-titre">
      <form onsubmit={(e) => { e.preventDefault(); valider(); }}>
        <h2 id="fichiers-titre">{d.titre}</h2>
        <!-- svelte-ignore a11y_autofocus -->
        <label>Nom <input bind:value={nom} autocomplete="off" autofocus /></label>
        {#if erreur}<p class="erreur">{erreur}</p>{/if}
        <div class="actions">
          <button type="button" onclick={annuler}>Annuler</button>
          <button type="submit" class="principal" disabled={!nom.trim() || enCours}>{d.libelle}</button>
        </div>
      </form>
      </div>
    {:else}
      <div class="carte fenetre" role="dialog" aria-modal="true" aria-labelledby="fichiers-titre" tabindex="-1">
        <h2 id="fichiers-titre">{d.titre}</h2>
        {#if liste && proposees.length}
          <ul>
            {#each proposees as b (b.chemin)}
              <li>
                <label><input type="checkbox" value={b.chemin} bind:group={choix} /> <span class="nom">{sansExtension(b.nom)}</span></label>
                {#if !b.ouverte}
                  <button class="lien danger" aria-label={`Effacer ${sansExtension(b.nom)}`} onclick={() => (aEffacer = b)}>Effacer</button>
                {/if}
              </li>
            {/each}
          </ul>
        {:else if liste}
          <p class="discret">Toutes les bases de cet appareil sont déjà ouvertes. Importez un fichier .db pour en ajouter une.</p>
        {/if}
        {#if erreur}<p class="erreur">{erreur}</p>{/if}
        <button onclick={importer} disabled={enCours}>Importer un fichier…</button>
        <div class="actions">
          <button onclick={annuler}>Annuler</button>
          <button class="principal" disabled={enCours || choix.length < d.minimum}
            onclick={() => d.type === "bases" && d.repondre($state.snapshot(choix))}>
            {d.libelle}{choix.length ? ` (${choix.length})` : ""}
          </button>
        </div>
      </div>
    {/if}
  </div>
{/if}

{#if aEffacer}
  <Confirmation
    titre={`Effacer « ${sansExtension(aEffacer.nom)} » ?`}
    message="La base et toutes ses questions seront effacées définitivement de cet appareil."
    libelle="Effacer"
    onConfirmer={effacer}
    onAnnuler={() => (aEffacer = null)}
  />
{/if}

<style>
  .voile {
    position: fixed;
    inset: 0;
    background: rgba(20, 24, 32, 0.35);
    display: grid;
    place-items: center;
    z-index: 9;
  }
  .fenetre {
    width: min(480px, calc(100vw - 24px));
    max-height: 85vh;
    outline: none;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  /* En haut, pour que le clavier ne couvre pas les boutons. */
  .nom-fichier {
    align-self: start;
    margin-top: 12vh;
  }
  h2 {
    font-size: 18px;
  }
  p {
    margin: 0;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  form label {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    border: 1px solid var(--bordure);
    border-radius: 6px;
  }
  li {
    display: flex;
    align-items: center;
    padding: 0 8px 0 12px;
  }
  li + li {
    border-top: 1px solid var(--bordure);
  }
  li label {
    flex: 1;
    min-width: 0;
    min-height: 48px;
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--texte);
  }
  .nom {
    overflow-wrap: anywhere;
    min-width: 0;
  }
  .danger {
    color: var(--danger);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
