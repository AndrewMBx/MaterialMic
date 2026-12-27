package io.github.andrewmbx.materialmic.ui

import android.content.Context
import android.os.Build
import androidx.compose.ui.graphics.toArgb
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MaterialExpressiveTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.dynamicDarkColorScheme
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import io.github.andrewmbx.materialmic.settings.Appearance
import io.github.andrewmbx.materialmic.settings.AppearanceState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/** Whether the app is dark: the person's choice, or the phone's when they let it decide. */
@Composable
fun appIsDark(): Boolean {
    val appearance by Appearance.state.collectAsState()
    return when (appearance.theme) {
        1 -> false
        2 -> true
        else -> isSystemInDarkTheme()
    }
}

/**
 * Material 3 Expressive theme. The colors are made from the accent the person chose (the logo's
 * purple at first), or, if they pick "system", from the phone's own colors (Android 12+).
 */
@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun MaterialMicTheme(
    content: @Composable () -> Unit,
) {
    val context = LocalContext.current
    val appearance by Appearance.state.collectAsState()
    val darkTheme = appIsDark()
    val system = appearance.accent == AppearanceState.SYSTEM && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    val colorScheme = if (system && appearance.scheme == 0) {
        if (darkTheme) dynamicDarkColorScheme(context) else dynamicLightColorScheme(context)
    } else {
        accentScheme(accentSeed(context, appearance), darkTheme, appearance.plain, appearance.scheme)
    }
    MaterialExpressiveTheme(
        colorScheme = colorScheme,
        motionScheme = MotionScheme.expressive(),
        shapes = Shapes(
            extraSmall = RoundedCornerShape(10.dp),
            small = RoundedCornerShape(14.dp),
            medium = RoundedCornerShape(22.dp),
            large = RoundedCornerShape(30.dp),
            extraLarge = RoundedCornerShape(40.dp),
        ),
        content = content,
    )
}

/** The color the styles start from: the chosen one, or the phone's own. */
internal fun accentSeed(context: Context, appearance: AppearanceState): Int = when {
    appearance.accent != AppearanceState.SYSTEM -> appearance.accent
    Build.VERSION.SDK_INT >= Build.VERSION_CODES.S -> dynamicLightColorScheme(context).primary.toArgb()
    else -> AppearanceState.DEFAULT_ACCENT
}
