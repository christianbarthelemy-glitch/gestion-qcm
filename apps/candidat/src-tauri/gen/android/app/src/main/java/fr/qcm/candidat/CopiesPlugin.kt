package fr.qcm.candidat

import android.app.Activity
import android.content.ClipData
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import android.util.Base64
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.IOException

private const val DOSSIER = "Copies QCM"
private const val TYPE_COPIE = "application/octet-stream"

@InvokeArg
class CopieAEnregistrer {
  lateinit var nom: String
  lateinit var contenu: String
}

@InvokeArg
class CopieAPartager {
  lateinit var uri: String
}

/**
 * Copies d'examen : enregistrement dans le dossier Documents de l'appareil et partage.
 * Appelé seulement par le code Rust (src/android.rs), jamais par l'interface.
 */
@TauriPlugin
class CopiesPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun enregistrer(invoke: Invoke) {
    try {
      val args = invoke.parseArgs(CopieAEnregistrer::class.java)
      val contenu = Base64.decode(args.contenu, Base64.DEFAULT)
      invoke.resolve(dansDocuments(args.nom, contenu))
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }

  /** Dossier Documents partagé : depuis Android 10, aucune autorisation à demander. */
  private fun dansDocuments(nom: String, contenu: ByteArray): JSObject {
    val fichiers = activity.contentResolver
    val valeurs = ContentValues().apply {
      put(MediaStore.MediaColumns.DISPLAY_NAME, nom)
      put(MediaStore.MediaColumns.MIME_TYPE, TYPE_COPIE)
      put(MediaStore.MediaColumns.RELATIVE_PATH, "${Environment.DIRECTORY_DOCUMENTS}/$DOSSIER")
      put(MediaStore.MediaColumns.IS_PENDING, 1)
    }
    val collection = MediaStore.Files.getContentUri(MediaStore.VOLUME_EXTERNAL_PRIMARY)
    val uri = fichiers.insert(collection, valeurs) ?: throw IOException("dossier Documents indisponible")
    try {
      val flux = fichiers.openOutputStream(uri) ?: throw IOException("écriture refusée")
      flux.use { it.write(contenu) }
      fichiers.update(uri, ContentValues().apply { put(MediaStore.MediaColumns.IS_PENDING, 0) }, null, null)
    } catch (e: Exception) {
      fichiers.delete(uri, null, null)
      throw e
    }
    return resultat(uri, "Documents/$DOSSIER/$nom")
  }

  private fun resultat(uri: Uri, emplacement: String) = JSObject().apply {
    put("uri", uri.toString())
    put("emplacement", emplacement)
  }

  @Command
  fun partager(invoke: Invoke) {
    try {
      val uri = Uri.parse(invoke.parseArgs(CopieAPartager::class.java).uri)
      val envoi = Intent(Intent.ACTION_SEND).apply {
        type = TYPE_COPIE
        putExtra(Intent.EXTRA_STREAM, uri)
        clipData = ClipData.newRawUri(null, uri)
        addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
      }
      activity.startActivity(Intent.createChooser(envoi, "Envoyer la copie au formateur"))
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject(e.message ?: e.toString())
    }
  }
}
