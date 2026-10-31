package io.github.andrewmbx.materialmic

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import io.github.andrewmbx.materialmic.ui.HomeScreen
import io.github.andrewmbx.materialmic.ui.MaterialMicTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent {
            MaterialMicTheme {
                HomeScreen()
            }
        }
    }
}
