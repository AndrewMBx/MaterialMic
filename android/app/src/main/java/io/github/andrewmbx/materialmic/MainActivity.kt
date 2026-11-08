package io.github.andrewmbx.materialmic

import android.os.Bundle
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

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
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
