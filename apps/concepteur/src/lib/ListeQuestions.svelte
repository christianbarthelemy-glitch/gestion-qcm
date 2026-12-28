<script lang="ts">
  // Liste des questions avec filtres, activation et suppression.
  import { api, enErreur, type Domaine, type InfoBase, type Resume } from "./api";
  import { dossiers } from "./dossiers.svelte";
  import { effacerFiltres, filtres } from "./filtres.svelte";
  import { analyser, correspond, decrire, SEPARATEUR_DEFAUT, texteCherchable } from "./recherche";
  import Confirmation from "@qcm/commun/Confirmation.svelte";

  let {
    resumes,
    domaines,
    domaineChoisi,
    onNouvelle,
    onModifier,
    onModifie,
    onDomaine,
    bases,
  }: {
    resumes: Resume[];
    /** Bases ouvertes ; s'il y en a plusieurs, une étiquette indique celle de chaque question. */
    bases: InfoBase[];
    domaines: Domaine[];
    domaineChoisi: number | null;
    onNouvelle: () => void;
    onModifier: (id: number) => void;
    onModifie: () => void;
    onDomaine: (id: number | null) => void;
  } = $props();

  let aSupprimer = $state<Resume | null>(null);
  let erreur = $state("");

  const nomDomaine = $derived(new Map(domaines.map((d) => [d.id, d.nom])));

  const plusieursBases = $derived(bases.length > 1);
  // Une base fermée ou un niveau disparu ne doit pas laisser un filtre invisible.
  const baseChoisie = $derived(bases.some((b) => b.uid === filtres.base) ? filtres.base : null);
  const niveaux = $derived([...new Set(resumes.map((r) => r.niveau))].sort((a, b) => a - b));
  const niveauxChoisis = $derived(filtres.niveaux.filter((n) => niveaux.includes(n)));

  const separateur = $derived(dossiers.separateur_recherche ?? SEPARATEUR_DEFAUT);
  const avec = $derived(analyser(filtres.avec, separateur));
  const sans = $derived(analyser(filtres.sans, separateur));
  const textes = $derived(new Map(resumes.map((r) => [r.id, texteCherchable(r, filtres.portee)])));

  const visibles = $derived(
    resumes.filter((r) => {
      const texte = textes.get(r.id) ?? "";
      return (
        (domaineChoisi === null || r.domaine_id === domaineChoisi) &&
        (baseChoisie === null || r.base_uid === baseChoisie) &&
        (niveauxChoisis.length === 0 || niveauxChoisis.includes(r.niveau)) &&
        (filtres.inactives || r.active) &&
        (avec.length === 0 || correspond(texte, avec)) &&
        !correspond(texte, sans)
      );
    }),
  );

  const filtree = $derived(
    domaineChoisi !== null || baseChoisie !== null || niveauxChoisis.length > 0 || !filtres.inactives ||
      avec.length > 0 || sans.length > 0,
  );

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

  function basculerNiveau(n: number) {
    filtres.niveaux = filtres.niveaux.includes(n) ? filtres.niveaux.filter((x) => x !== n) : [...filtres.niveaux, n];
  }

  function toutAfficher() {
    effacerFiltres();
    onDomaine(null);
  }
</script>

<section class="carte">
  <header>
    <div>
      <h2>{titre}</h2>
      <p class="discret">{visibles.length} question{visibles.length > 1 ? "s" : ""} affichée{visibles.length > 1 ? "s" : ""}{#if filtree}{" "}sur {resumes.length}
        <button class="lien" onclick={toutAfficher}>Effacer les filtres</button>{/if}</p>
    </div>
    <button class="principal" onclick={onNouvelle} disabled={domaines.length === 0}
      title={domaines.length === 0 ? "Créez d'abord un domaine" : ""}>+ Nouvelle question</button>
  </header>

  <div class="filtres">
    <label>Domaine
      <select value={domaineChoisi ?? ""} onchange={(e) => onDomaine(e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}>
        <option value="">Tous</option>
        {#each domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
      </select>
    </label>
    {#if plusieursBases}
      <label>Base
        <select value={baseChoisie ?? ""} onchange={(e) => (filtres.base = e.currentTarget.value === "" ? null : Number(e.currentTarget.value))}>
          <option value="">Toutes</option>
          {#each bases as b (b.uid)}<option value={b.uid}>{b.nom.replace(/\.db$/i, "")}</option>{/each}
        </select>
      </label>
    {/if}
    {#if niveaux.length > 1}
      <div class="niveaux" role="group" aria-label="Niveaux">
        <span class="discret">Niveau</span>
        <button class={{ actif: niveauxChoisis.length === 0 }} aria-pressed={niveauxChoisis.length === 0}
          onclick={() => (filtres.niveaux = [])}>Tous</button>
        {#each niveaux as n (n)}
          <button class={{ actif: niveauxChoisis.includes(n) }} aria-pressed={niveauxChoisis.includes(n)}
            title="Vous pouvez choisir plusieurs niveaux" onclick={() => basculerNiveau(n)}>{n}</button>
        {/each}
      </div>
    {/if}
    <label class="case"><input type="checkbox" bind:checked={filtres.inactives} /> Afficher les questions désactivées</label>
  </div>

  <div class="filtres">
    <label class="mots">Contient
      <input type="search" bind:value={filtres.avec} placeholder={`boucle while ${separateur} "pour chaque"`} />
    </label>
    <label class="mots">Ne contient pas
      <input type="search" bind:value={filtres.sans} placeholder={`mots interdits, séparés par ${separateur}`} />
    </label>
  </div>
  <div class="filtres">
    <p class="discret comprise" aria-live="polite">
      {#if avec.length || sans.length}
        {#if avec.length}Contient : <strong>{decrire(avec)}</strong>.{/if}
        {#if sans.length}Ne contient pas : <strong>{decrire(sans)}</strong>.{/if}
      {:else}
        Un espace veut dire ET, {separateur} veut dire OU, les guillemets cherchent une expression exacte.
      {/if}
    </p>
    <label>Chercher dans
      <select bind:value={filtres.portee}>
        <option value="tout">Énoncé et propositions</option>
        <option value="enonce">Énoncé seulement</option>
        <option value="propositions">Propositions seulement</option>
      </select>
    </label>
  </div>

  {#if erreur}<p class="erreur">{erreur}</p>{/if}

  {#if domaines.length === 0}
    <p class="vide">Commencez par créer un domaine dans la colonne de gauche, par exemple « Réseaux ».</p>
  {:else if visibles.length === 0 && resumes.length > 0}
    <p class="vide">Aucune question ne correspond aux filtres.</p>
  {:else if visibles.length === 0}
    <p class="vide">Aucune question pour le moment. Utilisez « Nouvelle question » pour en créer une.</p>
  {:else}
    <div class="defilement">
      <table>
        <thead>
          <tr>
            <th class="l-numero" title="Numéro d'ordre de la question dans sa base">N°</th>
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
              <td class="numero">{r.numero}</td>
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
    titre={`Supprimer la question n° ${aSupprimer.numero} ?`}
    message="La question, ses propositions et ses images seront supprimées définitivement, et les questions suivantes de la base seront renumérotées. Pour la retirer des tirages sans la perdre, utilisez plutôt « Désactiver »."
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
  .filtres select {
    max-width: 220px;
    margin-left: 4px;
  }
  .mots {
    flex: 1;
    display: flex;
    align-items: center;
    gap: 6px;
    white-space: nowrap;
  }
  .mots input {
    flex: 1;
    min-width: 160px;
  }
  .niveaux {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .niveaux button {
    padding: 4px 10px;
  }
  .niveaux button.actif {
    background: var(--accent-clair);
    border-color: var(--accent);
    color: var(--accent);
    font-weight: 600;
  }
  .comprise {
    flex: 1;
    margin: 0;
    font-size: 13px;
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
  .l-numero {
    width: 52px;
  }
  .numero {
    color: var(--discret);
    font-variant-numeric: tabular-nums;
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
