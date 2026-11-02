package io.github.andrewmbx.materialmic.ui

import androidx.compose.animation.AnimatedVisibility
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
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledIconToggleButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.CaptureState
import io.github.andrewmbx.materialmic.audio.DirectionOption
import io.github.andrewmbx.materialmic.audio.InputDevice
import io.github.andrewmbx.materialmic.audio.LiveControls
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.audio.SourceOption
import io.github.andrewmbx.materialmic.net.FoundPc
import io.github.andrewmbx.materialmic.net.LinkPhase
import io.github.andrewmbx.materialmic.net.LinkState
import io.github.andrewmbx.materialmic.net.PairedPc
import kotlin.math.max
import kotlin.math.roundToInt

/** Home: status, start/stop, mute and volume, and the button to pair with a PC. */
@Composable
internal fun HomeTab(
    capture: CaptureState,
    level: Float,
    settings: MicSettings,
    activeDeviceLabel: String?,
    link: LinkState,
    hasPairedPc: Boolean,
    muted: Boolean,
    volume: Float,
    onMutedChange: (Boolean) -> Unit,
    onVolumeChange: (Float) -> Unit,
    onVolumeChangeFinished: () -> Unit,
    onOpenPc: () -> Unit,
    onStart: () -> Unit,
    onStop: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) { PageTitle(stringResource(R.string.home_title)) }
        // Filled when a PC is connected, so the person sees the link at a glance.
        if (link.phase == LinkPhase.CONNECTED) {
            FilledIconButton(onClick = onOpenPc, modifier = Modifier.size(48.dp)) {
                Icon(painterResource(R.drawable.ic_computer), stringResource(R.string.tab_pc))
            }
        } else {
            FilledTonalIconButton(onClick = onOpenPc, modifier = Modifier.size(48.dp)) {
                Icon(painterResource(R.drawable.ic_computer), stringResource(R.string.tab_pc))
            }
        }
    }

    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(
                painter = painterResource(R.drawable.ic_mic),
                contentDescription = null,
                modifier = Modifier.size(40.dp),
                tint = if (capture.running) {
                    MaterialTheme.colorScheme.primary
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
            )
            Spacer(Modifier.width(16.dp))
            Column {
                Text(
                    text = stringResource(
                        if (capture.running) R.string.status_running else R.string.status_stopped,
                    ),
                    style = MaterialTheme.typography.headlineSmall,
                )
                if (activeDeviceLabel != null) {
                    Text(
                        text = activeDeviceLabel,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        LinearProgressIndicator(progress = { level }, modifier = Modifier.fillMaxWidth())
        capture.errorRes?.let { error ->
            Text(
                text = stringResource(error),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.error,
            )
        }
        Spacer(Modifier.height(8.dp))
        if (capture.running) {
            FilledTonalButton(
                onClick = onStop,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp),
            ) {
                Text(stringResource(R.string.action_stop))
            }
        } else {
            Button(
                onClick = onStart,
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp),
            ) {
                Icon(
                    painter = painterResource(R.drawable.ic_mic),
                    contentDescription = null,
                    modifier = Modifier.size(20.dp),
                )
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.action_start))
            }
        }
    }

    SectionCard {
        Row(verticalAlignment = Alignment.CenterVertically) {
            FilledIconToggleButton(
                checked = muted,
                onCheckedChange = onMutedChange,
                modifier = Modifier.size(64.dp),
                colors = IconButtonDefaults.filledIconToggleButtonColors(
                    checkedContainerColor = MaterialTheme.colorScheme.errorContainer,
                    checkedContentColor = MaterialTheme.colorScheme.onErrorContainer,
                ),
            ) {
                Icon(
                    painter = painterResource(if (muted) R.drawable.ic_mic_off else R.drawable.ic_mic),
                    contentDescription = stringResource(R.string.control_mute),
                    modifier = Modifier.size(28.dp),
                )
            }
            Spacer(Modifier.width(16.dp))
            Column(modifier = Modifier.weight(1f)) {
                Row {
                    Text(
                        text = stringResource(if (muted) R.string.control_muted else R.string.control_volume),
                        style = MaterialTheme.typography.titleMedium,
                        modifier = Modifier.weight(1f),
                    )
                    Text(
                        text = "${(volume * 100).roundToInt()}%",
                        style = MaterialTheme.typography.titleMedium,
                        color = MaterialTheme.colorScheme.primary,
                    )
                }
                Slider(
                    value = volume,
                    onValueChange = onVolumeChange,
                    onValueChangeFinished = onVolumeChangeFinished,
                    valueRange = 0f..LiveControls.MAX_VOLUME,
                )
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            text = linkText(link, hasPairedPc),
            style = MaterialTheme.typography.bodyMedium,
            color = if (link.phase == LinkPhase.CONNECTED) {
                MaterialTheme.colorScheme.primary
            } else {
                MaterialTheme.colorScheme.onSurfaceVariant
            },
        )
    }
}

@Composable
private fun linkText(link: LinkState, hasPairedPc: Boolean): String = when {
    !hasPairedPc -> stringResource(R.string.link_no_pc)
    link.phase == LinkPhase.CONNECTED -> stringResource(R.string.link_connected, link.pcName.orEmpty())
    link.phase == LinkPhase.OFF -> stringResource(R.string.link_off)
    else -> stringResource(R.string.link_searching, link.pcName.orEmpty())
}

/** The PC screen, opened from the button on Home: paired PCs, PCs on the network, pairing. */
@Composable
internal fun PcScreen(
    link: LinkState,
    paired: List<PairedPc>,
    selectedId: String?,
    nearby: List<FoundPc>,
    onlineIds: Set<String>,
    onBack: () -> Unit,
    onSelect: (String) -> Unit,
    onForget: (String) -> Unit,
    onPair: (FoundPc) -> Unit,
) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = onBack) {
            Icon(painterResource(R.drawable.ic_back), stringResource(R.string.action_back))
        }
        PageTitle(stringResource(R.string.tab_pc))
    }

    if (paired.isNotEmpty()) {
        SectionCard(title = stringResource(R.string.pc_paired)) {
            paired.forEach { pc ->
                ChoiceRow(
                    selected = pc.id == selectedId,
                    title = pc.name,
                    subtitle = if (pc.id in onlineIds) stringResource(R.string.pc_online) else null,
                    icon = R.drawable.ic_computer,
                    onClick = { onSelect(pc.id) },
                )
            }
            selectedId?.let { id ->
                TextButton(onClick = { onForget(id) }) { Text(stringResource(R.string.pc_forget)) }
            }
            Text(
                text = linkText(link, true),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
    }

    SectionCard(title = stringResource(R.string.pc_nearby)) {
        if (nearby.isEmpty()) {
            Text(
                text = stringResource(R.string.pc_none_nearby),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        nearby.forEach { pc ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = pc.name,
                    style = MaterialTheme.typography.bodyLarge,
                    modifier = Modifier.weight(1f),
                )
                FilledTonalButton(onClick = { onPair(pc) }) { Text(stringResource(R.string.pc_pair)) }
            }
        }
    }
}

/** Microphone: which one, stereo, effects, and (folded away) the advanced options. */
@Composable
internal fun MicrophoneTab(
    settings: MicSettings,
    devices: List<InputDevice>,
    selectedDeviceId: Int?,
    autoDeviceLabel: String?,
    capture: CaptureState,
    effects: EffectsAvailability,
    micDetails: List<String>,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
) {
    PageTitle(stringResource(R.string.tab_microphone))

    SectionCard(title = stringResource(R.string.section_microphone)) {
        ChoiceRow(
            selected = selectedDeviceId == null,
            title = stringResource(R.string.mic_auto),
            subtitle = autoDeviceLabel?.let { stringResource(R.string.mic_auto_using, it) },
            onClick = { onChange { it.copy(deviceId = null) } },
        )
        devices.forEach { device ->
            ChoiceRow(
                selected = selectedDeviceId == device.id,
                title = device.label,
                onClick = { onChange { it.copy(deviceId = device.id) } },
            )
        }
    }

    if (effects.stereo) {
        SectionCard {
            SwitchRow(
                checked = settings.stereo,
                title = stringResource(R.string.stereo_title),
                subtitle = stringResource(R.string.stereo_desc),
                onCheckedChange = { value -> onChange { it.copy(stereo = value) } },
            )
            if (settings.stereo) {
                if (capture.running && capture.stereo) {
                    LevelBar(stringResource(R.string.stereo_left), capture.levelL)
                    LevelBar(stringResource(R.string.stereo_right), capture.levelR)
                    Text(
                        text = stringResource(
                            if (capture.stereoIdentical) R.string.stereo_identical else R.string.stereo_hint,
                        ),
                        style = MaterialTheme.typography.bodyMedium,
                        color = if (capture.stereoIdentical) {
                            MaterialTheme.colorScheme.error
                        } else {
                            MaterialTheme.colorScheme.onSurfaceVariant
                        },
                        modifier = Modifier.padding(top = 4.dp),
                    )
                } else if (capture.stereoRefused) {
                    Text(
                        text = stringResource(R.string.stereo_refused),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.error,
                    )
                }
            }
        }
    }

    SectionCard(title = stringResource(R.string.section_processing)) {
        if (effects.echo && !settings.stereo) {
            SwitchRow(
                checked = settings.echoCancellation,
                title = stringResource(R.string.effect_echo),
                subtitle = stringResource(R.string.effect_echo_desc),
                onCheckedChange = { value -> onChange { it.copy(echoCancellation = value) } },
            )
        }
        SwitchRow(
            checked = settings.noiseSuppression,
            title = stringResource(R.string.effect_noise),
            subtitle = stringResource(R.string.effect_noise_desc),
            onCheckedChange = { value -> onChange { it.copy(noiseSuppression = value) } },
        )
        if (effects.gain && !settings.stereo) {
            SwitchRow(
                checked = settings.autoGain,
                title = stringResource(R.string.effect_gain),
                subtitle = stringResource(R.string.effect_gain_desc),
                onCheckedChange = { value -> onChange { it.copy(autoGain = value) } },
            )
        }
    }

    var advanced by rememberSaveable { mutableStateOf(false) }
    SectionCard {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { advanced = !advanced },
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.section_advanced),
                style = MaterialTheme.typography.titleMedium,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.weight(1f),
            )
            Text(if (advanced) "−" else "+", style = MaterialTheme.typography.titleLarge)
        }
        AnimatedVisibility(visible = advanced) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    text = stringResource(R.string.section_capture_mode),
                    style = MaterialTheme.typography.titleSmall,
                    modifier = Modifier.padding(top = 12.dp),
                )
                SourceOption.entries.forEach { option ->
                    ChoiceRow(
                        selected = settings.source == option,
                        title = stringResource(sourceTitle(option)),
                        subtitle = stringResource(sourceDescription(option)),
                        onClick = { onChange { it.copy(source = option) } },
                    )
                }
                Text(
                    text = stringResource(R.string.section_direction),
                    style = MaterialTheme.typography.titleSmall,
                    modifier = Modifier.padding(top = 12.dp),
                )
                DirectionOption.entries.forEach { option ->
                    ChoiceRow(
                        selected = settings.direction == option,
                        title = stringResource(directionTitle(option)),
                        onClick = { onChange { it.copy(direction = option) } },
                    )
                }
                if (micDetails.isNotEmpty()) {
                    Text(
                        text = stringResource(R.string.mic_details),
                        style = MaterialTheme.typography.titleSmall,
                        modifier = Modifier.padding(top = 12.dp),
                    )
                    micDetails.forEach {
                        Text(
                            text = it,
                            style = MaterialTheme.typography.bodyMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                }
            }
        }
    }
}

/** Settings: staying alive in the background, the connection, and the version. */
@Composable
internal fun SettingsTab(
    settings: MicSettings,
    allowed: Boolean,
    version: String,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
    onAllow: () -> Unit,
    onAppInfo: () -> Unit,
) {
    PageTitle(stringResource(R.string.tab_settings))

    SectionCard(title = stringResource(R.string.section_battery)) {
        Text(
            text = stringResource(
                if (allowed) R.string.battery_status_ok else R.string.battery_status_restricted,
            ),
            style = MaterialTheme.typography.titleMedium,
            color = if (allowed) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error,
        )
        Text(
            text = stringResource(R.string.battery_text),
            style = MaterialTheme.typography.bodyMedium,
            modifier = Modifier.padding(top = 4.dp),
        )
        if (!allowed) {
            Button(
                onClick = onAllow,
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(top = 8.dp),
            ) {
                Text(stringResource(R.string.battery_button))
            }
        }
        FilledTonalButton(
            onClick = onAppInfo,
            modifier = Modifier
                .fillMaxWidth()
                .padding(top = 4.dp),
        ) {
            Text(stringResource(R.string.battery_app_info))
        }
        Text(
            text = stringResource(R.string.battery_samsung),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 8.dp),
        )
    }

    SectionCard(title = stringResource(R.string.section_connection)) {
        SwitchRow(
            checked = settings.lowLatency,
            title = stringResource(R.string.low_latency_title),
            subtitle = stringResource(R.string.low_latency_desc),
            onCheckedChange = { value -> onChange { it.copy(lowLatency = value) } },
        )
        SwitchRow(
            checked = settings.ready,
            title = stringResource(R.string.ready_title),
            subtitle = stringResource(R.string.ready_desc),
            onCheckedChange = { value -> onChange { it.copy(ready = value) } },
        )
    }

    Text(
        text = stringResource(R.string.about_version, version),
        style = MaterialTheme.typography.bodyMedium,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        modifier = Modifier.padding(horizontal = 8.dp),
    )
}

private fun sourceTitle(option: SourceOption): Int = when (option) {
    SourceOption.MIC -> R.string.source_mic
    SourceOption.VOICE_RECOGNITION -> R.string.source_voice
    SourceOption.VOICE_COMMUNICATION -> R.string.source_call
    SourceOption.CAMCORDER -> R.string.source_camcorder
    SourceOption.UNPROCESSED -> R.string.source_unprocessed
}

private fun sourceDescription(option: SourceOption): Int = when (option) {
    SourceOption.MIC -> R.string.source_mic_desc
    SourceOption.VOICE_RECOGNITION -> R.string.source_voice_desc
    SourceOption.VOICE_COMMUNICATION -> R.string.source_call_desc
    SourceOption.CAMCORDER -> R.string.source_camcorder_desc
    SourceOption.UNPROCESSED -> R.string.source_unprocessed_desc
}

private fun directionTitle(option: DirectionOption): Int = when (option) {
    DirectionOption.AUTO -> R.string.direction_auto
    DirectionOption.FRONT -> R.string.direction_front
    DirectionOption.BACK -> R.string.direction_back
}
