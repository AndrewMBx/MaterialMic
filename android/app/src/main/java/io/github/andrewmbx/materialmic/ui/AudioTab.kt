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
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.PcFx
import kotlin.math.roundToInt

/**
 * Audio: the treatment of this microphone's voice. The settings live on the phone and are always here,
 * connected or not; the PC only does the treatment, with what the phone hands it when they connect.
 */
@Composable
internal fun AudioTab() {
    val s by PcFx.state.collectAsStateWithLifecycle()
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
                shown = "${(s.strength * 100).roundToInt()}%",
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
            SliderOption(
                shape = shape,
                icon = R.drawable.ic_volume,
                title = stringResource(R.string.fx_gate),
                value = s.gateDb,
                range = -80f..-10f,
                shown = "${s.gateDb.roundToInt()} dB",
                switch = s.gate,
                onSwitch = { PcFx.set("gate", it) },
                onChange = { PcFx.set("gate_db", it) },
            )
        }
        item { shape ->
            SliderOption(
                shape = shape,
                icon = R.drawable.ic_gain,
                title = stringResource(R.string.fx_comp),
                value = s.compAmt,
                range = 0f..1f,
                shown = "${(s.compAmt * 100).roundToInt()}%",
                switch = s.comp,
                onSwitch = { PcFx.set("comp", it) },
                onChange = { PcFx.set("comp_amt", it) },
            )
        }
    }

    val gains = s.eq
    if (gains == null) {
        // The PC's equalizer has bands of its own: they stay as they are until the person goes back to five.
        OptionGroup(title = stringResource(R.string.audio_eq)) {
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
    } else {
        val names = listOf(R.string.eq_bass, R.string.eq_body, R.string.eq_voice, R.string.eq_presence, R.string.eq_bright)
        OptionGroup(title = stringResource(R.string.audio_eq)) {
            names.forEachIndexed { i, name ->
                item { shape ->
                    SliderOption(
                        shape = shape,
                        icon = null,
                        title = stringResource(name),
                        value = gains[i],
                        range = -12f..12f,
                        shown = if (kotlin.math.abs(gains[i]) < 0.05f) "0" else "%+.1f".format(gains[i]),
                        onChange = { PcFx.set("eq", it, i) },
                    )
                }
            }
        }
    }
}

/** A tile with a title, its value, a slider and, if it has one, a switch to turn the effect on. */
@Composable
private fun SliderOption(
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
                    androidx.compose.material3.Switch(checked = switch, onCheckedChange = onSwitch)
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
