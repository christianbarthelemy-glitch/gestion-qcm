<script lang="ts" module>
  /** Un seul son à la fois : en lancer un met l'autre en pause. */
  let enLecture: HTMLMediaElement | null = null;
</script>

<script lang="ts">
  // Lecteur d'un son ou d'une vidéo : lecture, pause, arrêt, recul, avance, position. Les boutons
  // sont les nôtres, pour être les mêmes sous Windows, Linux, Android et iOS.
  import { onDestroy, tick } from "svelte";
  import { enErreur, lireMedia, type MediaQcm } from "./api";

  const SAUT = 10;

  let { media, libelle }: { media: MediaQcm; libelle?: string } = $props();

  const video = $derived(media.mime.startsWith("video/"));
  const nom = $derived(libelle ?? (video ? "Vidéo" : "Son"));

  let element = $state<HTMLMediaElement>();
  let adresse = $state("");
  let chargement = $state(false);
  let erreur = $state("");
  let pause = $state(true);
  let position = $state(0);
  let duree = $state(NaN);
  let agrandi = $state(false);
  let detruit = false;

  // Un son enregistré à la volée peut ne pas annoncer sa durée.
  const dureeConnue = $derived(Number.isFinite(duree) && duree > 0);

  onDestroy(() => {
    detruit = true;
    element?.pause();
    if (enLecture === element) enLecture = null;
    if (adresse) URL.revokeObjectURL(adresse);
  });

  /** Le fichier n'est lu qu'à la première écoute : une question peut en avoir plusieurs, lourds. */
  async function charger() {
    chargement = true;
    try {
      const contenu = await lireMedia(media.id);
      if (detruit) return;
      adresse = URL.createObjectURL(new Blob([contenu], { type: media.mime }));
      await tick();
    } finally {
      chargement = false;
    }
  }

  async function basculer() {
    if (chargement) return;
    erreur = "";
    try {
      if (!adresse) await charger();
      if (!element) return;
      if (element.paused) await element.play();
      else element.pause();
    } catch (e) {
      // Une lecture interrompue aussitôt par une pause n'est pas une panne ; un fichier illisible
      // est signalé par `illisible`.
      if (e instanceof DOMException && ["AbortError", "NotSupportedError"].includes(e.name)) return;
      erreur = enErreur(e).message;
    }
  }

  function arreter() {
    if (!element) return;
    element.pause();
    element.currentTime = 0;
  }

  function sauter(secondes: number) {
    if (!element) return;
    const fin = dureeConnue ? duree : Infinity;
    element.currentTime = Math.min(fin, Math.max(0, element.currentTime + secondes));
  }

  function illisible() {
    const linux = /Linux/.test(navigator.userAgent) && !/Android/.test(navigator.userAgent);
    erreur = "Cet appareil ne sait pas lire ce fichier." + (linux ? " Installez le paquet gstreamer1.0-libav (Ubuntu, Debian) ou gstreamer1-plugin-libav (Fedora)." : "");
  }

  function commence() {
    if (enLecture && enLecture !== element) enLecture.pause();
    enLecture = element ?? null;
  }

  const horloge = (s: number) =>
    Number.isFinite(s) ? `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}` : "–:––";
</script>

<svelte:window onkeydown={(e) => { if (agrandi && e.key === "Escape") agrandi = false; }} />

<div class={["lecteur", { video, agrandi }]} role={agrandi ? "dialog" : "group"} aria-modal={agrandi || undefined} aria-label={nom}>
  {#if video}
    <!-- svelte-ignore a11y_media_has_caption -->
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
    <video
      bind:this={element}
      bind:paused={pause}
      bind:currentTime={position}
      bind:duration={duree}
      src={adresse || undefined}
      playsinline
      onplay={commence}
      onerror={illisible}
      onclick={basculer}
    ></video>
  {:else}
    <audio
      bind:this={element}
      bind:paused={pause}
      bind:currentTime={position}
      bind:duration={duree}
      src={adresse || undefined}
      onplay={commence}
      onerror={illisible}
    ></audio>
  {/if}
  <div class="commandes">
    <button type="button" class="lire" onclick={basculer} disabled={chargement} aria-label={pause ? `Lire : ${nom}` : `Mettre en pause : ${nom}`}>
      <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true">
        <path fill="currentColor" d={pause ? "M7 4v16l13-8z" : "M6 4h4v16H6zM14 4h4v16h-4z"} />
      </svg>
      {chargement ? "Chargement…" : pause ? "Lire" : "Pause"}
    </button>
    <button type="button" onclick={arreter} disabled={!adresse || (pause && position === 0)} title="Arrêter et revenir au début" aria-label="Arrêter et revenir au début">
      <svg viewBox="0 0 24 24" width="18" height="18" aria-hidden="true"><path fill="currentColor" d="M5 5h14v14H5z" /></svg>
    </button>
    <button type="button" onclick={() => sauter(-SAUT)} disabled={!adresse || position === 0} aria-label={`Reculer de ${SAUT} secondes`}>−{SAUT} s</button>
    <button type="button" onclick={() => sauter(SAUT)} disabled={!adresse} aria-label={`Avancer de ${SAUT} secondes`}>+{SAUT} s</button>
    <input
      type="range"
      min="0"
      max={dureeConnue ? duree : 1}
      step="0.1"
      value={dureeConnue ? position : 0}
      disabled={!dureeConnue}
      aria-label="Position"
      aria-valuetext={horloge(position)}
      oninput={(e) => { if (element) element.currentTime = Number(e.currentTarget.value); }}
    />
    <span class="temps">{horloge(position)} / {horloge(dureeConnue ? duree : NaN)}</span>
    {#if video}
      <button type="button" onclick={() => (agrandi = !agrandi)}>{agrandi ? "Réduire" : "Agrandir"}</button>
    {/if}
  </div>
  {#if erreur}<p class="erreur" role="alert">{erreur}</p>{/if}
</div>

<style>
  .lecteur {
    display: flex;
    flex-direction: column;
    gap: 6px;
    max-width: 560px;
    padding: 8px;
    border: 1px solid var(--bordure);
    border-radius: 6px;
    background: var(--surface);
    color: var(--texte);
    font-weight: 400;
  }
  video {
    display: block;
    width: 100%;
    max-height: 320px;
    aspect-ratio: 16 / 9;
    object-fit: contain;
    background: #000;
    border-radius: 4px;
  }
  audio {
    display: none;
  }
  .commandes {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
  }
  .commandes button {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 9px;
    white-space: nowrap;
  }
  /* Largeur fixe : les autres boutons ne bougent pas quand le mot change. */
  .lire {
    min-width: 82px;
  }
  input[type="range"] {
    flex: 1 1 110px;
    min-width: 0;
    padding: 0;
    border: none;
    background: none;
    accent-color: var(--accent);
  }
  .temps {
    font-size: 13px;
    color: var(--discret);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }
  .erreur {
    margin: 0;
  }
  .agrandi {
    position: fixed;
    inset: 0;
    z-index: 50;
    max-width: none;
    border: none;
    border-radius: 0;
    padding: calc(8px + env(safe-area-inset-top)) calc(8px + env(safe-area-inset-right))
      calc(8px + env(safe-area-inset-bottom)) calc(8px + env(safe-area-inset-left));
  }
  .agrandi video {
    flex: 1;
    min-height: 0;
    max-height: none;
    aspect-ratio: auto;
  }
</style>
