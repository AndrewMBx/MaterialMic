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
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import kotlin.math.roundToInt
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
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
            OptionExtra(shape) { ColorPicker(state) }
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
        item { shape ->
            SwitchOption(
                shape = shape,
                icon = R.drawable.ic_vibration,
                title = stringResource(R.string.haptics_title),
                subtitle = stringResource(R.string.haptics_desc),
                checked = state.haptics,
                onCheckedChange = { value -> Appearance.update { it.copy(haptics = value) } },
            )
        }
    }
}

/** A color to pick: the sun in that color; the chosen one has a ring and a check. */
@Composable
private fun Swatch(color: Color, selected: Boolean, system: Boolean, description: String, onClick: () -> Unit) {
    val ink = if (color.luminance() > 0.5f) Color.Black else Color.White
    val ring by animateFloatAsState(if (selected) 1f else 0f, label = "swatchRing")
    Box(
        modifier = Modifier
            .size(52.dp)
            .semantics { contentDescription = description }
            .clickable(role = Role.RadioButton, onClick = onClick)
            .drawBehind {
                if (ring > 0f) {
                    val outline = LogoShapes.path(1f, 0f, size.width / 2f, size.height / 2f, size.minDimension / 2f / LogoShapes.reach * 1.0f)
                    drawPath(outline, color.copy(alpha = ring), style = androidx.compose.ui.graphics.drawscope.Stroke(width = 3.dp.toPx() * ring))
                }
            }
            .padding(5.dp)
            .clip(SunShape)
            .background(color),
        contentAlignment = Alignment.Center,
    ) {
        when {
            selected -> Icon(painterResource(R.drawable.ic_check), contentDescription = null, tint = ink, modifier = Modifier.size(22.dp))
            system -> Icon(painterResource(R.drawable.ic_palette), contentDescription = null, tint = ink, modifier = Modifier.size(20.dp))
        }
    }
}

/**
 * Any color: a pad for saturation (across) and brightness (up), and a strip under it for the hue.
 * What is shown is read from the saved accent, so a swatch moves the marks too.
 */
@Composable
private fun ColorPicker(state: AppearanceState) {
    val hsv = FloatArray(3)
    val shown = if (state.accent == AppearanceState.SYSTEM) AppearanceState.DEFAULT_ACCENT else state.accent
    android.graphics.Color.colorToHSV(shown, hsv)
    // The hue of a gray, or of black, is not in the color: it is kept from the last one chosen.
    var hueKept by remember { mutableFloatStateOf(hsv[0]) }
    val known = hsv[1] >= 0.05f && hsv[2] >= 0.1f
    LaunchedEffect(shown) { if (known) hueKept = hsv[0] }
    val hue = if (known) hsv[0] else hueKept
    val saturation = hsv[1]
    val value = hsv[2]

    fun pick(h: Float, s: Float, v: Float) {
        val color = android.graphics.Color.HSVToColor(floatArrayOf(h.coerceIn(0f, 360f), s.coerceIn(0f, 1f), v.coerceIn(0f, 1f)))
        Appearance.update { it.copy(accent = color) }
    }

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(text = stringResource(R.string.color_shade), style = MaterialTheme.typography.titleMedium)

        val padShape = RoundedCornerShape(20.dp)
        val pure = Color(android.graphics.Color.HSVToColor(floatArrayOf(hue, 1f, 1f)))
        val current = Color(shown)
        val currentHue by rememberUpdatedState(hue)
        val label = stringResource(R.string.color_shade)
        val lastTick = remember { intArrayOf(-1, -1) }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(168.dp)
                .drawWithContent {
                    drawContent()
                    val center = Offset(saturation * size.width, (1f - value) * size.height)
                    val radius = 13.dp.toPx()
                    drawCircle(Color.Black.copy(alpha = 0.25f), radius + 2.dp.toPx(), center)
                    drawCircle(Color.White, radius, center)
                    drawCircle(current, radius - 3.dp.toPx(), center)
                }
                .clip(padShape)
                .background(Brush.horizontalGradient(listOf(Color.White, pure)))
                .background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black)))
                .semantics { contentDescription = label }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        fun at(p: Offset) {
                            val s = (p.x / size.width).coerceIn(0f, 1f)
                            val v = 1f - (p.y / size.height).coerceIn(0f, 1f)
                            // A mark at every tenth of the way across or up.
                            val cx = (s * 10f).roundToInt()
                            val cy = (v * 10f).roundToInt()
                            if (lastTick[0] != -1 && (cx != lastTick[0] || cy != lastTick[1])) {
                                Haptics.step(cx + cy, 5)
                            }
                            lastTick[0] = cx
                            lastTick[1] = cy
                            pick(currentHue, s, v)
                        }
                        lastTick[0] = -1
                        lastTick[1] = -1
                        at(down.position)
                        Haptics.tick(0.5f)
                        drag(down.id) { change ->
                            at(change.position)
                            change.consume()
                        }
                    }
                },
        )

        Text(text = stringResource(R.string.color_hue), style = MaterialTheme.typography.titleMedium)
        val rainbow = remember { List(13) { Color(android.graphics.Color.HSVToColor(floatArrayOf(it * 30f, 0.85f, 0.95f))) } }
        var lastStep by remember { mutableIntStateOf(-1) }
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
                onValueChange = { h: Float ->
                    hueKept = h
                    val step = (h / 12f).roundToInt()
                    if (step != lastStep) {
                        if (lastStep != -1) Haptics.step(step, 5)
                        lastStep = step
                    }
                    // Gray or black have no hue to show: give them a little color so the strip moves them.
                    pick(h, if (saturation < 0.05f) 0.05f else saturation, if (value < 0.1f) 0.1f else value)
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
