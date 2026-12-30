<script lang="ts">
  // Liste des questions avec filtres, activation, suppression et modification groupée.
  import { onMount, untrack } from "svelte";
  import { appareil, surRetour } from "./appareil.svelte";
  import { api, enErreur, type Domaine, type InfoBase, type Resume } from "./api";
  import { dossiers } from "./dossiers.svelte";
  import { derniere, effacerFiltres, filtres, selection } from "./filtres.svelte";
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
  surRetour(() => aSupprimer !== null, () => (aSupprimer = null));
  /** Petit écran : seul « Contient » reste affiché quand les autres filtres sont repliés. */
  let deplies = $state(false);
  let liste = $state<HTMLElement>();

  // Au retour d'une question, la liste se replace sur elle.
  onMount(() => {
    if (derniere.id !== null) liste?.querySelector(`[data-id="${derniere.id}"]`)?.scrollIntoView({ block: "center" });
    derniere.id = null;
  });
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

  /** Filtres actifs parmi ceux que le petit écran replie. */
  const replies = $derived(
    [domaineChoisi !== null, baseChoisie !== null, niveauxChoisis.length > 0, !filtres.inactives, sans.length > 0]
      .filter(Boolean).length,
  );

  const titre = $derived(
    domaineChoisi === null ? "Toutes les questions" : (nomDomaine.get(domaineChoisi) ?? ""),
  );

  // --------------------------------------------------------- modification groupée

  const choisies = $derived(visibles.filter((r) => selection.has(r.id)));
  const toutes = $derived(visibles.length > 0 && choisies.length === visibles.length);
  // On ne modifie que ce qu'on voit : une question masquée par un filtre est décochée.
  $effect(() => {
    const affichees = new Set(visibles.map((r) => r.id));
    untrack(() => {
      for (const id of [...selection]) if (!affichees.has(id)) selection.delete(id);
    });
  });

  let nouveauDomaine = $state<number | null>(null);
  let nouveauNiveau = $state<number | null>(null);
  let enCours = $state(false);
  /** Dernière modification groupée, avec le classement d'avant pour pouvoir l'annuler. */
  let faite = $state.raw<{ texte: string; avant: Resume[] } | null>(null);

  const niveauValide = $derived(
    nouveauNiveau == null || (Number.isInteger(nouveauNiveau) && nouveauNiveau >= 1 && nouveauNiveau <= 99),
  );
  const applicable = $derived(
    choisies.length > 0 && !enCours && niveauValide && (nouveauDomaine !== null || nouveauNiveau != null),
  );
  const compte = (n: number) => `${n} question${n > 1 ? "s" : ""}`;

  function cocher(id: number, oui: boolean) {
    if (oui) selection.add(id);
    else selection.delete(id);
  }

  function toutCocher(oui: boolean) {
    if (oui) for (const r of visibles) selection.add(r.id);
    else selection.clear();
  }

  async function classer() {
    erreur = "";
    enCours = true;
    const avant = choisies;
    const domaine = nouveauDomaine;
    const niveau = nouveauNiveau ?? null;
    try {
      await api.classerQuestions(avant.map((r) => r.id), domaine, niveau);
      const valeurs = [
        domaine !== null ? `domaine « ${nomDomaine.get(domaine)} »` : "",
        niveau !== null ? `niveau ${niveau}` : "",
      ].filter(Boolean);
      faite = { texte: `${compte(avant.length)} : ${valeurs.join(", ")}.`, avant };
      selection.clear();
      nouveauDomaine = null;
      nouveauNiveau = null;
    } catch (e) {
      erreur = enErreur(e).message;
    }
    enCours = false;
    onModifie();
  }

  /** Rend à chaque question le domaine et le niveau qu'elle avait. */
  async function annulerClassement() {
    erreur = "";
    enCours = true;
    const presentes = new Set(resumes.map((r) => r.id));
    const groupes = new Map<string, Resume[]>();
    for (const r of faite!.avant) {
      if (!presentes.has(r.id)) continue;
      const cle = `${r.domaine_id}/${r.niveau}`;
      groupes.set(cle, [...(groupes.get(cle) ?? []), r]);
    }
    try {
      for (const g of groupes.values()) {
        await api.classerQuestions(g.map((r) => r.id), g[0].domaine_id, g[0].niveau);
      }
      faite = null;
    } catch (e) {
      erreur = enErreur(e).message;
    }
    enCours = false;
    onModifie();
  }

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

<section class="carte liste-questions" bind:this={liste}>
  <header>
    <div>
      <h2>{titre}</h2>
      <p class="discret">{visibles.length} question{visibles.length > 1 ? "s" : ""} affichée{visibles.length > 1 ? "s" : ""}{#if filtree}{" "}sur {resumes.length}
        <button class="lien" onclick={toutAfficher}>Effacer les filtres</button>{/if}</p>
    </div>
    <button class="principal" onclick={onNouvelle} disabled={domaines.length === 0}
      title={domaines.length === 0 ? "Créez d'abord un domaine" : ""}>+ Nouvelle question</button>
  </header>

  <div class={["filtres", { repli: !deplies }]}>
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

  <div class="filtres mots-cles">
    <label class="mots">Contient
      <input type="search" bind:value={filtres.avec} placeholder={`boucle while ${separateur} "pour chaque"`} />
    </label>
    {#if appareil.petit}
      <button aria-expanded={deplies} onclick={() => (deplies = !deplies)}>Filtres{replies ? ` (${replies})` : ""}</button>
    {/if}
    <label class={["mots", { repli: !deplies }]}>Ne contient pas
      <input type="search" bind:value={filtres.sans} placeholder={`mots interdits, séparés par ${separateur}`} />
    </label>
  </div>
  <div class={["filtres", { repli: !deplies }]}>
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

  {#if faite}
    <p class="faite" role="status">
      <span>Modification faite. {faite.texte}</span>
      <button onclick={annulerClassement} disabled={enCours}>Annuler la modification</button>
      <button class="lien" onclick={() => (faite = null)}>Fermer</button>
    </p>
  {/if}

  {#if domaines.length === 0}
    <p class="vide">Commencez par créer un domaine dans {appareil.petit ? "« Bases et domaines »" : "la colonne de gauche"}, par exemple « Réseaux ».</p>
  {:else if visibles.length === 0 && resumes.length > 0}
    <p class="vide">Aucune question ne correspond aux filtres.</p>
  {:else if visibles.length === 0}
    <p class="vide">Aucune question pour le moment. Utilisez « Nouvelle question » pour en créer une.</p>
  {:else}
    <div class={["groupe", { "sans-choix": choisies.length === 0 }]} role="group" aria-label="Modifier plusieurs questions">
      <button onclick={() => toutCocher(true)} disabled={toutes}>Tout sélectionner</button>
      <button onclick={() => toutCocher(false)} disabled={choisies.length === 0}>Tout désélectionner</button>
      <span class={["nombre", { discret: choisies.length === 0 }]} aria-live="polite">
        {choisies.length === 0 ? "Aucune cochée" : `${choisies.length} sélectionnée${choisies.length > 1 ? "s" : ""}`}
      </span>
      <!-- Toujours présents : la liste ne doit pas bouger sous la souris quand on coche. -->
      <label>Domaine
        <select bind:value={nouveauDomaine} disabled={choisies.length === 0}>
          <option value={null}>Inchangé</option>
          {#each domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
        </select>
      </label>
      <label>Niveau
        <input type="number" min="1" max="99" placeholder="Inchangé" title="De 1 à 99" class={{ invalide: !niveauValide }}
          disabled={choisies.length === 0} bind:value={nouveauNiveau} />
      </label>
      <button class="principal" disabled={!applicable} onclick={classer}>Appliquer</button>
    </div>
    <div class="defilement">
      <table>
        <thead>
          <tr>
            <th class="l-case">
              <input type="checkbox" checked={toutes} indeterminate={choisies.length > 0 && !toutes}
                aria-label="Sélectionner toutes les questions affichées"
                onchange={(e) => toutCocher(e.currentTarget.checked)} />
            </th>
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
            <tr data-id={r.id} class={{ desactivee: !r.active, choisie: selection.has(r.id) }}>
              <td class="cocher">
                <label>
                  <input type="checkbox" checked={selection.has(r.id)} aria-label={`Sélectionner la question n° ${r.numero}`}
                    onchange={(e) => cocher(r.id, e.currentTarget.checked)} />
                </label>
              </td>
              <td class="numero">{r.numero}</td>
              <td class="enonce">
                <button class="lien" onclick={() => onModifier(r.id)} title="Modifier la question">
                  {r.enonce || "(énoncé en image)"}
                </button>
                {#if !r.active}<span class="badge inactive">désactivée</span>{/if}
                {#if plusieursBases}<span class="badge base" title={`Base : ${r.base}`}>{r.base.replace(/\.db$/i, "")}</span>{/if}
                {#if r.nb_images > 0}<span class="badge">{r.nb_images} image{r.nb_images > 1 ? "s" : ""}</span>{/if}
              </td>
              {#if domaineChoisi === null}<td class="c-domaine">{nomDomaine.get(r.domaine_id)}</td>{/if}
              <td class="c-niveau">{r.niveau}</td>
              <td class="c-type">{r.type_question === "unique" ? "Réponse unique" : "Réponses multiples"}</td>
              <td class="c-props">{r.nb_reponses}</td>
              <td class="actions">
                <button class="modifier" onclick={() => onModifier(r.id)}>Modifier</button>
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
  .groupe {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    padding: 8px 10px;
    background: var(--fond);
    border-radius: 6px;
  }
  .nombre {
    min-width: 130px;
    font-weight: 600;
  }
  .groupe select {
    width: 150px;
    margin-left: 4px;
  }
  .groupe input {
    width: 96px;
    margin-left: 4px;
  }
  .groupe .invalide {
    border-color: var(--danger);
  }
  .faite {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 12px;
    margin: 0;
    padding: 8px 12px;
    border-radius: 6px;
    background: var(--succes-clair);
    color: var(--succes);
  }
  .l-case {
    width: 40px;
  }
  /* Toute la cellule se clique, pas seulement la petite case. */
  .cocher {
    padding: 0;
  }
  .cocher label {
    display: block;
    padding: 8px;
    cursor: pointer;
  }
  .l-case input,
  .cocher input {
    width: 16px;
    height: 16px;
    margin: 0;
    vertical-align: middle;
  }
  .choisie td {
    background: var(--accent-clair);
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
