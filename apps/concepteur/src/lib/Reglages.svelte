<script lang="ts">
  // Réglages du Concepteur : en-tête des PDF, dossiers par défaut, base ouverte,
  // fusion et division de bases.
  import { onDestroy, onMount } from "svelte";
  import { open } from "@tauri-apps/plugin-dialog";
  import { adapterAffichage, estMobile } from "./appareil.svelte";
  import Images from "./Images.svelte";
  import { dossiers } from "./dossiers.svelte";
  import { cheminLisible, choisirBases, demanderNom, dossierPourBases, enregistrerSous, mobile } from "./fichiers.svelte";
  import { SEPARATEUR_DEFAUT, SEPARATEURS } from "./recherche";
  import {
    enErreur,
    pdf,
    reglages,
    type BaseProduite,
    type Domaine,
    type ImageQcm,
    type InfoBase,
    type RapportFusion,
    type ReglagesPoste,
  } from "./api";

  let {
    base,
    domaines,
    onOuvrirChemin,
    onBases,
    onOuvrir,
    onNouvelle,
  }: {
    base: InfoBase;
    domaines: Domaine[];
    /** Ouvre une base (par exemple celle qui vient d'être créée par une fusion). */
    onOuvrirChemin: (chemin: string) => void;
    /** Nouvelle liste des bases ouvertes, après un déplacement. */
    onBases: (bases: InfoBase[]) => void;
    onOuvrir: () => void;
    onNouvelle: () => void;
  } = $props();

  let message = $state("");
  let erreur = $state("");
  let page = $state<HTMLDivElement>();

  // En-tête des PDF
  let organisme = $state("");
  let titre = $state("");
  let consignes = $state("");
  let logos = $state<ImageQcm[]>([]);
  let enTeteCharge = $state(false);
  let etatEnTete = $state<"" | "enregistre" | "echec">("");
  let minuterie: ReturnType<typeof setTimeout> | undefined;

  // Division
  let modeDivision = $state<"domaine" | "selection">("domaine");
  let choisis = $state<number[]>([]);
  let niveauMin = $state(1);
  let niveauMax = $state(10);

  let rapport = $state<RapportFusion | null>(null);
  let produites = $state<BaseProduite[]>([]);

  $effect(() => {
    if (message || erreur) page?.scrollTo({ top: 0, behavior: "smooth" });
  });

  /** Un seul logo, enregistré dès qu'il change : le dernier ajouté remplace le précédent. */
  function changerLogo(liste: ImageQcm[]) {
    logos = liste.slice(-1);
    enregistrerEnTete();
  }

  onMount(async () => {
    try {
      const e = await pdf.enTete();
      organisme = e.organisme;
      titre = e.titre;
      consignes = e.consignes;
      logos = e.logo ? [e.logo] : [];
      enTeteCharge = true;
    } catch (e) {
      erreur = enErreur(e).message;
    }
  });

  async function action(f: () => Promise<string | void>) {
    erreur = "";
    message = "";
    try {
      message = (await f()) ?? "";
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  // L'en-tête s'enregistre seul : rien n'est perdu si l'on ferme le logiciel sans valider.
  async function enregistrerEnTete() {
    clearTimeout(minuterie);
    if (!enTeteCharge) return;
    try {
      await pdf.enregistrerEnTete({ organisme, titre, consignes, logo: logos[0] ?? null });
      etatEnTete = "enregistre";
    } catch (e) {
      etatEnTete = "echec";
      erreur = enErreur(e).message;
    }
  }

  function enregistrerBientot() {
    clearTimeout(minuterie);
    etatEnTete = "";
    minuterie = setTimeout(enregistrerEnTete, 400);
  }
  // Quitter un champ l'a déjà enregistré ; plus tard, la base de travail aurait pu changer.
  onDestroy(() => clearTimeout(minuterie));

  // ------------------------------------------------------------ dossiers

  type CleDossier = Exclude<keyof ReglagesPoste, "separateur_recherche" | "affichage">;
  const LIBELLES: Record<CleDossier, string> = {
    dossier_pdf: "Sujets PDF",
    dossier_bases: "Bases de questions",
    dossier_paquets: "Paquets et copies d'examen",
  };
  const CLES = Object.keys(LIBELLES) as CleDossier[];

  const choisirDossier = (cle: CleDossier) =>
    action(async () => {
      const choix = await open({ title: LIBELLES[cle], directory: true, defaultPath: dossiers[cle] ?? undefined });
      if (typeof choix !== "string") return;
      await reglages.enregistrer({ ...dossiers, [cle]: choix });
      dossiers[cle] = choix;
      return `Dossier « ${LIBELLES[cle]} » enregistré.`;
    });

  const oublierDossier = (cle: CleDossier) =>
    action(async () => {
      await reglages.enregistrer({ ...dossiers, [cle]: null });
      dossiers[cle] = null;
    });

  // ------------------------------------------------------------ recherche

  let separateur = $state(dossiers.separateur_recherche ?? SEPARATEUR_DEFAUT);

  const enregistrerSeparateur = () =>
    action(async () => {
      await reglages.enregistrer({ ...dossiers, separateur_recherche: separateur });
      dossiers.separateur_recherche = separateur;
      return `Séparateur des mots clés enregistré : « ${separateur} ».`;
    });

  // ------------------------------------------------------------ affichage

  const AFFICHAGES = [
    { valeur: "auto", titre: "Automatique", detail: "petit écran sur un téléphone ou une tablette debout, grand écran sinon" },
    { valeur: "petit", titre: "Petit écran", detail: "tout sur une colonne, adapté au téléphone tenu debout" },
    { valeur: "grand", titre: "Grand écran", detail: "comme sur ordinateur ; sur un téléphone, écartez deux doigts pour agrandir" },
  ] as const;
  let affichage = $state<(typeof AFFICHAGES)[number]["valeur"]>(dossiers.affichage ?? "auto");

  const enregistrerAffichage = () =>
    action(async () => {
      await reglages.enregistrer({ ...dossiers, affichage });
      dossiers.affichage = affichage;
      adapterAffichage();
    });

  // ------------------------------------------------------------ base

  const nomSansExtension = (nom: string) => nom.replace(/\.db$/i, "");

  const deplacer = () =>
    action(async () => {
      const choix = await enregistrerSous("base", "Déplacer la base", base.nom);
      if (!choix) return;
      const liste = await reglages.deplacerBase(choix);
      onBases(liste);
      return `Base déplacée : ${liste.find((b) => b.travail)?.chemin ?? ""}`;
    });

  const renommer = () =>
    action(async () => {
      await demanderNom({
        titre: "Renommer la base",
        libelle: "Renommer",
        nom: nomSansExtension(base.nom),
        valider: async (nom) => onBases(await reglages.renommerBase(nom)),
      });
    });

  const envoyerBase = () =>
    action(async () => {
      const copie = await mobile.publierBase(base.uid);
      await mobile.partager(copie.adresses);
      return `Base enregistrée dans ${copie.emplacement}`;
    });

  const fusionner = () =>
    action(async () => {
      rapport = null;
      const sources = await choisirBases("Bases à fusionner (choisissez-en au moins deux)", {
        minimum: 2, ouvertesAussi: true, libelle: "Continuer",
      });
      if (sources.length === 0) return;
      if (sources.length < 2) throw new Error("Choisissez au moins deux bases (Ctrl + clic).");
      const destination = await enregistrerSous("base", "Nouvelle base fusionnée", "banque-fusionnee.db");
      if (!destination) return;
      rapport = await reglages.fusionner(sources, destination);
      return `Nouvelle base créée : ${rapport.questions} questions dans ${rapport.domaines} domaine${rapport.domaines > 1 ? "s" : ""}. Les bases d'origine n'ont pas été modifiées.`;
    });

  const ouvrirFusion = () => {
    if (rapport) onOuvrirChemin(rapport.chemin);
  };

  const diviser = () =>
    action(async () => {
      produites = [];
      if (modeDivision === "domaine") {
        const dossier = await dossierPourBases("Dossier des nouvelles bases (une par domaine)");
        if (!dossier) return;
        produites = await reglages.diviser(dossier);
        return `${produites.length} nouvelle${produites.length > 1 ? "s" : ""} base${produites.length > 1 ? "s" : ""} créée${produites.length > 1 ? "s" : ""}. La base de travail n'a pas été modifiée.`;
      }
      const destination = await enregistrerSous("base", "Nouvelle base avec la sélection", `${nomSansExtension(base.nom)}-extrait.db`);
      if (!destination) return;
      const n = await reglages.extraire(destination, {
        domaines: choisis,
        niveau_min: niveauMin,
        niveau_max: niveauMax,
      });
      return `Nouvelle base créée avec ${n} question${n > 1 ? "s" : ""}. La base de travail n'a pas été modifiée.`;
    });
</script>

<div class="page" bind:this={page}>
  {#if message}<p class="succes">{message}</p>{/if}
  {#if erreur}<p class="erreur">{erreur}</p>{/if}

  {#if estMobile()}
    <section class="carte">
      <h2>Affichage</h2>
      <div class="affichages">
        {#each AFFICHAGES as a (a.valeur)}
          <label class="choix">
            <input type="radio" bind:group={affichage} value={a.valeur} onchange={enregistrerAffichage} />
            <span><strong>{a.titre}</strong> : <span class="discret">{a.detail}</span></span>
          </label>
        {/each}
      </div>
    </section>
  {/if}

  <section class="carte">
    <h2>Base de travail</h2>
    <p class="chemin">{cheminLisible(base.chemin)}</p>
    <div class="boutons">
      <button onclick={onOuvrir}>Ouvrir une autre base…</button>
      <button onclick={onNouvelle}>Nouvelle base…</button>
      {#if estMobile()}
        <button onclick={renommer}>Renommer…</button>
        <button onclick={envoyerBase}>Envoyer une copie…</button>
      {:else}
        <button onclick={deplacer}>Déplacer la base…</button>
      {/if}
    </div>
    {#if estMobile()}
      <p class="discret">Les bases restent dans l'application : désinstaller QCM Concepteur les efface. « Envoyer une copie… » permet de les sauvegarder ailleurs ou de les ouvrir sur un ordinateur.</p>
    {/if}
  </section>

  <section class="carte">
    <h2>En-tête des sujets PDF</h2>
    <p class="discret">Enregistré à mesure, dans la base de travail ({base.nom}).</p>
    <form onsubmit={(e) => { e.preventDefault(); enregistrerEnTete(); }} oninput={enregistrerBientot} onchange={enregistrerEnTete}>
      <label>Organisme <input bind:value={organisme} class="large" placeholder="Ex. : Centre de formation de Lyon" /></label>
      <label>Titre <input bind:value={titre} class="large" placeholder="Ex. : Sécurité informatique – niveau 1" /></label>
      <label class="haut">Consignes <textarea bind:value={consignes} rows="2" class="large" placeholder="Ex. : Durée 30 minutes, calculatrice interdite."></textarea></label>
      <div class="logo"><span>Logo</span><Images bind:images={() => logos, changerLogo} libelle={logos.length ? "Changer le logo" : "Ajouter un logo"} petit /></div>
      <p class="discret etat" role="status">{etatEnTete === "enregistre" ? "✓ En-tête enregistré" : etatEnTete === "echec" ? "L'en-tête n'a pas pu être enregistré." : ""}</p>
    </form>
  </section>

  {#if !estMobile()}
  <section class="carte">
    <h2>Dossiers par défaut</h2>
    <p class="discret">Les fenêtres « Ouvrir » et « Enregistrer » s'ouvrent directement dans ces dossiers. Ils sont retenus pour cet ordinateur.</p>
    <table>
      <tbody>
        {#each CLES as cle (cle)}
          <tr>
            <th>{LIBELLES[cle]}</th>
            <td class="chemin">{dossiers[cle] ?? "—"}</td>
            <td class="actions">
              <button onclick={() => choisirDossier(cle)}>Choisir…</button>
              {#if dossiers[cle]}<button onclick={() => oublierDossier(cle)}>Retirer</button>{/if}
            </td>
          </tr>
        {/each}
      </tbody>
    </table>
  </section>
  {/if}

  <section class="carte">
    <h2>Recherche de questions</h2>
    <label>
      Signe qui veut dire « OU » entre deux mots clés
      <select bind:value={separateur} onchange={enregistrerSeparateur}>
        {#each SEPARATEURS as s (s)}<option value={s}>{s}</option>{/each}
      </select>
    </label>
    <p class="discret">Exemple : <code>boucle {separateur} tableau</code> affiche les questions qui contiennent « boucle » ou « tableau ».</p>
  </section>

  <section class="carte">
    <h2>Fusionner des bases</h2>
    <p class="discret">
      Réunit plusieurs bases dans une nouvelle. Les domaines de même nom sont regroupés ; une question identique à une
      autre (même domaine, même énoncé, mêmes propositions) n'est reprise qu'une fois. Les bases d'origine ne sont pas
      modifiées.
    </p>
    <div class="boutons"><button onclick={fusionner}>Fusionner des bases…</button></div>
    {#if rapport}
      <div class="rapport">
        {#if rapport.doublons.length}
          <details open={rapport.doublons.length <= 5}>
            <summary><strong>{rapport.doublons.length} doublon{rapport.doublons.length > 1 ? "s" : ""} non repris</strong> (cliquez pour la liste)</summary>
            <ul>{#each rapport.doublons as q, i (i)}<li>{q.domaine} : « {q.enonce} » <span class="discret">({q.base})</span></li>{/each}</ul>
          </details>
        {/if}
        {#if rapport.a_verifier.length}
          <details open>
            <summary><strong>{rapport.a_verifier.length} question{rapport.a_verifier.length > 1 ? "s" : ""} à vérifier</strong> : même énoncé qu'une autre, mais propositions ou niveau différents (les deux sont gardées)</summary>
            <ul>{#each rapport.a_verifier as q, i (i)}<li>{q.domaine} : « {q.enonce} » <span class="discret">({q.base})</span></li>{/each}</ul>
          </details>
        {/if}
        {#if !rapport.doublons.length && !rapport.a_verifier.length}<p>Aucun doublon.</p>{/if}
        <p class="discret">L'historique des paquets n'est pas repris : corrigez les copies d'un ancien paquet avec la base qui l'a exporté.</p>
        <button class="principal" onclick={ouvrirFusion}>Ouvrir la nouvelle base</button>
      </div>
    {/if}
  </section>

  <section class="carte">
    <h2>Diviser la base de travail</h2>
    <p class="discret">Crée de nouvelles bases à partir de celle-ci, qui n'est pas modifiée.</p>
    <label class="choix"><input type="radio" bind:group={modeDivision} value="domaine" /> Une base par domaine</label>
    <label class="choix"><input type="radio" bind:group={modeDivision} value="selection" /> Une base avec une sélection de domaines et de niveaux</label>
    {#if modeDivision === "selection"}
      <div class="selection">
        {#each domaines as d (d.id)}
          <label class="choix"><input type="checkbox" bind:group={choisis} value={d.id} /> {d.nom}</label>
        {/each}
        <p class="discret">Aucun domaine coché : tous les domaines.</p>
        <div class="ligne">
          <label>Niveaux de <input type="number" min="1" bind:value={niveauMin} class="court" /></label>
          <label>à <input type="number" min={niveauMin} bind:value={niveauMax} class="court" /></label>
        </div>
      </div>
    {/if}
    <div class="boutons"><button onclick={diviser} disabled={modeDivision === "selection" && niveauMax < niveauMin}>Diviser…</button></div>
    {#if produites.length}
      <ul>{#each produites as p (p.chemin)}<li>{p.domaine} : {p.questions} question{p.questions > 1 ? "s" : ""} <span class="discret chemin">{cheminLisible(p.chemin)}</span></li>{/each}</ul>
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
  form {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  label {
    color: var(--texte);
    display: flex;
    align-items: center;
    gap: 8px;
  }
  label.haut {
    align-items: flex-start;
  }
  .large {
    flex: 1;
  }
  .court {
    width: 76px;
  }
  .etat {
    min-height: 1.4em;
  }
  .logo {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  .boutons {
    display: flex;
    gap: 8px;
    margin-top: 10px;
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
  th {
    width: 200px;
    font-weight: 600;
  }
  .actions {
    text-align: right;
    white-space: nowrap;
  }
  .chemin {
    font-family: ui-monospace, "Cascadia Mono", Consolas, monospace;
    font-size: 13px;
    word-break: break-all;
  }
  .selection {
    padding-left: 24px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .affichages {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .ligne {
    display: flex;
    gap: 16px;
  }
  .rapport {
    margin-top: 10px;
  }
  summary {
    cursor: pointer;
    margin: 6px 0;
  }
  ul {
    margin: 4px 0 8px;
    padding-left: 20px;
  }
  .succes {
    background: var(--succes-clair);
    color: var(--succes);
    border-radius: var(--rayon);
    padding: 8px 12px;
  }
</style>
