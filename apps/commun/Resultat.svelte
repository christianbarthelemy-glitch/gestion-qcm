<script lang="ts">
  import Texte from "./Texte.svelte";
  // Résultat d'une série : score, puis juste ou faux par question (et corrigé si autorisé).
  import Lecteur from "./Lecteur.svelte";
  import { urlImage, type BilanSerie, type Serie } from "./api";

  let {
    serie,
    bilan,
    onRecommencer,
  }: { serie: Serie; bilan: BilanSerie; onRecommencer: () => void } = $props();

  type Ligne = BilanSerie["lignes"][number];
  const estBonne = (l: Ligne, id: number) => l.correction.bonnes_reponses?.includes(id) ?? false;
  const estCochee = (l: Ligne, id: number) => l.choix?.includes(id) ?? false;
  const lettre = (i: number) => String.fromCharCode(65 + i);
</script>

<section class="carte">
  <header>
    <div class="score">
      <span class="note">{bilan.justes} / {bilan.total}</span>
      <span class="pourcentage">{bilan.pourcentage} %</span>
    </div>
    <div>
      <h2>Série terminée</h2>
      {#if bilan.temps_ecoule}<p class="erreur">Le temps imparti était écoulé.</p>{/if}
      <p class="discret">Barème « tout ou rien » : une question est juste seulement si toutes ses bonnes réponses, et elles seules, sont cochées.</p>
    </div>
    <button class="principal" onclick={onRecommencer}>Nouvelle série</button>
  </header>

  <ol>
    {#each bilan.lignes as ligne, i}
      <li class={ligne.correction.juste ? "juste" : "faux"}>
        <div class="entete">
          <span class="etat">{ligne.correction.juste ? "Juste" : ligne.choix ? "Faux" : "Sans réponse"}</span>
          <span class="enonce">{#if serie.questions[i].enonce}<Texte texte={serie.questions[i].enonce} />{:else}(énoncé sans texte){/if}</span>
        </div>
        {#if ligne.correction.bonnes_reponses}
          {#each serie.questions[i].medias as media (media.id)}<div class="media"><Lecteur {media} /></div>{/each}
          <ul>
            {#each serie.questions[i].propositions as p, j}
              <li class={{ bonne: estBonne(ligne, p.id), cochee: estCochee(ligne, p.id) }}>
                <span class="lettre">{lettre(j)}</span>
                {#if p.texte}<Texte texte={p.texte} classe="proposition" />{/if}
                {#each p.images as image}<img src={urlImage(image)} alt={image.nom} />{/each}
                {#each p.medias as media (media.id)}<Lecteur {media} libelle={`Média de la proposition ${lettre(j)}`} />{/each}
                {#if estBonne(ligne, p.id)}<span class="badge">bonne réponse</span>{/if}
                {#if estCochee(ligne, p.id)}<span class="badge">votre choix</span>{/if}
              </li>
            {/each}
          </ul>
          {#if ligne.correction.explication}<div class="explication"><Texte texte={ligne.correction.explication} /></div>{/if}
        {/if}
      </li>
    {/each}
  </ol>
</section>

<style>
  section {
    padding: 20px 24px;
    overflow-y: auto;
    max-width: 960px;
    width: 100%;
    margin: 0 auto;
  }
  header {
    display: flex;
    gap: 24px;
    align-items: center;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--bordure);
  }
  header > div:nth-child(2) {
    flex: 1;
  }
  header p {
    margin: 6px 0 0;
  }
  .score {
    display: flex;
    flex-direction: column;
    align-items: center;
    min-width: 110px;
    padding: 12px;
    border-radius: var(--rayon);
    background: var(--accent-clair);
    color: var(--accent);
  }
  .note {
    font-size: 26px;
    font-weight: 700;
  }
  .pourcentage {
    font-size: 15px;
  }
  ol {
    list-style: none;
    padding: 0;
    margin: 16px 0 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  ol > li {
    border: 1px solid var(--bordure);
    border-left-width: 4px;
    border-radius: var(--rayon);
    padding: 10px 14px;
  }
  ol > li.juste {
    border-left-color: var(--succes);
  }
  ol > li.faux {
    border-left-color: var(--danger);
  }
  .entete {
    display: flex;
    gap: 12px;
  }
  .entete .enonce {
    flex: 1;
    min-width: 0;
  }
  ul li :global(.proposition) {
    min-width: 0;
  }
  .etat {
    font-weight: 600;
    min-width: 110px;
    flex-shrink: 0;
  }
  .juste .etat {
    color: var(--succes);
  }
  .faux .etat {
    color: var(--danger);
  }
  ul {
    list-style: none;
    padding: 0 0 0 122px;
    margin: 8px 0 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  ul li {
    display: flex;
    align-items: baseline;
    gap: 8px;
    color: var(--discret);
  }
  ul li.bonne {
    color: var(--succes);
    font-weight: 600;
  }
  ul li.cochee:not(.bonne) {
    color: var(--danger);
  }
  ul img {
    max-height: 48px;
    border-radius: 4px;
  }
  .lettre {
    font-weight: 600;
  }
  .media {
    margin: 8px 0 0 122px;
  }
  .explication {
    margin: 8px 0 0 122px;
    color: var(--texte);
  }
  @media (max-width: 640px) {
    section {
      padding: 14px 12px;
    }
    header {
      flex-direction: column;
      align-items: stretch;
      gap: 12px;
    }
    .entete {
      flex-direction: column;
      gap: 4px;
    }
    ul {
      padding-left: 0;
    }
    ul li {
      flex-wrap: wrap;
    }
    ul li :global(.proposition) {
      flex: 1 1 70%;
    }
    ul img {
      max-width: 100%;
    }
    .explication,
    .media {
      margin-left: 0;
    }
  }
</style>
