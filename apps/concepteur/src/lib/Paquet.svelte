<script lang="ts">
  // Paquet pour le logiciel Candidat : export chiffré par mot de passe, vérification, copies.
  import { onMount, untrack } from "svelte";
  import { estMobile } from "./appareil.svelte";
  import { choisirFichiers, enregistrerSous, mobile, type Publication } from "./fichiers.svelte";
  import {
    api,
    enErreur,
    paquets,
    type ChoixType,
    type CopieCorrigee,
    type Domaine,
    type InfoExport,
    type LigneBilan,
    type LigneExport,
    type PaquetVerifie,
    type TypePaquet,
    type InfoBase,
  } from "./api";

  let { domaines, bases = [] }: { domaines: Domaine[]; bases?: InfoBase[] } = $props();
  const travail = $derived(bases.find((b) => b.travail));

  let info = $state<InfoExport | null>(null);
  let historique = $state<LigneExport[]>([]);
  let bilan = $state<LigneBilan[]>([]);
  let erreur = $state("");
  let message = $state("");
  /** Mobile : le paquet exporté, prêt à être envoyé. */
  let publie = $state<Publication | null>(null);
  let motDePasse = $state("");
  let confirmation = $state("");
  let voir = $state(false);
  let mdpVerif = $state("");

  let typePaquet = $state<TypePaquet>("entrainement");
  let titre = $state("");
  let tous = $state(true);
  let choisis = $state<number[]>(untrack(() => domaines.map((d) => d.id)));
  let mode = $state<"immediate" | "fin">("fin");
  let afficherCorrige = $state(true);
  let typeImpose = $state<ChoixType>(null);
  let chrono = $state(false);
  let minutes = $state(20);
  let verifie = $state<PaquetVerifie | null>(null);
  let page = $state<HTMLDivElement>();
  let carteVerifie = $state<HTMLElement>();

  $effect(() => {
    if (verifie) carteVerifie?.scrollIntoView({ behavior: "smooth", block: "nearest" });
  });

  // Un message apparaît en haut de la page : on y remonte pour qu'il soit vu.
  $effect(() => {
    if (message || erreur) page?.scrollTo({ top: 0, behavior: "smooth" });
  });

  const actives = (id: number) =>
    bilan.filter((l) => l.domaine_id === id).reduce((n, l) => n + l.nombre, 0);
  const nombre = $derived(
    domaines.filter((d) => tous || choisis.includes(d.id)).reduce((n, d) => n + actives(d.id), 0),
  );
  const examen = $derived(typePaquet === "examen");

  async function charger() {
    try {
      [info, historique, bilan] = await Promise.all([paquets.infoExport(), paquets.exports(), api.bilan()]);
      if (!titre) titre = info.titre;
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }
  onMount(charger);

  async function action(f: () => Promise<string | void>) {
    erreur = "";
    message = "";
    try {
      message = (await f()) ?? "";
      await charger();
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  const minimum = $derived(info?.mot_de_passe_min ?? 8);
  const problemeMdp = $derived(
    [...motDePasse].length < minimum
      ? `Au moins ${minimum} caractères.`
      : motDePasse !== confirmation
        ? "Les deux saisies sont différentes."
        : "",
  );

  const exporter = () => action(async () => {
    verifie = null;
    if (problemeMdp) throw new Error(problemeMdp);
    const version = info?.prochaine_version ?? 1;
    const chemin = await enregistrerSous("paquet", "Enregistrer le paquet", `qcm-${typePaquet}-v${version}.qcmp`);
    if (!chemin) return;
    publie = null;
    const ligne = await paquets.exporter({
      chemin,
      type_paquet: typePaquet,
      titre,
      domaines: tous ? [] : choisis,
      reglages: {
        mode: examen ? "fin" : mode,
        duree_minutes: chrono ? minutes : null,
        afficher_corrige: !examen && afficherCorrige,
      },
      type_questions: examen ? typeImpose : null,
      mot_de_passe: motDePasse,
    });
    motDePasse = confirmation = "";
    if (estMobile()) publie = await mobile.publier("paquet", [chemin]);
    return `Paquet n° ${ligne.version} enregistré${publie ? ` dans ${publie.emplacement}` : ""} : ${ligne.nb_questions} questions chiffrées. Notez bien son mot de passe : il sera demandé à l'installation sur chaque poste, et il ne peut pas être retrouvé.`;
  });

  async function envoyer() {
    try {
      await mobile.partager(publie!.adresses);
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  const verifier = () => action(async () => {
    verifie = null;
    const [chemin] = await choisirFichiers("paquet", "Vérifier un paquet", false);
    if (!chemin) return;
    verifie = await paquets.verifier(chemin, mdpVerif);
    mdpVerif = "";
  });

  let copies = $state<CopieCorrigee[]>([]);

  const corrigerCopies = () => action(async () => {
    const choix = await choisirFichiers("copie", "Copies d'examen à corriger");
    if (choix.length) copies = await paquets.corrigerCopies(choix);
  });

  const libelleType = (t: string) => (t === "examen" ? "Examen" : "Entraînement");
  const pluriel = (n: number, mot: string) => `${n} ${mot}${n > 1 ? "s" : ""}`;
</script>

<div class="page" bind:this={page}>
  {#if message}
    <div class="succes">
      {message}
      {#if publie}
        <div class="boutons"><button onclick={envoyer}>Envoyer le paquet…</button></div>
      {/if}
    </div>
  {/if}
  {#if erreur}<p class="erreur">{erreur}</p>{/if}

  {#if info}
    <section class="carte">
      <h2>Exporter un paquet</h2>
      {#if bases.length > 1}
        <p class="discret">
          Le paquet réunit les questions des {bases.length} bases ouvertes. Son numéro et son corrigé sont retenus dans la base de
          travail, {travail?.nom} : gardez-la pour corriger les copies.
        </p>
      {/if}
      <form onsubmit={(e) => { e.preventDefault(); exporter(); }}>
        <fieldset>
          <legend>Type</legend>
          <label class="choix"><input type="radio" bind:group={typePaquet} value="entrainement" /> Entraînement : le candidat peut voir s'il a juste</label>
          <label class="choix"><input type="radio" bind:group={typePaquet} value="examen" /> Examen : aucune bonne réponse dans le paquet, les copies sont chiffrées pour vous</label>
        </fieldset>

        <fieldset>
          <legend>Contenu</legend>
          <label>Titre affiché au candidat <input bind:value={titre} placeholder="Ex. : Centre de formation – session de janvier" class="large" /></label>
          <label class="choix"><input type="checkbox" bind:checked={tous} /> Tous les domaines</label>
          {#if !tous}
            <div class="domaines">
              {#each domaines as d (d.id)}
                <label class="choix"><input type="checkbox" bind:group={choisis} value={d.id} /> {d.nom} <span class="discret">({pluriel(actives(d.id), "question")})</span></label>
              {/each}
            </div>
          {/if}
          <p class="discret">{nombre > 1 ? `${nombre} questions actives seront exportées.` : `${nombre} question active sera exportée.`} Les questions désactivées ne le sont jamais.</p>
        </fieldset>

        <fieldset>
          <legend>Correction et chronomètre</legend>
          {#if examen}
            <p class="discret">Examen : correction à la fin, sans corrigé ; les réponses sont enregistrées dans une copie chiffrée.</p>
            <label>Type de questions
              <select bind:value={typeImpose}>
                <option value={null}>Toutes</option>
                <option value="unique">Réponse unique seulement</option>
                <option value="multiple">Réponses multiples seulement</option>
              </select>
            </label>
          {:else}
            <label class="choix"><input type="radio" bind:group={mode} value="immediate" /> Immédiate : juste ou faux après chaque question</label>
            <label class="choix"><input type="radio" bind:group={mode} value="fin" /> À la fin : résultat après la remise de la série</label>
            <label class="choix"><input type="checkbox" bind:checked={afficherCorrige} /> Montrer les bonnes réponses et les explications</label>
            <p class="discret">Le candidat choisit lui-même le type de questions de chaque série.</p>
          {/if}
          <label class="choix">
            <input type="checkbox" bind:checked={chrono} /> Limiter la durée d'une série à
            <input type="number" min="1" max="600" bind:value={minutes} class="court" disabled={!chrono} /> minutes
          </label>
        </fieldset>

        <fieldset>
          <legend>Mot de passe</legend>
          <p class="discret">
            Il chiffre le paquet. Le formateur le saisit une fois sur chaque poste candidat, en installant le
            paquet ; les candidats ne le connaissent pas. Il ne peut pas être retrouvé s'il est oublié.
          </p>
          <label>Mot de passe <input type={voir ? "text" : "password"} bind:value={motDePasse} autocomplete="new-password" class="moyen" /></label>
          <label>Confirmation <input type={voir ? "text" : "password"} bind:value={confirmation} autocomplete="new-password" class="moyen" /></label>
          <label class="choix"><input type="checkbox" bind:checked={voir} /> Afficher le mot de passe</label>
          {#if motDePasse && problemeMdp}<p class="erreur-texte">{problemeMdp}</p>{/if}
        </fieldset>

        <div class="boutons">
          <button type="submit" class="principal" disabled={nombre === 0 || problemeMdp !== ""}>Exporter le paquet n° {info.prochaine_version}…</button>
        </div>
      </form>
    </section>

    <section class="carte">
      <h2>Vérifier un paquet</h2>
      <p class="discret">Ouvre un paquet comme le fera le logiciel Candidat, avec son mot de passe.</p>
      <form class="ligne" onsubmit={(e) => { e.preventDefault(); verifier(); }}>
        <label>Mot de passe <input type="password" bind:value={mdpVerif} autocomplete="off" class="moyen" /></label>
        <button type="submit" disabled={mdpVerif === ""}>Choisir le paquet…</button>
      </form>
    </section>
  {/if}

  {#if verifie}
    <section class="carte" bind:this={carteVerifie}>
      <h2>Paquet vérifié</h2>
      <p>
        Mot de passe correct, fichier intact, {pluriel(verifie.nb_questions, "question")} déchiffrable{verifie.nb_questions > 1 ? "s" : ""} par le logiciel Candidat.
        {#if !verifie.connu}<span class="erreur-texte">Ce paquet ne figure pas dans l'historique de cette base.</span>{/if}
      </p>
      <dl>
        <dt>Paquet</dt><dd>n° {verifie.version}, {libelleType(verifie.type_paquet)}, créé le {verifie.cree_le}</dd>
        {#if verifie.titre}<dt>Titre</dt><dd>{verifie.titre}</dd>{/if}
        <dt>Domaines</dt><dd>{verifie.domaines.map((d) => `${d.nom} (${d.questions})`).join(", ")}</dd>
        <dt>Correction</dt>
        <dd>
          {verifie.type_impose ? (verifie.type_impose === "unique" ? "réponse unique seulement, " : "réponses multiples seulement, ") : ""}{verifie.reglages.mode === "immediate" ? "immédiate" : "à la fin"}{verifie.reglages.afficher_corrige ? ", avec corrigé" : ", sans corrigé"}{verifie.reglages.duree_minutes ? `, ${verifie.reglages.duree_minutes} min par série` : ", sans chronomètre"}
        </dd>
      </dl>
    </section>
  {/if}

  {#if info}
    <section class="carte">
      <h2>Copies d'examen</h2>
      <p class="discret">
        À la fin d'un examen, le logiciel Candidat enregistre une copie chiffrée (fichier .qcmr). Ce
        Concepteur la lit grâce au paquet d'examen qu'il a exporté : pas besoin de ressaisir le mot de passe. Rapportez ces fichiers (clé USB, messagerie…) puis corrigez-les ici.
      </p>
      <div class="boutons"><button onclick={corrigerCopies}>Corriger des copies…</button></div>
      {#if copies.length > 0}
        <table class="copies">
          <thead><tr><th>Candidat</th><th>Remise</th><th>Série</th><th>Score</th></tr></thead>
          <tbody>
            {#each copies as c, i (i)}
              {#if c.erreur}
                <tr><td colspan="4"><span class="erreur-texte">{c.fichier}</span> : {c.erreur}</td></tr>
              {:else}
                <tr>
                  <td><strong>{c.nom.toUpperCase()}</strong> {c.prenom}</td>
                  <td>{c.remise_le}</td>
                  <td>{c.domaine}, niveaux {c.niveaux} <span class="discret">(paquet n° {c.version})</span></td>
                  <td>
                    <strong>{c.justes} / {c.total}</strong>
                    <span class="discret">({c.total ? Math.round((100 * c.justes) / c.total) : 0} %)</span>
                    {#if c.temps_ecoule}<span class="discret"> – temps écoulé</span>{/if}
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      {/if}
    </section>
  {/if}

  <section class="carte">
    <h2>Paquets exportés</h2>
    {#if historique.length === 0}
      <p class="discret">Aucun paquet exporté depuis la base de travail.</p>
    {:else}
      <table>
        <thead><tr><th>N°</th><th>Type</th><th>Date</th><th>Questions</th><th>Empreinte du fichier</th></tr></thead>
        <tbody>
          {#each historique as l (l.version + l.empreinte)}
            <tr>
              <td>{l.version}</td>
              <td>{libelleType(l.type_paquet)}</td>
              <td>{l.cree_le}</td>
              <td>{l.nb_questions}</td>
              <td class="empreinte" title={l.empreinte}>{l.empreinte.slice(0, 16)}…</td>
            </tr>
          {/each}
        </tbody>
      </table>
    {/if}
  </section>
</div>

<style>
  .page {
    display: flex;
    flex-direction: column;
    gap: 16px;
    max-width: 820px;
    overflow-y: auto;
    padding-bottom: 20px;
  }
  section {
    padding: 18px 24px;
  }
  h2 {
    margin-bottom: 8px;
  }
  p {
    margin: 6px 0;
  }
  .boutons {
    display: flex;
    gap: 8px;
    margin-top: 10px;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  fieldset {
    border: 1px solid var(--bordure);
    border-radius: var(--rayon);
    padding: 10px 16px 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 0;
  }
  legend {
    font-weight: 600;
    padding: 0 6px;
  }
  label {
    color: var(--texte);
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .large {
    flex: 1;
  }
  .court {
    width: 76px;
  }
  .moyen {
    width: 260px;
  }
  form.ligne {
    flex-direction: row;
    align-items: center;
    gap: 12px;
  }
  .domaines {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding-left: 24px;
  }
  .empreinte {
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
  }
  .succes {
    background: #e8f5ec;
    color: #1d6b3a;
    border-radius: var(--rayon);
    padding: 8px 12px;
  }
  .erreur-texte {
    color: var(--danger, #b42318);
    font-weight: 600;
  }
  table {
    width: 100%;
    border-collapse: collapse;
  }
  th,
  td {
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--bordure);
  }
  dl {
    display: grid;
    grid-template-columns: max-content 1fr;
    gap: 4px 16px;
    margin: 10px 0 0;
  }
  dt {
    color: var(--discret);
  }
  dd {
    margin: 0;
  }
</style>
