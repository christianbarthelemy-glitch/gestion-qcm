<script lang="ts">
  // Paquet pour le logiciel Candidat : clés de l'organisation, export chiffré, vérification.
  import { onMount, untrack } from "svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import Confirmation from "@qcm/commun/Confirmation.svelte";
  import {
    api,
    enErreur,
    paquets,
    type CopieCorrigee,
    type Domaine,
    type InfoCles,
    type LigneBilan,
    type LigneExport,
    type PaquetVerifie,
    type TypePaquet,
  } from "./api";

  let { domaines }: { domaines: Domaine[] } = $props();

  const FILTRE_PAQUET = [{ name: "Paquet de QCM", extensions: ["qcmp"] }];
  const FILTRE_CLES = [{ name: "Clés", extensions: ["txt"] }];

  let cles = $state<InfoCles | null>(null);
  let historique = $state<LigneExport[]>([]);
  let bilan = $state<LigneBilan[]>([]);
  let erreur = $state("");
  let message = $state("");
  let confirmerImport = $state(false);

  let typePaquet = $state<TypePaquet>("entrainement");
  let titre = $state("");
  let tous = $state(true);
  let choisis = $state<number[]>(untrack(() => domaines.map((d) => d.id)));
  let mode = $state<"immediate" | "fin">("fin");
  let afficherCorrige = $state(true);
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
      [cles, historique, bilan] = await Promise.all([paquets.infoCles(), paquets.exports(), api.bilan()]);
      if (!titre) titre = cles.titre;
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

  const creerCles = () => action(async () => {
    await paquets.creerCles();
    return "Clés créées. Pensez à en faire une sauvegarde.";
  });

  const sauvegarderCles = () => action(async () => {
    const chemin = await save({ title: "Sauvegarder les clés de l'organisation", filters: FILTRE_CLES, defaultPath: "cles-organisation-SECRET.txt" });
    if (!chemin) return;
    await paquets.sauvegarderCles(chemin);
    return "Sauvegarde écrite. Rangez ce fichier en lieu sûr : il permet de fabriquer des paquets en votre nom.";
  });

  const importerCles = () => action(async () => {
    confirmerImport = false;
    const chemin = await open({ title: "Importer les clés de l'organisation", filters: FILTRE_CLES, multiple: false });
    if (typeof chemin !== "string") return;
    const empreinte = await paquets.importerCles(chemin);
    return `Clés importées (empreinte ${empreinte}).`;
  });

  const clesCandidat = () => action(async () => {
    const chemin = await save({ title: "Clés pour le logiciel Candidat", filters: FILTRE_CLES, defaultPath: "cles-candidat.txt" });
    if (!chemin) return;
    await paquets.enregistrerClesCandidat(chemin);
    return "Fichier écrit. Il sert à fabriquer le logiciel Candidat de votre organisation.";
  });

  const exporter = () => action(async () => {
    verifie = null;
    const version = cles?.prochaine_version ?? 1;
    let chemin = await save({ title: "Enregistrer le paquet", filters: FILTRE_PAQUET, defaultPath: `qcm-${typePaquet}-v${version}.qcmp` });
    if (!chemin) return;
    if (!chemin.toLowerCase().endsWith(".qcmp")) chemin += ".qcmp";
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
    });
    return `Paquet n° ${ligne.version} enregistré : ${ligne.nb_questions} questions chiffrées.`;
  });

  const verifier = () => action(async () => {
    verifie = null;
    const chemin = await open({ title: "Vérifier un paquet", filters: FILTRE_PAQUET, multiple: false });
    if (typeof chemin !== "string") return;
    verifie = await paquets.verifier(chemin);
  });

  let copies = $state<CopieCorrigee[]>([]);

  const corrigerCopies = () => action(async () => {
    const choix = await open({
      title: "Copies d'examen à corriger",
      filters: [{ name: "Copie d'examen", extensions: ["qcmr"] }],
      multiple: true,
    });
    if (!choix || choix.length === 0) return;
    copies = await paquets.corrigerCopies(choix);
  });

  const libelleType = (t: string) => (t === "examen" ? "Examen" : "Entraînement");
  const pluriel = (n: number, mot: string) => `${n} ${mot}${n > 1 ? "s" : ""}`;
</script>

<div class="page" bind:this={page}>
  {#if message}<p class="succes">{message}</p>{/if}
  {#if erreur}<p class="erreur">{erreur}</p>{/if}

  <section class="carte">
    <h2>Clés de l'organisation</h2>
    {#if cles === null}
      <p class="discret">…</p>
    {:else if cles.empreinte === null}
      <p>
        Cette base n'a pas encore de clés. Elles chiffrent et signent les paquets : seul le logiciel Candidat de
        votre organisation pourra les ouvrir, et il refusera tout paquet qui ne vient pas de vous.
      </p>
      <p class="discret">Si vous avez déjà des clés (autre poste Concepteur), importez-les plutôt que d'en créer de nouvelles.</p>
      <div class="boutons">
        <button class="principal" onclick={creerCles}>Créer les clés</button>
        <button onclick={importerCles}>Importer des clés…</button>
      </div>
    {:else}
      <p>Empreinte : <strong class="empreinte">{cles.empreinte}</strong></p>
      <p class="discret">Le logiciel Candidat affiche la même empreinte : c'est ainsi qu'on vérifie qu'il appartient à votre organisation.</p>
      <div class="boutons">
        <button onclick={clesCandidat}>Clés pour le logiciel Candidat…</button>
        <button onclick={sauvegarderCles}>Sauvegarder les clés…</button>
        <button onclick={() => (confirmerImport = true)}>Importer des clés…</button>
      </div>
    {/if}
  </section>

  {#if cles?.empreinte}
    <section class="carte">
      <h2>Exporter un paquet</h2>
      <form onsubmit={(e) => { e.preventDefault(); exporter(); }}>
        <fieldset>
          <legend>Type</legend>
          <label class="choix"><input type="radio" bind:group={typePaquet} value="entrainement" /> Entraînement : le candidat peut voir s'il a juste</label>
          <label class="choix"><input type="radio" bind:group={typePaquet} value="examen" /> Examen : aucune bonne réponse dans le paquet, les résultats sont scellés pour vous</label>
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
            <p class="discret">Examen : correction à la fin, sans corrigé ; le score est enregistré dans les résultats scellés.</p>
          {:else}
            <label class="choix"><input type="radio" bind:group={mode} value="immediate" /> Immédiate : juste ou faux après chaque question</label>
            <label class="choix"><input type="radio" bind:group={mode} value="fin" /> À la fin : résultat après la remise de la série</label>
            <label class="choix"><input type="checkbox" bind:checked={afficherCorrige} /> Montrer les bonnes réponses et les explications</label>
          {/if}
          <label class="choix">
            <input type="checkbox" bind:checked={chrono} /> Limiter la durée d'une série à
            <input type="number" min="1" max="600" bind:value={minutes} class="court" disabled={!chrono} /> minutes
          </label>
        </fieldset>

        <div class="boutons">
          <button type="submit" class="principal" disabled={nombre === 0}>Exporter le paquet n° {cles.prochaine_version}…</button>
          <button type="button" onclick={verifier}>Vérifier un paquet…</button>
        </div>
      </form>
    </section>
  {/if}

  {#if verifie}
    <section class="carte" bind:this={carteVerifie}>
      <h2>Paquet vérifié</h2>
      <p>
        Signature valide, {pluriel(verifie.nb_questions, "question")} déchiffrable{verifie.nb_questions > 1 ? "s" : ""} par le logiciel Candidat.
        {#if !verifie.connu}<span class="erreur-texte">Ce paquet ne figure pas dans l'historique de cette base.</span>{/if}
      </p>
      <dl>
        <dt>Paquet</dt><dd>n° {verifie.version}, {libelleType(verifie.type_paquet)}, créé le {verifie.cree_le}</dd>
        {#if verifie.titre}<dt>Titre</dt><dd>{verifie.titre}</dd>{/if}
        <dt>Domaines</dt><dd>{verifie.domaines.map((d) => `${d.nom} (${d.questions})`).join(", ")}</dd>
        <dt>Correction</dt>
        <dd>
          {verifie.reglages.mode === "immediate" ? "immédiate" : "à la fin"}{verifie.reglages.afficher_corrige ? ", avec corrigé" : ", sans corrigé"}{verifie.reglages.duree_minutes ? `, ${verifie.reglages.duree_minutes} min par série` : ", sans chronomètre"}
        </dd>
      </dl>
    </section>
  {/if}

  {#if cles?.empreinte}
    <section class="carte">
      <h2>Copies d'examen</h2>
      <p class="discret">
        À la fin d'un examen, le logiciel Candidat enregistre une copie chiffrée (fichier .qcmr) que seul ce
        Concepteur peut lire. Rapportez ces fichiers (clé USB…) puis corrigez-les ici.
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
      <p class="discret">Aucun paquet exporté depuis cette base.</p>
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

{#if confirmerImport}
  <Confirmation
    titre="Remplacer les clés ?"
    message="Les clés actuelles seront remplacées. Les logiciels Candidat déjà installés avec les anciennes clés ne pourront plus ouvrir les nouveaux paquets. Faites d'abord une sauvegarde si vous n'en avez pas."
    libelle="Choisir le fichier…"
    onConfirmer={importerCles}
    onAnnuler={() => (confirmerImport = false)}
  />
{/if}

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
