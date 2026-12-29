package fr.qcm.concepteur

import android.app.Activity
import android.content.ClipData
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File
import java.io.IOException

private const val DOSSIER = "QCM Concepteur"
private const val TYPE_PDF = "application/pdf"
private const val TYPE_AUTRE = "application/octet-stream"

@InvokeArg
class AEnregistrer {
  lateinit var chemin: String
  lateinit var dossier: String
}

@InvokeArg
class APartager {
  lateinit var uris: Array<String>
}

@InvokeArg
class ANommer {
  lateinit var uri: String
}

/**
 * Sujets PDF, paquets et bases : copie dans le dossier Documents de l'appareil et partage.
 * Appelé seulement par le code Rust (src/android.rs), jamais par l'interface.
 */
@TauriPlugin
class PartagePlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun enregistrer(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(AEnregistrer::class.java)
      invoke.resolve(dansDocuments(File(args.chemin), "$DOSSIER/${args.dossier}"))
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  /** Dossier Documents partagé : depuis Android 10, aucune autorisation à demander. */
  private fun dansDocuments(source: File, dossier: String): JSObject {
    val fichiers = activity.contentResolver
    val valeurs = ContentValues().apply {
      put(MediaStore.MediaColumns.DISPLAY_NAME, source.name)
      put(MediaStore.MediaColumns.MIME_TYPE, if (source.extension == "pdf") TYPE_PDF else TYPE_AUTRE)
      put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_DOCUMENTS}/$dossier")
      put(MediaStore.MediaColumns.IS_PENDING, 1)
    }
    val collection = MediaStore.Files.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    val uri = fichiers.insert(collection, valeurs) ?: throw IOException("dossier Documents indisponible")
    try {
      val sortie = fichiers.openOutputStream(uri) ?: throw IOException("écriture refusée")
      sortie.use { s -> source.inputStream().use { it.copyTo(s) } }
      fichiers.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
    } catch (e: Exception) {
      fichiers.delete(uri, null, null)
      throw e
    }
    // Android numérote un fichier dont le nom est déjà pris : on affiche le nom retenu.
    val nom = nomAffiche(uri) ?: source.name
    return JSObject().apply {
      put("uri", uri.toString())
      put("emplacement", "Documents/$dossier/$nom")
    }
  }

  private fun nomAffiche(uri: Uri): String? =
    activity.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use {
      if (it.moveToFirst()) it.getString(0) else null
    }

  @Command
  fun nom(invoke: Invoke) {
    try {
      val uri = Uri.parse(invoke.parseArgs(ANommer::class.java).uri)
      invoke.resolve(JSObject().apply { put("nom", nomAffiche(uri)) })
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  @Command
  fun partager(invoke: Invoke) {
    try {
      val uris = ArrayList(invoke.parseArgs(APartager::class.java).uris.map { Uri.parse(it) })
      val envoi = Intent(if (uris.size == 1) Intent.ACTION_SEND else Intent.ACTION_SEND_MULTIPLE).apply {
        type = activity.contentResolver.getType(uris[0]) ?: TYPE_AUTRE
        if (uris.size == 1) putExtra(Intent.EXTRA_STREAM, uris[0])
        else putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
        clipData = ClipData.newRawUri(null, uris[0]).apply {
          uris.drop(1).forEach { addItem(ClipData.Item(it)) }
        }
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      }
      activity.startActivity(Intent.createChooser(envoi, "Envoyer"))
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }
}
