<script lang="ts">
  // Ajout, aperçu et retrait d'images PNG ou JPEG (question ou proposition de réponse).
  import { urlImage, type ImageQcm } from "./api";

  const TAILLE_MAX = 5 * 1024 * 1024;

  let {
    images = $bindable(),
    libelle = "Ajouter une image",
    petit = false,
  }: { images: ImageQcm[]; libelle?: string; petit?: boolean } = $props();

  let erreur = $state("");
  let selecteur: HTMLInputElement;

  /** Une photo de téléphone dépasse souvent la limite : elle est réduite plutôt que refusée. */
  async function reduire(fichier: File): Promise<File> {
    const photo = await createImageBitmap(fichier);
    const echelle = Math.min(1, 2000 / Math.max(photo.width, photo.height));
    const toile = document.createElement("canvas");
    toile.width = Math.round(photo.width * echelle);
    toile.height = Math.round(photo.height * echelle);
    toile.getContext("2d")!.drawImage(photo, 0, 0, toile.width, toile.height);
    photo.close();
    const contenu = await new Promise<Blob | null>((fini) => toile.toBlob(fini, "image/jpeg", 0.85));
    if (!contenu) throw new Error("image illisible");
    return new File([contenu], fichier.name.replace(/\.[^.]+$/, "") + ".jpg", { type: "image/jpeg" });
  }

  function lire(fichier: File): Promise<ImageQcm> {
    return new Promise((resolve, reject) => {
      const lecteur = new FileReader();
      lecteur.onload = () => {
        const url = String(lecteur.result);
        resolve({
          id: null,
          nom: fichier.name,
          mime: fichier.type,
          base64: url.slice(url.indexOf(",") + 1),
        });
      };
      lecteur.onerror = () => reject(lecteur.error);
      lecteur.readAsDataURL(fichier);
    });
  }

  async function ajouter(e: Event) {
    erreur = "";
    const fichiers = Array.from((e.currentTarget as HTMLInputElement).files ?? []);
    for (let fichier of fichiers) {
      if (!["image/png", "image/jpeg"].includes(fichier.type)) {
        erreur = `« ${fichier.name} » n'est pas une image PNG ou JPEG.`;
        continue;
      }
      if (fichier.type === "image/jpeg" && fichier.size > TAILLE_MAX) {
        fichier = await reduire(fichier).catch(() => fichier);
      }
      if (fichier.size > TAILLE_MAX) {
        erreur = `« ${fichier.name} » dépasse 5 Mo.`;
        continue;
      }
      images = [...images, await lire(fichier)];
    }
    selecteur.value = "";
  }

  function retirer(index: number) {
    images = images.filter((_, i) => i !== index);
  }
</script>

<div class={["images", { petit }]}>
  {#each images as image, i (i)}
    <figure>
      <button type="button" class="retirer" title="Retirer l'image" aria-label="Retirer {image.nom}" onclick={() => retirer(i)}>×</button>
      <img src={urlImage(image)} alt={image.nom} />
      <figcaption title={image.nom}>{image.nom}</figcaption>
    </figure>
  {/each}
  <button type="button" class="ajout" onclick={() => selecteur.click()}>+ {libelle}</button>
  <input
    bind:this={selecteur}
    type="file"
    accept="image/png,image/jpeg"
    multiple
    hidden
    onchange={ajouter}
  />
</div>
{#if erreur}<p class="erreur">{erreur}</p>{/if}

<style>
  .images {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: flex-start;
  }
  figure {
    position: relative;
    margin: 0;
    width: 120px;
    border: 1px solid var(--bordure);
    border-radius: 6px;
    padding: 4px;
    background: var(--surface);
  }
  .petit figure {
    width: 84px;
  }
  img {
    display: block;
    width: 100%;
    height: 80px;
    object-fit: contain;
  }
  .petit img {
    height: 56px;
  }
  figcaption {
    font-size: 11px;
    color: var(--discret);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-top: 2px;
  }
  .retirer {
    position: absolute;
    top: 2px;
    right: 2px;
    padding: 0 6px;
    line-height: 18px;
    border-radius: 50%;
  }
  .ajout {
    border-style: dashed;
    color: var(--discret);
  }
  .petit .ajout {
    font-size: 12px;
    padding: 3px 8px;
  }
  .erreur {
    margin: 6px 0 0;
  }
</style>
