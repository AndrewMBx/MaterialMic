package io.github.andrewmbx.materialmic.ui

import androidx.annotation.DrawableRes
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.FxLink
import io.github.andrewmbx.materialmic.audio.PcFx
import kotlin.math.roundToInt

/**
 * Audio: the treatment of this microphone's voice. The settings live on the phone and are always here,
 * connected or not; the PC only does the treatment, with what the phone hands it when they connect.
 */
@Composable
internal fun AudioTab() {
    var page by rememberSaveable { mutableStateOf(-1) }
    DepthPages(target = page, isDeep = { it >= 0 }, root = -1, onBack = { page = -1 }) { shown ->
        Column(modifier = Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            if (shown < 0) AudioMain { page = it } else AudioPage(shown) { page = -1 }
        }
    }
}

@Composable
private fun AudioMain(open: (Int) -> Unit) {
    val s by PcFx.state.collectAsStateWithLifecycle()
    val link by PcFx.link.collectAsStateWithLifecycle()
    PageTitle(stringResource(R.string.tab_audio))

    OptionGroup {
        item { shape ->
            SwitchOption(
                shape = shape,
                icon = R.drawable.ic_tune,
                title = stringResource(R.string.audio_title),
                subtitle = stringResource(R.string.audio_desc),
                checked = s.on,
                onCheckedChange = { PcFx.set("on", it) },
            )
        }
    }

    val voices = listOf(R.string.voice_clear, R.string.voice_podcast, R.string.voice_call, R.string.voice_noisy)
    OptionGroup(title = stringResource(R.string.audio_voices)) {
        voices.forEachIndexed { i, name ->
            item { shape ->
                ChoiceOption(
                    shape = shape,
                    icon = R.drawable.ic_mic,
                    title = stringResource(name),
                    selected = s.voice == i,
                    // The chosen one, tapped again, is taken back.
                    onClick = { PcFx.voice(if (s.voice == i) -1 else i) },
                )
            }
        }
    }

    OptionGroup(title = stringResource(R.string.audio_effects)) {
        item { shape ->
            SliderOption(
                shape = shape,
                icon = R.drawable.ic_noise,
                title = stringResource(R.string.fx_strength),
                value = s.strength,
                range = 0f..1f,
                shown = percent(s.strength),
                onChange = { PcFx.set("strength", it) },
            )
        }
        item { shape ->
            SliderOption(
                shape = shape,
                icon = R.drawable.ic_vibration,
                title = stringResource(R.string.fx_highpass),
                value = s.hpHz,
                range = 40f..300f,
                shown = "${s.hpHz.roundToInt()} Hz",
                switch = s.hp,
                onSwitch = { PcFx.set("hp", it) },
                onChange = { PcFx.set("hp_hz", it) },
            )
        }
        item { shape ->
            // With the automatic gate the level follows the room: what is set is the margin above it.
            val auto = s.gateSet.auto
            SliderOption(
                shape = shape,
                icon = R.drawable.ic_volume,
                title = stringResource(R.string.fx_gate),
                value = if (auto) s.gateSet.margin else s.gateSet.db,
                range = if (auto) 3f..24f else -80f..-10f,
                shown = if (auto) "Auto +${s.gateSet.margin.roundToInt()} dB" else "${s.gateSet.db.roundToInt()} dB",
                switch = s.gate,
                onSwitch = { PcFx.set("gate", it) },
                onChange = { PcFx.set(if (auto) "gate_margin" else "gate_db", it) },
            )
        }
        item { shape ->
            SliderOption(
                shape = shape,
                icon = R.drawable.ic_gain,
                title = stringResource(R.string.fx_comp),
                value = s.compSet.amount,
                range = 0f..1f,
                shown = percent(s.compSet.amount),
                switch = s.comp,
                onSwitch = { PcFx.set("comp", it) },
                onChange = { PcFx.set("comp_amt", it) },
            )
        }
    }

    val gains = s.eq
    val names = listOf(R.string.eq_bass, R.string.eq_body, R.string.eq_voice, R.string.eq_presence, R.string.eq_bright)
    OptionGroup(title = stringResource(R.string.audio_eq)) {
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
        if (gains == null) {
            // Bands of its own: they stay as they are until the person goes back to five.
            item { shape ->
                ActionOption(
                    shape = shape,
                    icon = R.drawable.ic_tune,
                    title = stringResource(R.string.eq_custom),
                    subtitle = stringResource(R.string.eq_custom_desc),
                    onClick = { PcFx.useSimpleEq() },
                )
            }
        } else {
            names.forEachIndexed { i, name ->
                item { shape ->
                    SliderOption(
                        shape = shape,
                        icon = null,
                        title = stringResource(name),
                        value = gains[i],
                        range = -12f..12f,
                        shown = decibels(gains[i]),
                        onChange = { PcFx.set("eq", it, i) },
                    )
                }
            }
        }
    }

    OptionGroup(title = stringResource(R.string.section_advanced)) {
        if (link == FxLink.OldPc) {
            item { shape -> OptionExtra(shape) { Text(stringResource(R.string.audio_old_pc)) } }
        } else {
            val pages = listOf(
                Triple(PAGE_EQ, R.drawable.ic_tune, R.string.audio_eq),
                Triple(PAGE_GATE, R.drawable.ic_volume, R.string.fx_gate),
                Triple(PAGE_COMP, R.drawable.ic_gain, R.string.fx_comp),
                Triple(PAGE_ALL, R.drawable.ic_check, R.string.audio_saved),
            )
            pages.forEach { (page, icon, title) ->
                item { shape ->
                    ActionOption(shape = shape, icon = icon, title = stringResource(title), onClick = { open(page) })
                }
            }
        }
    }
}

/** A tile with a title, its value, a slider and, if it has one, a switch to turn the effect on. */
@Composable
internal fun SliderOption(
    shape: androidx.compose.ui.graphics.Shape,
    @DrawableRes icon: Int?,
    title: String,
    value: Float,
    range: ClosedFloatingPointRange<Float>,
    shown: String,
    onChange: (Float) -> Unit,
    switch: Boolean? = null,
    onSwitch: (Boolean) -> Unit = {},
) {
    OptionExtra(shape) {
        Column(verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = androidx.compose.ui.Alignment.CenterVertically,
            ) {
                if (icon != null) {
                    androidx.compose.material3.Icon(
                        painter = androidx.compose.ui.res.painterResource(icon),
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(end = 12.dp),
                    )
                }
                Text(text = title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Medium, modifier = Modifier.weight(1f))
                Text(text = shown, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.primary)
                if (switch != null) {
                    androidx.compose.foundation.layout.Spacer(Modifier.padding(start = 12.dp))
                    CheckSwitch(checked = switch, onCheckedChange = onSwitch)
                }
            }
            Slider(
                value = value.coerceIn(range.start, range.endInclusive),
                onValueChange = onChange,
                valueRange = range,
                enabled = switch != false,
            )
        }
    }
}
