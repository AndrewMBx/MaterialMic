package io.github.andrewmbx.materialmic.ui

import android.os.Build
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.dynamicLightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.settings.Appearance
import io.github.andrewmbx.materialmic.settings.AppearanceState

/** The colors on offer: the logo's purple first, then one for each stretch of the color wheel, and a gray. */
private val PRESETS: List<Int> by lazy {
    listOf(AppearanceState.DEFAULT_ACCENT) +
        listOf(255f, 195f, 145f, 95f, 55f, 25f, 350f).map { accentOf(0.6f, 0.15f, it) } +
        0xFF808080.toInt()
}

/** The page of the appearance settings: theme, color and plain surfaces. */
@Composable
internal fun AppearanceOptions(state: AppearanceState) {
    OptionGroup(title = stringResource(R.string.theme_title)) {
        item { shape ->
            OptionExtra(shape) {
                val labels = listOf(R.string.theme_auto, R.string.theme_light, R.string.theme_dark)
                SingleChoiceSegmentedButtonRow(modifier = Modifier.fillMaxWidth()) {
                    labels.forEachIndexed { index, label ->
                        SegmentedButton(
                            selected = state.theme == index,
                            onClick = { Appearance.update { it.copy(theme = index) } },
                            shape = SegmentedButtonDefaults.itemShape(index, labels.size),
                            label = { Text(stringResource(label), maxLines = 1) },
                        )
                    }
                }
            }
        }
    }

    OptionGroup(title = stringResource(R.string.color_title)) {
        item { shape ->
            OptionExtra(shape) {
                val context = LocalContext.current
                val system = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
                val swatches = buildList {
                    if (system) add(AppearanceState.SYSTEM)
                    addAll(PRESETS)
                }
                val rows = swatches.chunked(5)
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    rows.forEach { row ->
                        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                            row.forEach { accent ->
                                val color = if (accent == AppearanceState.SYSTEM) {
                                    if (system) dynamicLightColorScheme(context).primary else Color.Gray
                                } else {
                                    Color(accent)
                                }
                                Swatch(
                                    color = color,
                                    selected = state.accent == accent,
                                    system = accent == AppearanceState.SYSTEM,
                                    description = if (accent == AppearanceState.SYSTEM) {
                                        stringResource(R.string.color_system)
                                    } else {
                                        stringResource(R.string.color_title)
                                    },
                                    onClick = { Appearance.update { it.copy(accent = accent) } },
                                )
                            }
                            // Keeps the last row's swatches the same size as the others.
                            repeat(5 - row.size) { Spacer(Modifier.size(52.dp)) }
                        }
                    }
                    if (system && state.accent == AppearanceState.SYSTEM) {
                        Text(
                            text = stringResource(R.string.color_system_hint),
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
        item { shape ->
            OptionExtra(shape) {
                val hue = if (state.accent == AppearanceState.SYSTEM) 293f else hueChroma(state.accent).first
                Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text(text = stringResource(R.string.color_hue), style = MaterialTheme.typography.titleMedium)
                    val rainbow = remember { List(13) { oklch(0.65f, 0.15f, it * 30f) } }
                    Box(modifier = Modifier.fillMaxWidth().height(40.dp), contentAlignment = Alignment.Center) {
                        Box(
                            Modifier
                                .fillMaxWidth()
                                .padding(horizontal = 6.dp)
                                .height(16.dp)
                                .clip(CircleShape)
                                .background(Brush.horizontalGradient(rainbow)),
                        )
                        Slider(
                            value = hue,
                            onValueChange = { value: Float ->
                                Appearance.update { it.copy(accent = accentOf(0.6f, 0.15f, value)) }
                            },
                            valueRange = 0f..360f,
                            colors = SliderDefaults.colors(
                                activeTrackColor = Color.Transparent,
                                inactiveTrackColor = Color.Transparent,
                            ),
                        )
                    }
                }
            }
        }
    }

    OptionGroup {
        item { shape ->
            SwitchOption(
                shape = shape,
                icon = R.drawable.ic_tune,
                title = stringResource(R.string.plain_title),
                subtitle = stringResource(R.string.plain_desc),
                checked = state.plain,
                onCheckedChange = { value -> Appearance.update { it.copy(plain = value) } },
            )
        }
    }
}

/** A color to pick: a sun while idle, and the logo's cookie with a check once chosen. */
@Composable
private fun Swatch(color: Color, selected: Boolean, system: Boolean, description: String, onClick: () -> Unit) {
    val morph by animateFloatAsState(
        targetValue = if (selected) 0f else 1f,
        animationSpec = spring(dampingRatio = 0.6f, stiffness = Spring.StiffnessLow),
        label = "swatchShape",
    )
    val ink = if (color.luminance() > 0.5f) Color.Black else Color.White
    Box(
        modifier = Modifier
            .size(52.dp)
            .clip(LogoShape(morph))
            .background(color)
            .semantics { contentDescription = description }
            .clickable(role = Role.RadioButton, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        when {
            selected -> Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = ink, modifier = Modifier.size(24.dp))
            system -> Icon(painterResource(R.drawable.ic_palette), contentDescription = null, tint = ink, modifier = Modifier.size(22.dp))
        }
    }
}
