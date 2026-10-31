package io.github.andrewmbx.materialmic.ui

import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.AutomaticGainControl
import android.media.audiofx.NoiseSuppressor
import android.os.Build
import android.provider.Settings
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.RadioButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.AudioInputs
import io.github.andrewmbx.materialmic.audio.CaptureStatus
import io.github.andrewmbx.materialmic.audio.DirectionOption
import io.github.andrewmbx.materialmic.audio.MicCaptureService
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.audio.SourceOption

@Composable
fun HomeScreen(viewModel: MicViewModel = viewModel()) {
    val context = LocalContext.current
    val capture by CaptureStatus.state.collectAsStateWithLifecycle()
    val settings = viewModel.settings
    val level by animateFloatAsState(targetValue = capture.level, label = "level")

    val echoAvailable = remember { AcousticEchoCanceler.isAvailable() }
    val noiseAvailable = remember { NoiseSuppressor.isAvailable() }
    val gainAvailable = remember { AutomaticGainControl.isAvailable() }

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        if (hasPermission(context, Manifest.permission.RECORD_AUDIO)) {
            MicCaptureService.start(context)
        }
    }

    fun startOrRequest() {
        val missing = requiredPermissions().filter { !hasPermission(context, it) }
        if (missing.isEmpty()) {
            MicCaptureService.start(context)
        } else {
            permissionLauncher.launch(missing.toTypedArray())
        }
    }

    // Saves the change and, if the capture is running, restarts it with the new settings.
    fun change(transform: (MicSettings) -> MicSettings) {
        viewModel.update(transform)
        if (capture.running) MicCaptureService.start(context)
    }

    val selectedDeviceId = settings.deviceId?.takeIf { id -> viewModel.devices.any { it.id == id } }
    val autoDevice = AudioInputs.resolve(viewModel.devices, settings.copy(deviceId = null))

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MaterialTheme.colorScheme.background,
    ) {
        Column(
            modifier = Modifier
                .safeDrawingPadding()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 16.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Text(
                text = stringResource(R.string.home_title),
                style = MaterialTheme.typography.displaySmall,
                fontWeight = FontWeight.Bold,
                modifier = Modifier.padding(start = 8.dp, top = 8.dp),
            )

            // Status, level meter and start/stop.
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
                        onClick = { MicCaptureService.stop(context) },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(56.dp),
                    ) {
                        Text(stringResource(R.string.action_stop))
                    }
                } else {
                    Button(
                        onClick = { startOrRequest() },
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

            // Which microphone to use.
            SectionCard(title = stringResource(R.string.section_microphone)) {
                ChoiceRow(
                    selected = selectedDeviceId == null,
                    title = stringResource(R.string.mic_auto),
                    subtitle = autoDevice?.let { stringResource(R.string.mic_auto_using, it.label) },
                    onClick = { change { it.copy(deviceId = null) } },
                )
                viewModel.devices.forEach { device ->
                    ChoiceRow(
                        selected = selectedDeviceId == device.id,
                        title = device.label,
                        onClick = { change { it.copy(deviceId = device.id) } },
                    )
                }
                if (viewModel.builtInMicCount > 1) {
                    Text(
                        text = stringResource(R.string.mic_multi_hint, viewModel.builtInMicCount),
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.padding(top = 8.dp),
                    )
                }
            }

            // Capture mode (Android audio source).
            SectionCard(title = stringResource(R.string.section_capture_mode)) {
                SourceOption.entries.forEach { option ->
                    ChoiceRow(
                        selected = settings.source == option,
                        title = stringResource(sourceTitle(option)),
                        subtitle = stringResource(sourceDescription(option)),
                        onClick = { change { it.copy(source = option) } },
                    )
                }
            }

            // Microphone direction (experimental).
            SectionCard(title = stringResource(R.string.section_direction)) {
                DirectionOption.entries.forEach { option ->
                    ChoiceRow(
                        selected = settings.direction == option,
                        title = stringResource(directionTitle(option)),
                        onClick = { change { it.copy(direction = option) } },
                    )
                }
                Text(
                    text = stringResource(R.string.direction_hint),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 8.dp),
                )
            }

            // Echo, noise and gain.
            SectionCard(title = stringResource(R.string.section_processing)) {
                SwitchRow(
                    checked = echoAvailable && settings.echoCancellation,
                    title = stringResource(R.string.effect_echo),
                    subtitle = effectSubtitle(
                        description = R.string.effect_echo_desc,
                        available = echoAvailable,
                        requested = settings.echoCancellation,
                        running = capture.running,
                        active = capture.echoActive,
                    ),
                    enabled = echoAvailable,
                    onCheckedChange = { value -> change { it.copy(echoCancellation = value) } },
                )
                SwitchRow(
                    checked = noiseAvailable && settings.noiseSuppression,
                    title = stringResource(R.string.effect_noise),
                    subtitle = effectSubtitle(
                        description = R.string.effect_noise_desc,
                        available = noiseAvailable,
                        requested = settings.noiseSuppression,
                        running = capture.running,
                        active = capture.noiseActive,
                    ),
                    enabled = noiseAvailable,
                    onCheckedChange = { value -> change { it.copy(noiseSuppression = value) } },
                )
                SwitchRow(
                    checked = gainAvailable && settings.autoGain,
                    title = stringResource(R.string.effect_gain),
                    subtitle = effectSubtitle(
                        description = R.string.effect_gain_desc,
                        available = gainAvailable,
                        requested = settings.autoGain,
                        running = capture.running,
                        active = capture.gainActive,
                    ),
                    enabled = gainAvailable,
                    onCheckedChange = { value -> change { it.copy(autoGain = value) } },
                )
            }

            // Keep alive in the background.
            SectionCard(title = stringResource(R.string.section_battery)) {
                Text(
                    text = stringResource(R.string.battery_text),
                    style = MaterialTheme.typography.bodyMedium,
                )
                Text(
                    text = stringResource(R.string.battery_samsung),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.padding(top = 4.dp),
                )
                FilledTonalButton(
                    onClick = { openBatterySettings(context) },
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(top = 8.dp),
                ) {
                    Text(stringResource(R.string.battery_button))
                }
            }
        }
    }
}

@Composable
private fun SectionCard(
    title: String? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.extraLarge,
        colors = CardDefaults.cardColors(containerColor = MaterialTheme.colorScheme.surfaceContainerHigh),
    ) {
        Column(
            modifier = Modifier.padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(4.dp),
        ) {
            if (title != null) {
                Text(
                    text = title,
                    style = MaterialTheme.typography.titleMedium,
                    color = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.padding(bottom = 4.dp),
                )
            }
            content()
        }
    }
}

@Composable
private fun ChoiceRow(
    selected: Boolean,
    title: String,
    subtitle: String? = null,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .selectable(selected = selected, role = Role.RadioButton, onClick = onClick)
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        RadioButton(selected = selected, onClick = null)
        Spacer(Modifier.width(16.dp))
        Column {
            Text(text = title, style = MaterialTheme.typography.bodyLarge)
            if (subtitle != null) {
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
    }
}

@Composable
private fun SwitchRow(
    checked: Boolean,
    title: String,
    subtitle: String,
    enabled: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .toggleable(
                value = checked,
                enabled = enabled,
                role = Role.Switch,
                onValueChange = onCheckedChange,
            )
            .padding(vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(text = title, style = MaterialTheme.typography.bodyLarge)
            Text(
                text = subtitle,
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        Spacer(Modifier.width(16.dp))
        Switch(checked = checked, onCheckedChange = null, enabled = enabled)
    }
}

@Composable
private fun effectSubtitle(
    description: Int,
    available: Boolean,
    requested: Boolean,
    running: Boolean,
    active: Boolean,
): String = when {
    !available -> stringResource(R.string.effect_unavailable)
    running && requested && !active -> stringResource(R.string.effect_not_applied)
    else -> stringResource(description)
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

private fun requiredPermissions(): List<String> = buildList {
    add(Manifest.permission.RECORD_AUDIO)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        add(Manifest.permission.POST_NOTIFICATIONS)
    }
}

private fun hasPermission(context: Context, permission: String): Boolean =
    ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED

private fun openBatterySettings(context: Context) {
    try {
        context.startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
    } catch (e: ActivityNotFoundException) {
        // No screen to open on this device; the Samsung hint above still applies.
    }
}
