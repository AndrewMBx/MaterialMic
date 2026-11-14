package io.github.andrewmbx.materialmic

import android.content.Intent
import android.os.Bundle
import androidx.lifecycle.ViewModelProvider
import io.github.andrewmbx.materialmic.ui.MicViewModel
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import android.graphics.Color
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.DisposableEffect
import io.github.andrewmbx.materialmic.ui.appIsDark
import io.github.andrewmbx.materialmic.audio.AppForeground
import io.github.andrewmbx.materialmic.ui.HomeScreen
import io.github.andrewmbx.materialmic.ui.MaterialMicTheme

class MainActivity : ComponentActivity() {
    override fun onStart() {
        super.onStart()
        AppForeground.visible = true
    }

    override fun onStop() {
        AppForeground.visible = false
        super.onStop()
    }

    /** A scanned PC code arrives as a link: it pairs, once. */
    private fun pairFromLink(intent: Intent?) {
        if (intent?.action != Intent.ACTION_VIEW) return
        val data = intent.data ?: return
        // The offer is after the "#" of the web address, or in the path of the app-only link.
        val link = if (data.scheme == "https") "https://${data.host}/p#${data.fragment.orEmpty()}" else data.toString()
        ViewModelProvider(this)[MicViewModel::class.java].pairWithLink(link)
        // A link is used once, also when the screen is turned and the activity is created again.
        intent.data = null
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        pairFromLink(intent)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) pairFromLink(intent)
        setContent {
            // The status and navigation bars follow the app's own theme, not only the phone's.
            val dark = appIsDark()
            DisposableEffect(dark) {
                enableEdgeToEdge(
                    statusBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { dark },
                    navigationBarStyle = SystemBarStyle.auto(Color.TRANSPARENT, Color.TRANSPARENT) { dark },
                )
                onDispose {}
            }
            MaterialMicTheme {
                HomeScreen()
            }
        }
    }
}
