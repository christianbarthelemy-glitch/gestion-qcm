package fr.qcm.concepteur

import android.graphics.Color
import android.os.Bundle
import android.view.View
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  /** La présentation « grand écran » sur un téléphone : page large, réduite, à agrandir au doigt. */
  override fun onWebViewCreate(webView: WebView) {
    webView.settings.apply {
      useWideViewPort = true
      loadWithOverviewMode = true
      setSupportZoom(true)
      builtInZoomControls = true
      displayZoomControls = false
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    val barres = SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
    enableEdgeToEdge(barres, barres)
    super.onCreate(savedInstanceState)

    // Le contenu reste entre les barres du système, hors de l'encoche et au-dessus du clavier.
    ViewCompat.setOnApplyWindowInsetsListener(findViewById<View>(android.R.id.content)) { vue, marges ->
      val m = marges.getInsets(
        WindowInsetsCompat.Type.systemBars() or
          WindowInsetsCompat.Type.displayCutout() or
          WindowInsetsCompat.Type.ime()
      )
      vue.setPadding(m.left, m.top, m.right, m.bottom)
      WindowInsetsCompat.CONSUMED
    }
  }
}
