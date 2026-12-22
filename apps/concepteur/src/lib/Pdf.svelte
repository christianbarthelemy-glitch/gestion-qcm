<script lang="ts">
  // Sujets PDF à remplir (à l'écran ou sur papier), corrigés, correction des PDF rendus.
  import { onMount, untrack } from "svelte";
  import ChoixType from "@qcm/commun/ChoixType.svelte";
  import { open, save } from "@tauri-apps/plugin-dialog";
  import Images from "./Images.svelte";
  import { enErreur, passation, pdf, type Domaine, type ImageQcm, type PdfCorrige, type ChoixType as ChoixTypeValeur } from "./api";

  let { domaines }: { domaines: Domaine[] } = $props();

  let organisme = $state("");
  let titre = $state("");
  let consignes = $state("");
  let logos = $state<ImageQcm[]>([]);
  let domaineId = $state(untrack(() => domaines[0]?.id ?? 0));
  let niveauMin = $state(1);
  let niveauMax = $state(3);
  let nombre = $state(20);
  let typeQuestion = $state<ChoixTypeValeur>(null);
  let disponibles = $state<number | null>(null);
  let message = $state("");
  let erreur = $state("");
  let copies = $state<PdfCorrige[]>([]);

  onMount(async () => {
    try {
      const e = await pdf.enTete();
      organisme = e.organisme;
      titre = e.titre;
      consignes = e.consignes;
      logos = e.logo ? [e.logo] : [];
    } catch (e) {
      erreur = enErreur(e).message;
    }
  });

  // Un seul logo : le dernier ajouté remplace le précédent.
  $effect(() => {
    if (logos.length > 1) logos = [logos[logos.length - 1]];
  });

  $effect(() => {
    const [d, min, max, t] = [domaineId, niveauMin, niveauMax, typeQuestion];
    if (!d || min < 1 || max < min) {
      disponibles = 0;
      return;
    }
    passation
      .disponibles(d, min, max, t)
      .then((n) => (disponibles = n))
      .catch((e) => (erreur = enErreur(e).message));
  });

  const valide = $derived(disponibles !== null && nombre >= 1 && nombre <= disponibles);

  const nomFichier = (t: string) =>
    (t.trim() || "sujet").normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^A-Za-z0-9-]+/g, "-").toLowerCase();

  async function generer(e: SubmitEvent) {
    e.preventDefault();
    erreur = "";
    message = "";
    let chemin = await save({
      title: "Enregistrer le sujet",
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      defaultPath: `${nomFichier(titre)}.pdf`,
    });
    if (!chemin) return;
    if (!chemin.toLowerCase().endsWith(".pdf")) chemin += ".pdf";
    try {
      const r = await pdf.generer(
        { domaine_id: domaineId, niveau_min: niveauMin, niveau_max: niveauMax, nombre, type_question: typeQuestion },
        { organisme, titre, consignes, logo: logos[0] ?? null },
        chemin,
      );
      message = `Sujet de ${r.questions} questions enregistré, avec son corrigé : ${r.corrige}`;
    } catch (e) {
      erreur = enErreur(e).message;
    }
  }

  async function corriger() {
    erreur = "";
    message = "";
    const choix = await open({
      title: "PDF remplis à corriger",
      filters: [{ name: "PDF", extensions: ["pdf"] }],
      multiple: true,
    });
    if (!choix || choix.length === 0) return;
    copies = await pdf.corriger(choix);
  }
</script>

<div class="page">
  {#if message}<p class="succes">{message}</p>{/if}
  {#if erreur}<p class="erreur">{erreur}</p>{/if}

  <section class="carte">
    <h2>Créer un sujet PDF</h2>
    <p class="discret">
      Le sujet se remplit à l'écran (Nom, Prénom, Date et cases à cocher) ou s'imprime. Chaque sujet est un nouveau tirage ; son
      corrigé est enregistré à côté.
    </p>
    <form onsubmit={generer}>
      <fieldset>
        <legend>En-tête</legend>
        <label>Organisme <input bind:value={organisme} class="large" placeholder="Ex. : Centre de formation de Lyon" /></label>
        <label>Titre <input bind:value={titre} class="large" placeholder="Ex. : Sécurité informatique – niveau 1" /></label>
        <label class="haut">Consignes <textarea bind:value={consignes} rows="2" class="large" placeholder="Ex. : Durée 30 minutes, calculatrice interdite."></textarea></label>
        <div class="logo"><span>Logo</span><Images bind:images={logos} libelle={logos.length ? "Changer le logo" : "Ajouter un logo"} petit /></div>
      </fieldset>

      <fieldset>
        <legend>Série</legend>
        {#if domaines.length === 0}
          <p>Créez d'abord un domaine et des questions.</p>
        {:else}
          <label>Domaine
            <select bind:value={domaineId}>
              {#each domaines as d (d.id)}<option value={d.id}>{d.nom}</option>{/each}
            </select>
          </label>
          <div class="ligne">
            <label>Niveaux de <input type="number" min="1" bind:value={niveauMin} class="court" /></label>
            <label>à <input type="number" min={niveauMin} bind:value={niveauMax} class="court" /></label>
            <ChoixType bind:valeur={typeQuestion} />
            <label>Nombre de questions <input type="number" min="1" max={disponibles ?? undefined} bind:value={nombre} class="court" /></label>
          </div>
          <p class={["discret", { erreur: disponibles !== null && !valide }]}>
            {disponibles ?? "…"} question{(disponibles ?? 0) > 1 ? "s" : ""} active{(disponibles ?? 0) > 1 ? "s" : ""} disponible{(disponibles ?? 0) > 1 ? "s" : ""} pour ce domaine et ces niveaux.
          </p>
        {/if}
      </fieldset>
      <div><button type="submit" class="principal" disabled={!valide}>Créer le sujet et le corrigé…</button></div>
    </form>
  </section>

  <section class="carte">
    <h2>Corriger des PDF remplis</h2>
    <p class="discret">Choisissez les sujets remplis à l'écran et rendus par les candidats ; le barème est « tout ou rien ».</p>
    <div><button onclick={corriger}>Corriger des PDF…</button></div>
    {#if copies.length > 0}
      <table>
        <thead><tr><th>Candidat</th><th>Date</th><th>Score</th><th>Fichier</th></tr></thead>
        <tbody>
          {#each copies as c, i (i)}
            {#if c.erreur}
              <tr><td colspan="4"><span class="erreur-texte">{c.fichier}</span> : {c.erreur}</td></tr>
            {:else}
              <tr>
                <td><strong>{(c.nom || "?").toUpperCase()}</strong> {c.prenom}</td>
                <td>{c.date}</td>
                <td>
                  <strong>{c.justes} / {c.total}</strong>
                  <span class="discret">({c.total ? Math.round((100 * c.justes) / c.total) : 0} %)</span>
                  {#if c.modifiees.length}
                    <div class="erreur-texte petit">Questions modifiées depuis l'impression, comptées fausses : {c.modifiees.join(", ")}</div>
                  {/if}
                </td>
                <td class="discret">{c.fichier}</td>
              </tr>
            {/if}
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
  p {
    margin: 6px 0;
  }
  form {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin-top: 8px;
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
  label.haut {
    align-items: flex-start;
  }
  .large {
    flex: 1;
  }
  .court {
    width: 76px;
  }
  .ligne {
    display: flex;
    gap: 16px;
  }
  .logo {
    display: flex;
    gap: 8px;
    align-items: flex-start;
  }
  .succes {
    background: var(--succes-clair);
    color: var(--succes);
    border-radius: var(--rayon);
    padding: 8px 12px;
  }
  .erreur-texte {
    color: var(--danger);
    font-weight: 600;
  }
  .petit {
    font-size: 12px;
    font-weight: 400;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    margin-top: 10px;
  }
  th,
  td {
    text-align: left;
    padding: 6px 8px;
    border-bottom: 1px solid var(--bordure);
    vertical-align: top;
  }
</style>
