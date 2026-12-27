package io.github.andrewmbx.materialmic.ui

import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.animation.core.animateDpAsState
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
                PillChoice(
                    labels = listOf(R.string.theme_auto, R.string.theme_light, R.string.theme_dark).map { stringResource(it) },
                    selected = state.theme,
                    onSelect = { index -> Appearance.update { it.copy(theme = index) } },
                )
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
        item { shape ->
            OptionExtra(shape) { StyleRow(state) }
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

/** What the picker holds while it is used: hue, saturation and brightness, and the color they made. */
private class Hsv(var h: Float, var s: Float, var v: Float, var made: Int) {
    fun color(): Int = android.graphics.Color.HSVToColor(floatArrayOf(h.coerceIn(0f, 360f), s.coerceIn(0f, 1f), v.coerceIn(0f, 1f)))
}

/**
 * Any color: a pad for saturation (across) and brightness (up), and a strip under it for the hue.
 * The three numbers are kept here while they are dragged (a color saved with 8 bits per channel
 * cannot tell them apart near black or gray, so reading them back made the handles jump); they are
 * read again from the saved accent only when something else changed it, like a swatch.
 */
@Composable
private fun ColorPicker(state: AppearanceState) {
    val shown = if (state.accent == AppearanceState.SYSTEM) AppearanceState.DEFAULT_ACCENT else state.accent
    val hsv = remember {
        val v = FloatArray(3)
        android.graphics.Color.colorToHSV(shown, v)
        Hsv(v[0], v[1], v[2], shown)
    }
    // Redrawn when it changes; the numbers themselves are not state.
    var version by remember { mutableIntStateOf(0) }
    if (shown != hsv.made) {
        // Changed from outside: keep the hue when the new color has none (gray, black).
        val v = FloatArray(3)
        android.graphics.Color.colorToHSV(shown, v)
        if (v[1] >= 0.05f && v[2] >= 0.1f) hsv.h = v[0]
        hsv.s = v[1]
        hsv.v = v[2]
        hsv.made = shown
    }
    // Read here (and in the drawing below) so a change redraws the handles.
    @Suppress("UNUSED_VARIABLE") val seen = version

    fun commit(h: Float = hsv.h, s: Float = hsv.s, v: Float = hsv.v) {
        hsv.h = h.coerceIn(0f, 360f)
        hsv.s = s.coerceIn(0f, 1f)
        hsv.v = v.coerceIn(0f, 1f)
        hsv.made = hsv.color()
        version++
        Appearance.update { it.copy(accent = hsv.made) }
    }

    Column(verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text(text = stringResource(R.string.color_shade), style = MaterialTheme.typography.titleMedium)

        val padShape = RoundedCornerShape(20.dp)
        val pure = Color(android.graphics.Color.HSVToColor(floatArrayOf(hsv.h, 1f, 1f)))
        val current = Color(hsv.made)
        val label = stringResource(R.string.color_shade)
        val lastTick = remember { intArrayOf(-1, -1) }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(168.dp)
                .drawWithContent {
                    @Suppress("UNUSED_VARIABLE") val seen = version
                    drawContent()
                    val center = Offset(hsv.s * size.width, (1f - hsv.v) * size.height)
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
                            commit(s = s, v = v)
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
        val hueLabel = stringResource(R.string.color_hue)
        val lastStep = remember { intArrayOf(-1) }
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .height(40.dp)
                .semantics { contentDescription = hueLabel }
                .pointerInput(Unit) {
                    awaitEachGesture {
                        val down = awaitFirstDown()
                        // The handle's center runs between its radius from each end of the strip.
                        val edge = 14.dp.toPx()
                        fun at(x: Float) {
                            val h = ((x - edge) / (size.width - 2f * edge)).coerceIn(0f, 1f) * 360f
                            val step = (h / 12f).roundToInt()
                            if (lastStep[0] != -1 && step != lastStep[0]) Haptics.step(step, 5)
                            lastStep[0] = step
                            commit(h = h)
                        }
                        lastStep[0] = -1
                        at(down.position.x)
                        Haptics.tick(0.5f)
                        drag(down.id) { change ->
                            at(change.position.x)
                            change.consume()
                        }
                    }
                }
                .drawWithContent {
                    @Suppress("UNUSED_VARIABLE") val seen = version
                    val edge = 14.dp.toPx()
                    val trackH = 16.dp.toPx()
                    val top = (size.height - trackH) / 2f
                    drawRoundRect(
                        brush = Brush.horizontalGradient(rainbow, startX = edge, endX = size.width - edge),
                        topLeft = Offset(edge - trackH / 2f, top),
                        size = androidx.compose.ui.geometry.Size(size.width - 2f * edge + trackH, trackH),
                        cornerRadius = androidx.compose.ui.geometry.CornerRadius(trackH / 2f),
                    )
                    // Under the handle the hue is shown as it is, bright, whatever the brightness chosen.
                    val x = edge + hsv.h / 360f * (size.width - 2f * edge)
                    val c = Offset(x, size.height / 2f)
                    drawCircle(Color.Black.copy(alpha = 0.25f), 15.dp.toPx(), c)
                    drawCircle(Color.White, 13.dp.toPx(), c)
                    drawCircle(Color(android.graphics.Color.HSVToColor(floatArrayOf(hsv.h, 0.85f, 0.95f))), 10.dp.toPx(), c)
                },
        )
    }
}

/** The styles of color as small tiles, each painted with what it would make of the chosen color. */
@Composable
private fun StyleRow(state: AppearanceState) {
    val context = LocalContext.current
    val seed = accentSeed(context, state)
    val dark = appIsDark()
    val names = listOf(R.string.style_tonal, R.string.style_vibrant, R.string.style_expressive, R.string.style_neutral, R.string.style_mono)
    Row(
        modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        names.forEachIndexed { index, name ->
            val preview = remember(seed, dark, state.plain, index) { accentScheme(seed, dark, state.plain, index) }
            val chosen = state.scheme == index
            val source = remember { MutableInteractionSource() }
            val scale = pressScale(source)
            val radius by animateDpAsState(if (chosen) 28.dp else 16.dp, label = "styleRadius")
            Column(
                modifier = Modifier
                    .graphicsLayer {
                        scaleX = scale
                        scaleY = scale
                    }
                    .clip(RoundedCornerShape(radius))
                    .background(if (chosen) preview.primaryContainer else preview.surfaceContainerHighest)
                    .clickable(interactionSource = source, indication = LocalIndication.current, role = Role.RadioButton) {
                        if (!chosen) Haptics.click(0.6f)
                        Appearance.update { it.copy(scheme = index) }
                    }
                    .padding(horizontal = 14.dp, vertical = 12.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                    listOf(preview.primary, preview.secondaryContainer, preview.tertiary).forEach {
                        Box(Modifier.size(16.dp).clip(CircleShape).background(it))
                    }
                }
                Text(
                    text = stringResource(name),
                    style = MaterialTheme.typography.labelMedium,
                    color = if (chosen) preview.onPrimaryContainer else preview.onSurface,
                )
            }
        }
    }
}
