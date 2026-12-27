package io.github.andrewmbx.materialmic.ui

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.AllSet
import io.github.andrewmbx.materialmic.audio.BandKind
import io.github.andrewmbx.materialmic.audio.COMP_READY
import io.github.andrewmbx.materialmic.audio.CompSet
import io.github.andrewmbx.materialmic.audio.EQ_READY
import io.github.andrewmbx.materialmic.audio.EqBand
import io.github.andrewmbx.materialmic.audio.FxLink
import io.github.andrewmbx.materialmic.audio.FxPart
import io.github.andrewmbx.materialmic.audio.GATE_READY
import io.github.andrewmbx.materialmic.audio.GateSet
import io.github.andrewmbx.materialmic.audio.MAX_BANDS
import io.github.andrewmbx.materialmic.audio.PcFx
import io.github.andrewmbx.materialmic.audio.PcFxState
import io.github.andrewmbx.materialmic.audio.responseDb
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.ln
import kotlin.math.roundToInt

internal const val PAGE_EQ = 0
internal const val PAGE_GATE = 1
internal const val PAGE_COMP = 2
internal const val PAGE_ALL = 3

private const val MAX_SAVED = 8
private const val MAX_NAME = 32

internal fun percent(v: Float) = "${(v * 100).roundToInt()}%"

internal fun decibels(v: Float) = if (abs(v) < 0.05f) "0" else "%+.1f".format(v)

/** One of the advanced pages of the Audio tab. */
@Composable
internal fun AudioPage(page: Int, back: () -> Unit) {
    val s by PcFx.state.collectAsStateWithLifecycle()
    val title = when (page) {
        PAGE_EQ -> R.string.audio_eq
        PAGE_GATE -> R.string.fx_gate
        PAGE_COMP -> R.string.fx_comp
        else -> R.string.audio_saved
    }
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = back) { Icon(painterResource(R.drawable.ic_back), stringResource(R.string.action_back)) }
        PageTitle(stringResource(title))
    }
    when (page) {
        PAGE_EQ -> EqPage(s)
        PAGE_GATE -> GatePage(s)
        PAGE_COMP -> CompPage(s)
        else -> Presets(FxPart.All)
    }
}

// ----- ready-made and saved settings ------------------------------------------------------------

private fun near(a: Float, b: Float) = abs(a - b) < 0.05f

private fun same(a: List<EqBand>, b: List<EqBand>) = a.size == b.size && a.zip(b).all { (x, y) ->
    x.kind == y.kind && x.on == y.on && near(x.hz, y.hz) && near(x.gain, y.gain) && near(x.q, y.q)
}

private fun same(a: GateSet, b: GateSet) = a.auto == b.auto && near(a.db, b.db) && near(a.margin, b.margin) &&
    near(a.attack, b.attack) && near(a.hold, b.hold) && near(a.release, b.release) && near(a.range, b.range)

private fun same(a: CompSet, b: CompSet) = near(a.threshold, b.threshold) && near(a.ratio, b.ratio) &&
    near(a.attack, b.attack) && near(a.release, b.release) && (a.makeup == null) == (b.makeup == null) &&
    near(a.makeup ?: 0f, b.makeup ?: 0f)

private fun same(set: AllSet, s: PcFxState) = s.hp == set.hp && near(s.hpHz, set.hpHz) && s.eqOn == set.eqOn &&
    s.bands != null && same(s.bands, set.bands) && s.gate == set.gate && same(s.gateSet, set.gateSet) &&
    s.comp == set.comp && same(s.compSet, set.compSet) && (set.strength == null || near(s.strength, set.strength))

private class Preset(val name: String, val chosen: Boolean, val apply: () -> Unit)

/** The button with the ready-made and saved settings of a part, and saving the current one. */
@Composable
private fun Presets(part: FxPart) {
    val s by PcFx.state.collectAsStateWithLifecycle()
    val sets by PcFx.savedSets.collectAsStateWithLifecycle()
    val link by PcFx.link.collectAsStateWithLifecycle()
    val ready = when (part) {
        FxPart.Eq -> listOf(R.string.ready_flat, R.string.voice_clear, R.string.ready_presence, R.string.voice_call)
        FxPart.Gate -> listOf(R.string.ready_soft, R.string.ready_normal, R.string.ready_strong)
        FxPart.Comp -> listOf(R.string.ready_light, R.string.ready_voice, R.string.ready_strong)
        FxPart.All -> emptyList()
    }.map { stringResource(it) }.mapIndexed { i, name ->
        when (part) {
            FxPart.Eq -> Preset(name, s.eqOn && s.bands != null && same(s.bands!!, EQ_READY[i])) {
                PcFx.replace { it.copy(eqOn = true, bands = EQ_READY[i]) }
            }
            FxPart.Gate -> Preset(name, s.gate && same(s.gateSet, GATE_READY[i])) {
                PcFx.replace { it.copy(gate = true, gateSet = GATE_READY[i]) }
            }
            else -> Preset(name, s.comp && same(s.compSet, COMP_READY[i])) {
                PcFx.replace { it.copy(comp = true, compSet = COMP_READY[i]) }
            }
        }
    }
    val mine = when (part) {
        FxPart.Eq -> sets.eq.map { n ->
            Preset(n.name, s.eqOn && s.bands != null && same(s.bands!!, n.set)) { PcFx.replace { it.copy(eqOn = true, bands = n.set) } }
        }
        FxPart.Gate -> sets.gate.map { n ->
            Preset(n.name, s.gate && same(s.gateSet, n.set)) { PcFx.replace { it.copy(gate = true, gateSet = n.set) } }
        }
        FxPart.Comp -> sets.comp.map { n ->
            Preset(n.name, s.comp && same(s.compSet, n.set)) { PcFx.replace { it.copy(comp = true, compSet = n.set) } }
        }
        FxPart.All -> sets.all.map { n ->
            val set = n.set
            Preset(n.name, same(set, s)) {
                PcFx.replace {
                    it.copy(
                        strength = set.strength ?: it.strength, hp = set.hp, hpHz = set.hpHz, eqOn = set.eqOn,
                        bands = set.bands, gate = set.gate, gateSet = set.gateSet, comp = set.comp, compSet = set.compSet,
                    )
                }
            }
        }
    }

    var open by remember { mutableStateOf(false) }
    var editing by remember { mutableStateOf<Int?>(null) }
    val scheme = MaterialTheme.colorScheme
    val connected = link == FxLink.Ready
    Column {
        FilledTonalButton(onClick = { Haptics.tick(0.7f); open = true }, modifier = Modifier.fillMaxWidth()) {
            val chosen = (mine + ready).firstOrNull { it.chosen }
            Text(chosen?.name ?: stringResource(R.string.presets), modifier = Modifier.padding(end = 8.dp))
            Icon(painterResource(R.drawable.ic_expand), contentDescription = null)
        }
        DropdownMenu(
            expanded = open,
            onDismissRequest = { open = false },
            shape = RoundedCornerShape(28.dp),
            containerColor = scheme.surfaceContainerHigh,
            tonalElevation = 3.dp,
            shadowElevation = 8.dp,
            offset = DpOffset(0.dp, 8.dp),
        ) {
            @Composable
            fun item(preset: Preset, savedIndex: Int?) {
                DropdownMenuItem(
                    text = { Text(preset.name, fontWeight = if (preset.chosen) FontWeight.SemiBold else FontWeight.Normal) },
                    leadingIcon = if (preset.chosen) {
                        { Icon(painterResource(R.drawable.ic_check), contentDescription = null) }
                    } else {
                        null
                    },
                    trailingIcon = if (savedIndex != null && connected) {
                        {
                            IconButton(onClick = { open = false; editing = savedIndex }) {
                                Icon(painterResource(R.drawable.ic_edit), stringResource(R.string.preset_edit))
                            }
                        }
                    } else {
                        null
                    },
                    colors = MenuDefaults.itemColors(textColor = if (preset.chosen) scheme.onSecondaryContainer else scheme.onSurface),
                    modifier = Modifier
                        .padding(horizontal = 8.dp, vertical = 2.dp)
                        .clip(RoundedCornerShape(20.dp))
                        .background(if (preset.chosen) scheme.secondaryContainer else Color.Transparent),
                    onClick = {
                        open = false
                        Haptics.click(0.6f)
                        preset.apply()
                    },
                )
            }
            ready.forEach { item(it, null) }
            if (ready.isNotEmpty() && mine.isNotEmpty()) HorizontalDivider(Modifier.padding(horizontal = 16.dp, vertical = 4.dp))
            mine.forEachIndexed { i, preset -> item(preset, i) }
            DropdownMenuItem(
                text = { Text(stringResource(if (connected) R.string.preset_save else R.string.preset_save_offline)) },
                leadingIcon = { Icon(painterResource(R.drawable.ic_add), contentDescription = null) },
                enabled = connected && mine.size < MAX_SAVED,
                modifier = Modifier.padding(horizontal = 8.dp, vertical = 2.dp).clip(RoundedCornerShape(20.dp)),
                onClick = {
                    open = false
                    Haptics.click(0.6f)
                    PcFx.savedSet("save", part)
                },
            )
        }
    }

    val index = editing
    if (index != null && index < mine.size) {
        var name by remember(index) { mutableStateOf(mine[index].name) }
        AlertDialog(
            onDismissRequest = { editing = null },
            title = { Text(stringResource(R.string.preset_edit)) },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(value = name, onValueChange = { name = it.take(MAX_NAME) }, singleLine = true)
                    TextButton(onClick = { PcFx.savedSet("update", part, index); editing = null }) {
                        Text(stringResource(R.string.preset_replace))
                    }
                    TextButton(onClick = { PcFx.savedSet("delete", part, index); editing = null }) {
                        Text(stringResource(R.string.preset_delete))
                    }
                }
            },
            confirmButton = {
                TextButton(onClick = { PcFx.savedSet("rename", part, index, name); editing = null }) {
                    Text(stringResource(R.string.preset_rename))
                }
            },
            dismissButton = { TextButton(onClick = { editing = null }) { Text(stringResource(R.string.preset_close)) } },
        )
    }
}

// ----- the equalizer ------------------------------------------------------------------------------

private const val LOW_HZ = 20f
private const val HIGH_HZ = 20_000f
private const val RANGE_DB = 18f

/** Where a frequency sits across the graph (0 to 1), by octaves. */
private fun across(hz: Float) = ln(hz / LOW_HZ) / ln(HIGH_HZ / LOW_HZ)

private fun hzAt(x: Float) = LOW_HZ * exp(x.coerceIn(0f, 1f) * ln(HIGH_HZ / LOW_HZ))

private fun hertz(hz: Float) = if (hz < 1000f) "${hz.roundToInt()} Hz" else "%.1f kHz".format(hz / 1000f)

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun EqPage(s: PcFxState) {
    OptionGroup {
        item { shape ->
            SwitchOption(
                shape = shape,
                icon = R.drawable.ic_tune,
                title = stringResource(R.string.audio_eq),
                subtitle = null,
                checked = s.eqOn,
                onCheckedChange = { PcFx.set("eq_on", it) },
            )
        }
    }
    Presets(FxPart.Eq)
    val bands = s.bands
    if (bands == null) {
        OptionGroup {
            item { shape ->
                ActionOption(
                    shape = shape,
                    icon = R.drawable.ic_tune,
                    title = stringResource(R.string.eq_custom),
                    subtitle = stringResource(R.string.eq_custom_desc),
                    onClick = { PcFx.useSimpleEq() },
                )
            }
        }
        return
    }
    var picked by remember { mutableIntStateOf(0) }
    val index = picked.coerceIn(0, (bands.size - 1).coerceAtLeast(0))
    EqGraph(bands, index) { picked = it }

    val kinds = listOf(
        R.string.band_bell, R.string.band_low_shelf, R.string.band_high_shelf,
        R.string.band_high_pass, R.string.band_low_pass, R.string.band_notch,
    ).map { stringResource(it) }
    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        bands.forEachIndexed { i, b ->
            FilterChip(selected = i == index, onClick = { Haptics.tick(0.7f); picked = i }, label = { Text("${i + 1} · ${hertz(b.hz)}") })
        }
        if (bands.size < MAX_BANDS) {
            FilterChip(
                selected = false,
                onClick = {
                    Haptics.click(0.6f)
                    picked = bands.size
                    PcFx.replace { it.copy(eqOn = true, bands = bands + EqBand(BandKind.Bell, 1000f)) }
                },
                label = { Text(stringResource(R.string.band_add)) },
            )
        }
    }

    val band = bands.getOrNull(index) ?: return
    OptionGroup {
        item { shape ->
            OptionExtra(shape) {
                Column {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(stringResource(R.string.band_title, index + 1), style = MaterialTheme.typography.titleMedium, modifier = Modifier.weight(1f))
                        CheckSwitch(checked = band.on, onCheckedChange = { PcFx.setBand(index, band.copy(on = it)) })
                        IconButton(onClick = {
                            Haptics.click(0.6f)
                            picked = (index - 1).coerceAtLeast(0)
                            PcFx.replace { it.copy(bands = bands.filterIndexed { i, _ -> i != index }) }
                        }) { Icon(painterResource(R.drawable.ic_delete), stringResource(R.string.preset_delete)) }
                    }
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        BandKind.entries.forEach { kind ->
                            FilterChip(
                                selected = band.kind == kind,
                                onClick = { Haptics.tick(0.7f); PcFx.setBand(index, band.copy(kind = kind)) },
                                label = { Text(kinds[kind.ordinal]) },
                            )
                        }
                    }
                }
            }
        }
        item { shape ->
            SliderOption(
                shape = shape, icon = null, title = stringResource(R.string.band_freq),
                value = across(band.hz), range = 0f..1f, shown = hertz(band.hz),
                onChange = { PcFx.setBand(index, band.copy(hz = hzAt(it))) },
            )
        }
        if (band.kind.hasGain) {
            item { shape ->
                SliderOption(
                    shape = shape, icon = null, title = stringResource(R.string.band_gain),
                    value = band.gain, range = -RANGE_DB..RANGE_DB, shown = "${decibels(band.gain)} dB",
                    onChange = { PcFx.setBand(index, band.copy(gain = it)) },
                )
            }
        }
        item { shape ->
            SliderOption(
                shape = shape, icon = null, title = stringResource(R.string.band_q),
                value = ln(band.q), range = ln(0.1f)..ln(10f), shown = "%.2f".format(band.q),
                onChange = { PcFx.setBand(index, band.copy(q = exp(it))) },
            )
        }
    }
}

/** The curve of all the bands, with a dot for each one that can be dragged. */
@Composable
private fun EqGraph(bands: List<EqBand>, picked: Int, onPick: (Int) -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val now by rememberUpdatedState(bands)
    val chosen by rememberUpdatedState(picked)
    // Only worked out again when a band changes.
    val curve = remember(bands) { FloatArray(121) { responseDb(bands, hzAt(it / 120f)) } }
    Canvas(
        modifier = Modifier
            .fillMaxWidth()
            .height(200.dp)
            .clip(RoundedCornerShape(24.dp))
            .background(scheme.surfaceContainerHigh)
            .pointerInput(Unit) {
                val reach = 36.dp.toPx()
                awaitEachGesture {
                    val down = awaitFirstDown()
                    fun dot(b: EqBand) = Offset(
                        across(b.hz) * size.width,
                        (0.5f - (if (b.kind.hasGain) b.gain else 0f) / (2.2f * RANGE_DB)) * size.height,
                    )
                    // The picked one first: of two dots in the same place it is the one seen on top.
                    val order = listOf(chosen).filter { it in now.indices } + now.indices
                    val i = order.minByOrNull { (dot(now[it]) - down.position).getDistance() } ?: return@awaitEachGesture
                    // Away from every dot the finger scrolls the page as usual.
                    if ((dot(now[i]) - down.position).getDistance() > reach) return@awaitEachGesture
                    down.consume()
                    Haptics.tick(0.7f)
                    onPick(i)
                    var at = dot(now[i])
                    while (true) {
                        val change = awaitPointerEvent().changes.firstOrNull { it.id == down.id } ?: break
                        if (!change.pressed) break
                        at += change.positionChange()
                        change.consume()
                        val b = now.getOrNull(i) ?: break
                        val gain = ((0.5f - at.y / size.height) * 2.2f * RANGE_DB).coerceIn(-RANGE_DB, RANGE_DB)
                        PcFx.setBand(i, b.copy(hz = hzAt(at.x / size.width), gain = if (b.kind.hasGain) gain else b.gain))
                    }
                }
            },
    ) {
        fun y(db: Float) = (0.5f - db / (2.2f * RANGE_DB)) * size.height
        for (db in listOf(-12f, 0f, 12f)) {
            drawLine(scheme.outlineVariant, Offset(0f, y(db)), Offset(size.width, y(db)), strokeWidth = if (db == 0f) 2.dp.toPx() else 1.dp.toPx())
        }
        for (hz in listOf(100f, 1000f, 10_000f)) {
            val x = across(hz) * size.width
            drawLine(scheme.outlineVariant, Offset(x, 0f), Offset(x, size.height), strokeWidth = 1.dp.toPx())
        }
        val path = Path()
        curve.forEachIndexed { i, db ->
            val x = i / 120f * size.width
            val at = y(db.coerceIn(-RANGE_DB * 1.1f, RANGE_DB * 1.1f))
            if (i == 0) path.moveTo(x, at) else path.lineTo(x, at)
        }
        drawPath(path, scheme.primary, style = Stroke(width = 3.dp.toPx()))
        bands.forEachIndexed { i, b ->
            val at = Offset(across(b.hz) * size.width, y(if (b.kind.hasGain) b.gain else 0f))
            drawCircle(if (b.on) scheme.primary else scheme.outline, radius = (if (i == picked) 11.dp else 7.dp).toPx(), center = at)
            if (i == picked) drawCircle(scheme.onPrimary, radius = 4.dp.toPx(), center = at)
        }
    }
}

// ----- the gate and the compressor ----------------------------------------------------------------

private class Knob(val key: String, val title: Int, val value: Float, val range: ClosedFloatingPointRange<Float>, val unit: String)

@Composable
private fun GatePage(s: PcFxState) {
    val g = s.gateSet
    OptionGroup {
        item { shape ->
            SwitchOption(shape = shape, icon = R.drawable.ic_volume, title = stringResource(R.string.fx_gate), subtitle = null, checked = s.gate, onCheckedChange = { PcFx.set("gate", it) })
        }
        item { shape ->
            SwitchOption(shape = shape, icon = R.drawable.ic_noise, title = stringResource(R.string.gate_auto), subtitle = stringResource(R.string.gate_auto_desc), checked = g.auto, onCheckedChange = { PcFx.set("gate_auto", it) })
        }
    }
    Presets(FxPart.Gate)
    val level = if (g.auto) {
        Knob("gate_margin", R.string.gate_margin, g.margin, 3f..24f, "dB")
    } else {
        Knob("gate_db", R.string.gate_level, g.db, -80f..-10f, "dB")
    }
    val list = listOf(
        level,
        Knob("gate_attack", R.string.fx_attack, g.attack, 0.5f..50f, "ms"),
        Knob("gate_hold", R.string.gate_hold, g.hold, 0f..1000f, "ms"),
        Knob("gate_release", R.string.fx_release, g.release, 10f..1000f, "ms"),
        Knob("gate_range", R.string.gate_range, g.range, -80f..-6f, "dB"),
    )
    val titles = list.map { stringResource(it.title) }
    OptionGroup {
        list.forEachIndexed { i, k -> item { shape -> KnobSlider(shape, titles[i], k) } }
    }
}

@Composable
private fun CompPage(s: PcFxState) {
    val c = s.compSet
    OptionGroup {
        item { shape ->
            SwitchOption(shape = shape, icon = R.drawable.ic_gain, title = stringResource(R.string.fx_comp), subtitle = null, checked = s.comp, onCheckedChange = { PcFx.set("comp", it) })
        }
    }
    Presets(FxPart.Comp)
    val list = listOf(
        Knob("comp_threshold", R.string.comp_threshold, c.threshold, -50f..-3f, "dB"),
        Knob("comp_ratio", R.string.comp_ratio, c.ratio, 1f..20f, ":1"),
        Knob("comp_attack", R.string.fx_attack, c.attack, 0.5f..100f, "ms"),
        Knob("comp_release", R.string.fx_release, c.release, 10f..1000f, "ms"),
    )
    val titles = list.map { stringResource(it.title) }
    OptionGroup {
        list.forEachIndexed { i, k -> item { shape -> KnobSlider(shape, titles[i], k) } }
    }
    val makeup = c.makeup
    val auto = stringResource(R.string.comp_makeup_auto)
    val title = stringResource(R.string.comp_makeup)
    OptionGroup {
        item { shape ->
            SwitchOption(
                shape = shape, icon = R.drawable.ic_volume, title = auto, subtitle = null, checked = makeup == null,
                onCheckedChange = { PcFx.set("comp_makeup", if (it) null else 6f) },
            )
        }
        if (makeup != null) {
            item { shape -> KnobSlider(shape, title, Knob("comp_makeup", R.string.comp_makeup, makeup, 0f..24f, "dB")) }
        }
    }
}

@Composable
private fun KnobSlider(shape: androidx.compose.ui.graphics.Shape, title: String, k: Knob) {
    SliderOption(
        shape = shape, icon = null, title = title, value = k.value, range = k.range,
        shown = if (k.unit == ":1") "%.1f:1".format(k.value) else "${k.value.roundToInt()} ${k.unit}",
        onChange = { PcFx.set(k.key, it) },
    )
}
