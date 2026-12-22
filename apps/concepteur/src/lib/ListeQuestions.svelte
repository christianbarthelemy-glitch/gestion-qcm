<script lang="ts">
  // Liste des questions avec filtres, activation et suppression.
  import { api, enErreur, type Domaine, type Resume } from "./api";
  import Confirmation from "@qcm/commun/Confirmation.svelte";

  let {
    resumes,
    domaines,
    domaineChoisi,
    onNouvelle,
    onModifier,
    onModifie,
    plusieursBases = false,
  }: {
    resumes: Resume[];
    /** Plusieurs bases ouvertes : une colonne indique la base de chaque question. */
    plusieursBases?: boolean;
    domaines: Domaine[];
    domaineChoisi: number | null;
    onNouvelle: () => void;
    onModifier: (id: number) => void;
    onModifie: () => void;
  } = $props();

  let recherche = $state("");
  let niveauMin = $state<number | null>(null);
  let niveauMax = $state<number | null>(null);
  let inactives = $state(true);
  let aSupprimer = $state<Resume | null>(null);
  let erreur = $state("");

  const nomDomaine = $derived(new Map(domaines.map((d) => [d.id, d.nom])));

  const visibles = $derived.by(() => {
    const texte = recherche.trim().toLocaleLowerCase("fr");
    return resumes.filter(
      (r) =>
        (domaineChoisi === null || r.domaine_id === domaineChoisi) &&
        (niveauMin === null || r.niveau >= niveauMin) &&
        (niveauMax === null || r.niveau <= niveauMax) &&
        (inactives || r.active) &&
        (!texte || r.enonce.toLocaleLowerCase("fr").includes(texte)),
    );
  });

  const titre = $derived(
    domaineChoisi === null ? "Toutes les questions" : (nomDomaine.get(domaineChoisi) ?? ""),
  );

  async function basculer(r: Resume) {
    erreur = "";
    try {
      await api.definirActive(r.id, !r.active);
      onModifie();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function supprimer() {
    const r = aSupprimer!;
    aSupprimer = null;
    try {
      await api.supprimerQuestion(r.id);
      onModifie();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  const niveau = (v: string) => (v === "" ? null : Math.max(1, Number(v)));
</script>

<section class="carte">
  <header>
    <div>
      <h2>{titre}</h2>
      <p class="discret">{visibles.length} question{visibles.length > 1 ? "s" : ""} affichée{visibles.length > 1 ? "s" : ""}</p>
    </div>
    <button class="principal" onclick={onNouvelle} disabled={domaines.length === 0}
      title={domaines.length === 0 ? "Créez d'abord un domaine" : ""}>+ Nouvelle question</button>
  </header>

  <div class="filtres">
    <input type="search" placeholder="Rechercher dans les énoncés" bind:value={recherche} aria-label="Rechercher" />
    <label>Niveau de
      <input type="number" min="1" class="niveau" value={niveauMin ?? ""}
        oninput={(e) => (niveauMin = niveau(e.currentTarget.value))} />
    </label>
    <label>à
      <input type="number" min="1" class="niveau" value={niveauMax ?? ""}
        oninput={(e) => (niveauMax = niveau(e.currentTarget.value))} />
    </label>
    <label class="case"><input type="checkbox" bind:checked={inactives} /> Afficher les questions désactivées</label>
  </div>

  {#if erreur}<p class="erreur">{erreur}</p>{/if}

  {#if domaines.length === 0}
    <p class="vide">Commencez par créer un domaine dans la colonne de gauche, par exemple « Réseaux ».</p>
  {:else if visibles.length === 0}
    <p class="vide">Aucune question ne correspond. Utilisez « Nouvelle question » pour en créer une.</p>
  {:else}
    <div class="defilement">
      <table>
        <thead>
          <tr>
            <th>Énoncé</th>
            {#if domaineChoisi === null}<th class="l-domaine">Domaine</th>{/if}
            <th class="l-niveau">Niveau</th>
            <th class="l-type">Type</th>
            <th class="l-props">Propositions</th>
            <th class="l-actions"></th>
          </tr>
        </thead>
        <tbody>
          {#each visibles as r (r.id)}
            <tr class={{ desactivee: !r.active }}>
              <td class="enonce">
                <button class="lien" onclick={() => onModifier(r.id)} title="Modifier la question">
                  {r.enonce || "(énoncé en image)"}
                </button>
                {#if !r.active}<span class="badge inactive">désactivée</span>{/if}
                {#if plusieursBases}<span class="badge base" title={`Base : ${r.base}`}>{r.base.replace(/\.db$/i, "")}</span>{/if}
                {#if r.nb_images > 0}<span class="badge">{r.nb_images} image{r.nb_images > 1 ? "s" : ""}</span>{/if}
              </td>
              {#if domaineChoisi === null}<td>{nomDomaine.get(r.domaine_id)}</td>{/if}
              <td>{r.niveau}</td>
              <td>{r.type_question === "unique" ? "Réponse unique" : "Réponses multiples"}</td>
              <td>{r.nb_reponses}</td>
              <td class="actions">
                <button onclick={() => onModifier(r.id)}>Modifier</button>
                <button onclick={() => basculer(r)}>{r.active ? "Désactiver" : "Activer"}</button>
                <button class="danger" onclick={() => (aSupprimer = r)}>Supprimer</button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

{#if aSupprimer}
  <Confirmation
    titre="Supprimer la question ?"
    message="La question, ses propositions et ses images seront supprimées définitivement. Pour la retirer des tirages sans la perdre, utilisez plutôt « Désactiver »."
    onConfirmer={supprimer}
    onAnnuler={() => (aSupprimer = null)}
  />
{/if}

<style>
  section {
    padding: 16px 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
    min-height: 0;
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
  }
  header p {
    margin: 2px 0 0;
  }
  .filtres {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
    align-items: center;
  }
  .filtres input[type="search"] {
    flex: 1;
    min-width: 220px;
  }
  .niveau {
    width: 64px;
    margin-left: 4px;
  }
  .case {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .defilement {
    overflow: auto;
    flex: 1;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    /* Colonnes de largeur fixe : l'énoncé prend la place qui reste, sans déborder. */
    table-layout: fixed;
  }
  .l-domaine {
    width: 130px;
  }
  .l-niveau {
    width: 64px;
  }
  .l-type {
    width: 100px;
  }
  .l-props {
    width: 100px;
  }
  .l-actions {
    width: 270px;
  }
  td {
    overflow-wrap: anywhere;
  }
  th {
    position: sticky;
    top: 0;
    background: var(--surface);
    text-align: left;
    font-weight: 600;
    color: var(--discret);
    border-bottom: 1px solid var(--bordure);
    padding: 8px;
  }
  td {
    border-bottom: 1px solid var(--bordure);
    padding: 8px;
    vertical-align: top;
  }
  .enonce .lien {
    text-align: left;
    color: var(--texte);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    padding: 0;
  }
  .enonce .lien:hover {
    color: var(--accent);
    text-decoration: underline;
  }
  .enonce .badge {
    margin-top: 4px;
    margin-right: 4px;
  }
  .desactivee td {
    color: var(--discret);
  }
  .actions {
    white-space: nowrap;
    text-align: right;
  }
  .actions button {
    padding: 3px 8px;
    font-size: 13px;
  }
  .vide {
    color: var(--discret);
    padding: 24px 0;
    text-align: center;
  }
  .erreur {
    margin: 0;
  }
  .badge.base {
    background: var(--accent-clair);
    color: var(--accent);
  }
</style>
