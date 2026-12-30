<script lang="ts">
  // Liste des questions avec filtres, activation, suppression et modification groupée.
  import { onMount, untrack } from "svelte";
  import { appareil, surRetour } from "./appareil.svelte";
  import { api, enErreur, type Domaine, type InfoBase, type Resume } from "./api";
  import { creerRecherche, derniere, effacerFiltres, filtres, selection } from "./filtres.svelte";
  import FiltresQuestions from "./FiltresQuestions.svelte";
  import TableQuestions from "./TableQuestions.svelte";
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
  let liste = $state<HTMLElement>();

  // Au retour d'une question, la liste se replace sur elle.
  onMount(() => {
    if (derniere.id !== null) liste?.querySelector(`[data-id="${derniere.id}"]`)?.scrollIntoView({ block: "center" });
    derniere.id = null;
  });
  let erreur = $state("");

  const nomDomaine = $derived(new Map(domaines.map((d) => [d.id, d.nom])));

  const recherche = creerRecherche(filtres, () => ({ resumes, bases, domaine: domaineChoisi }));
  const visibles = $derived(recherche.visibles);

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

  function toutAfficher() {
    effacerFiltres(filtres);
    onDomaine(null);
  }
</script>

<section class="carte liste-questions" bind:this={liste}>
  <header>
    <div>
      <h2>{titre}</h2>
      <p class="discret">{visibles.length} question{visibles.length > 1 ? "s" : ""} affichée{visibles.length > 1 ? "s" : ""}{#if recherche.filtree}{" "}sur {resumes.length}
        <button class="lien" onclick={toutAfficher}>Effacer les filtres</button>{/if}</p>
    </div>
    <button class="principal" onclick={onNouvelle} disabled={domaines.length === 0}
      title={domaines.length === 0 ? "Créez d'abord un domaine" : ""}>+ Nouvelle question</button>
  </header>

  <FiltresQuestions {recherche} {domaines} {bases} {onDomaine} />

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
    <TableQuestions
      {visibles}
      {domaines}
      montrerDomaine={domaineChoisi === null}
      plusieursBases={bases.length > 1}
      estCochee={(id) => selection.has(id)}
      onCocher={cocher}
      onToutCocher={toutCocher}
      onEnonce={onModifier}
      titreEnonce="Modifier la question"
    >
      {#snippet actions(r)}
        <button class="modifier" onclick={() => onModifier(r.id)}>Modifier</button>
        <button onclick={() => basculer(r)}>{r.active ? "Désactiver" : "Activer"}</button>
        <button class="danger" onclick={() => (aSupprimer = r)}>Supprimer</button>
      {/snippet}
    </TableQuestions>
  {/if}
</section>

{#if aSupprimer}
  <Confirmation
    titre={`Supprimer la question n° ${aSupprimer.numero} ?`}
    message="La question, ses propositions, ses images, ses sons et ses vidéos seront supprimés définitivement, et les questions suivantes de la base seront renumérotées. Pour la retirer des tirages sans la perdre, utilisez plutôt « Désactiver »."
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
  .vide {
    color: var(--discret);
    padding: 24px 0;
    text-align: center;
  }
  .erreur {
    margin: 0;
  }
</style>
