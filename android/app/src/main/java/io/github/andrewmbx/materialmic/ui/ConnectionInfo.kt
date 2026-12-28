package io.github.andrewmbx.materialmic.ui

import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.DpOffset
import androidx.compose.material3.MenuDefaults
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.CaptureStatus
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.net.LinkStatus
import io.github.andrewmbx.materialmic.net.LinkVia
import kotlin.math.log10
import kotlin.math.max
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

/** One line of a tile's menu. */
private class InfoChoice(val text: String, val selected: Boolean, val onPick: () -> Unit)

/** The bitrates offered for Opus, in kbps for the whole stream (0 is automatic). */
private val BITRATES = listOf(0, 16, 24, 32, 48, 64, 96, 128, 192, 256)

/**
 * How the sound is sent, live: the codec, the bitrate, the channels, the frequency and the level in
 * dB. The ones that can change open a small menu when tapped.
 */
@Composable
internal fun ConnectionInfo(settings: MicSettings, canStereo: Boolean, onChange: ((MicSettings) -> MicSettings) -> Unit) {
    val channels = if (settings.stereo) 2 else 1
    val link by LinkStatus.state.collectAsState()
    // Over Bluetooth the sound is always Opus, whatever is chosen.
    val pcm = settings.lowLatency && link.via != LinkVia.BLUETOOTH
    val auto = stringResource(R.string.info_auto)
    val opusText = stringResource(R.string.info_codec_opus)
    val pcmText = stringResource(R.string.info_codec_pcm)
    val monoText = stringResource(R.string.info_mono)
    val stereoText = stringResource(R.string.info_stereo)

    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            InfoTile(
                label = stringResource(R.string.info_codec),
                value = if (pcm) "PCM" else "Opus",
                modifier = Modifier.weight(1f).fillMaxHeight(),
                choices = listOf(
                    InfoChoice(opusText, !settings.lowLatency) { onChange { it.copy(lowLatency = false) } },
                    InfoChoice(pcmText, settings.lowLatency) { onChange { it.copy(lowLatency = true) } },
                ),
            )
            InfoTile(
                label = stringResource(R.string.info_bitrate),
                value = when {
                    pcm -> "${48 * 16 * channels} kbps"
                    settings.bitrateKbps == 0 -> "$auto · ${32 * channels} kbps"
                    else -> "${settings.bitrateKbps} kbps"
                },
                modifier = Modifier.weight(1f).fillMaxHeight(),
                // Without compression there is nothing to choose.
                choices = if (pcm) null else BITRATES.map { kbps ->
                    InfoChoice(if (kbps == 0) "$auto (${32 * channels} kbps)" else "$kbps kbps", settings.bitrateKbps == kbps) {
                        onChange { it.copy(bitrateKbps = kbps) }
                    }
                },
            )
        }
        Row(Modifier.height(IntrinsicSize.Min), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            InfoTile(
                label = stringResource(R.string.info_channels),
                value = if (channels == 2) stereoText else monoText,
                modifier = Modifier.weight(1f).fillMaxHeight(),
                choices = if (canStereo) {
                    listOf(
                        InfoChoice(monoText, channels == 1) { onChange { it.copy(stereo = false) } },
                        InfoChoice(stereoText, channels == 2) { onChange { it.copy(stereo = true) } },
                    )
                } else {
                    null
                },
            )
            InfoTile(
                label = stringResource(R.string.info_rate),
                value = "48 kHz",
                note = stringResource(R.string.info_rate_fixed),
                modifier = Modifier.weight(1f).fillMaxHeight(),
                choices = null,
            )
        }
        LevelTile()
    }
}

@Composable
private fun InfoTile(
    label: String,
    value: String,
    modifier: Modifier = Modifier,
    note: String? = null,
    choices: List<InfoChoice>?,
) {
    val scheme = MaterialTheme.colorScheme
    var open by remember { mutableStateOf(false) }
    val source = remember { MutableInteractionSource() }
    val scale = pressScale(source, 0.97f)
    Box(modifier) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight()
                .graphicsLayer {
                    scaleX = scale
                    scaleY = scale
                }
                .clip(RoundedCornerShape(24.dp))
                .background(scheme.surfaceContainerHigh)
                .then(
                    if (choices != null) {
                        Modifier.clickable(interactionSource = source, indication = androidx.compose.foundation.LocalIndication.current, role = Role.Button) {
                            Haptics.tick(0.5f)
                            open = true
                        }
                    } else {
                        Modifier
                    },
                )
                .padding(horizontal = 16.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Column(Modifier.weight(1f)) {
                Text(label, style = MaterialTheme.typography.labelMedium, color = scheme.onSurfaceVariant)
                Text(value, style = MaterialTheme.typography.titleMedium, color = scheme.onSurface)
                if (note != null) {
                    Text(note, style = MaterialTheme.typography.bodySmall, color = scheme.onSurfaceVariant)
                }
            }
            if (choices != null) {
                Icon(
                    painter = painterResource(R.drawable.ic_expand),
                    contentDescription = null,
                    tint = scheme.onSurfaceVariant,
                    modifier = Modifier.size(20.dp).rotate(if (open) 180f else 0f),
                )
            }
        }
        if (choices != null) {
            // The same menu as the one under the split button on Home.
            DropdownMenu(
                expanded = open,
                onDismissRequest = { open = false },
                shape = RoundedCornerShape(28.dp),
                containerColor = scheme.surfaceContainerHigh,
                tonalElevation = 3.dp,
                shadowElevation = 8.dp,
                offset = DpOffset(0.dp, 8.dp),
            ) {
                choices.forEach { choice ->
                    val chosen = choice.selected
                    DropdownMenuItem(
                        text = { Text(choice.text, fontWeight = if (chosen) FontWeight.SemiBold else FontWeight.Normal) },
                        trailingIcon = if (chosen) {
                            { Icon(painterResource(R.drawable.ic_check), contentDescription = null) }
                        } else {
                            null
                        },
                        colors = MenuDefaults.itemColors(
                            textColor = if (chosen) scheme.onSecondaryContainer else scheme.onSurface,
                            trailingIconColor = scheme.onSecondaryContainer,
                        ),
                        modifier = Modifier
                            .padding(horizontal = 8.dp, vertical = 2.dp)
                            .clip(RoundedCornerShape(20.dp))
                            .background(if (chosen) scheme.secondaryContainer else Color.Transparent),
                        onClick = {
                            open = false
                            if (!chosen) {
                                Haptics.click(0.6f)
                                choice.onPick()
                            }
                        },
                    )
                }
            }
        }
    }
}

/** The microphone's peak level in dB, a few times a second (only while this page is open). */
@Composable
private fun LevelTile() {
    val scheme = MaterialTheme.colorScheme
    // null = not sending. The levels are the square root of the amplitude, so dB = 40 * log10(level).
    val db by produceState<Int?>(initialValue = null) {
        while (true) {
            var peak = 0f
            var running = false
            repeat(5) {
                delay(50)
                val state = CaptureStatus.state.value
                running = state.running
                peak = max(peak, max(state.levelL, state.levelR))
            }
            value = if (!running) null else if (peak <= 0.0316f) -60 else (40f * log10(peak)).roundToInt().coerceIn(-60, 0)
        }
    }
    val current = db
    // The number glides instead of jumping from one reading to the next.
    val glide by androidx.compose.animation.core.animateFloatAsState(
        targetValue = (current ?: -60).toFloat(),
        animationSpec = androidx.compose.animation.core.tween(350),
        label = "dbGlide",
    )
    val hot = current != null && glide >= -3
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .clip(RoundedCornerShape(24.dp))
            .background(scheme.surfaceContainerHigh)
            .padding(horizontal = 16.dp, vertical = 14.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(stringResource(R.string.info_level), style = MaterialTheme.typography.labelMedium, color = scheme.onSurfaceVariant)
                Text(
                    text = if (current == null) stringResource(R.string.info_level_idle) else if (hot) stringResource(R.string.info_level_hot) else "",
                    style = MaterialTheme.typography.bodySmall,
                    color = if (hot) scheme.error else scheme.onSurfaceVariant,
                )
            }
            Text(
                text = if (current == null) "—" else "${glide.roundToInt()} dB",
                style = MaterialTheme.typography.titleMedium,
                color = if (hot) scheme.error else scheme.onSurface,
            )
        }
        LinearProgressIndicator(
            progress = { if (current == null) 0f else (glide + 60f) / 60f },
            modifier = Modifier.fillMaxWidth(),
            color = if (hot) scheme.error else scheme.primary,
        )
    }
}
