package io.github.andrewmbx.materialmic.ui

import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.CaptureState
import io.github.andrewmbx.materialmic.audio.DirectionOption
import io.github.andrewmbx.materialmic.audio.InputDevice
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.audio.SourceOption

/** Home: status, level meter, start/stop and a summary of what is active. */
@Composable
internal fun HomeTab(
    capture: CaptureState,
    level: Float,
    settings: MicSettings,
    effects: EffectsAvailability,
    activeDeviceLabel: String?,
    onStart: () -> Unit,
    onStop: () -> Unit,
) {
    PageTitle(stringResource(R.string.home_title))

    val enabledEffects = listOfNotNull(
        if (effects.echo && settings.echoCancellation) stringResource(R.string.effect_echo) else null,
        if (effects.noise && settings.noiseSuppression) stringResource(R.string.effect_noise) else null,
        if (effects.gain && settings.autoGain) stringResource(R.string.effect_gain) else null,
    )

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
            androidx.compose.foundation.layout.Column {
                Text(
                    text = stringResource(
                        if (capture.running) R.string.status_running else R.string.status_stopped,
                    ),
                    style = MaterialTheme.typography.headlineSmall,
                )
                Text(
                    text = stringResource(R.string.status_hint),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        Spacer(Modifier.height(8.dp))
        LinearProgressIndicator(
            progress = { level },
            modifier = Modifier.fillMaxWidth(),
        )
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
        Spacer(Modifier.height(4.dp))
        if (activeDeviceLabel != null) {
            Text(
                text = stringResource(R.string.mic_auto_using, activeDeviceLabel),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Text(
            text = if (enabledEffects.isEmpty()) {
                stringResource(R.string.summary_effects_none)
            } else {
                stringResource(R.string.summary_effects_on, enabledEffects.joinToString(" · "))
            },
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

/** Microphone: which input, capture mode and direction. */
@Composable
internal fun MicrophoneTab(
    settings: MicSettings,
    devices: List<InputDevice>,
    selectedDeviceId: Int?,
    autoDeviceLabel: String?,
    builtInMicCount: Int,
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
        if (builtInMicCount > 1) {
            Text(
                text = stringResource(R.string.mic_multi_hint, builtInMicCount),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                modifier = Modifier.padding(top = 8.dp),
            )
        }
    }

    SectionCard(title = stringResource(R.string.section_capture_mode)) {
        SourceOption.entries.forEach { option ->
            ChoiceRow(
                selected = settings.source == option,
                title = stringResource(sourceTitle(option)),
                subtitle = stringResource(sourceDescription(option)),
                onClick = { onChange { it.copy(source = option) } },
            )
        }
    }

    SectionCard(title = stringResource(R.string.section_direction)) {
        DirectionOption.entries.forEach { option ->
            ChoiceRow(
                selected = settings.direction == option,
                title = stringResource(directionTitle(option)),
                onClick = { onChange { it.copy(direction = option) } },
            )
        }
        Text(
            text = stringResource(R.string.direction_hint),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(top = 8.dp),
        )
    }
}

/** Audio: only the effects this phone actually offers are shown. */
@Composable
internal fun AudioTab(
    settings: MicSettings,
    effects: EffectsAvailability,
    capture: CaptureState,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
) {
    PageTitle(stringResource(R.string.section_processing))

    SectionCard {
        if (effects.echo) {
            SwitchRow(
                checked = settings.echoCancellation,
                title = stringResource(R.string.effect_echo),
                subtitle = effectSubtitle(
                    description = R.string.effect_echo_desc,
                    requested = settings.echoCancellation,
                    running = capture.running,
                    active = capture.echoActive,
                ),
                onCheckedChange = { value -> onChange { it.copy(echoCancellation = value) } },
            )
        }
        if (effects.noise) {
            SwitchRow(
                checked = settings.noiseSuppression,
                title = stringResource(R.string.effect_noise),
                subtitle = effectSubtitle(
                    description = R.string.effect_noise_desc,
                    requested = settings.noiseSuppression,
                    running = capture.running,
                    active = capture.noiseActive,
                ),
                onCheckedChange = { value -> onChange { it.copy(noiseSuppression = value) } },
            )
        }
        if (effects.gain) {
            SwitchRow(
                checked = settings.autoGain,
                title = stringResource(R.string.effect_gain),
                subtitle = effectSubtitle(
                    description = R.string.effect_gain_desc,
                    requested = settings.autoGain,
                    running = capture.running,
                    active = capture.gainActive,
                ),
                onCheckedChange = { value -> onChange { it.copy(autoGain = value) } },
            )
        }
        if (!effects.echo && !effects.noise && !effects.gain) {
            Text(
                text = stringResource(R.string.effects_none_available),
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }

    val missing = listOfNotNull(
        if (!effects.echo) stringResource(R.string.effect_echo) else null,
        if (!effects.noise) stringResource(R.string.effect_noise) else null,
        if (!effects.gain) stringResource(R.string.effect_gain) else null,
    )
    if (missing.isNotEmpty() && missing.size < 3) {
        Text(
            text = stringResource(R.string.effects_unavailable_note, missing.joinToString(", ")),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(horizontal = 8.dp),
        )
    }
}

/** Background: whether Android may stop the app, and how to allow it. */
@Composable
internal fun BackgroundTab(
    allowed: Boolean,
    onAllow: () -> Unit,
    onAppInfo: () -> Unit,
) {
    PageTitle(stringResource(R.string.tab_background))

    SectionCard(title = stringResource(R.string.section_battery)) {
        Text(
            text = stringResource(
                if (allowed) R.string.battery_status_ok else R.string.battery_status_restricted,
            ),
            style = MaterialTheme.typography.titleMedium,
            color = if (allowed) {
                MaterialTheme.colorScheme.primary
            } else {
                MaterialTheme.colorScheme.error
            },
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
    }

    SectionCard {
        Text(
            text = stringResource(R.string.battery_samsung),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
    }
}

@Composable
private fun effectSubtitle(
    description: Int,
    requested: Boolean,
    running: Boolean,
    active: Boolean,
): String = if (running && requested && !active) {
    stringResource(R.string.effect_not_applied)
} else {
    stringResource(description)
}

private fun sourceTitle(option: SourceOption): Int = when (option) {
    SourceOption.MIC -> R.string.source_mic
    SourceOption.VOICE_RECOGNITION -> R.string.source_voice
    SourceOption.CAMCORDER -> R.string.source_camcorder
    SourceOption.UNPROCESSED -> R.string.source_unprocessed
}

private fun sourceDescription(option: SourceOption): Int = when (option) {
    SourceOption.MIC -> R.string.source_mic_desc
    SourceOption.VOICE_RECOGNITION -> R.string.source_voice_desc
    SourceOption.CAMCORDER -> R.string.source_camcorder_desc
    SourceOption.UNPROCESSED -> R.string.source_unprocessed_desc
}

private fun directionTitle(option: DirectionOption): Int = when (option) {
    DirectionOption.AUTO -> R.string.direction_auto
    DirectionOption.FRONT -> R.string.direction_front
    DirectionOption.BACK -> R.string.direction_back
}
