package io.github.andrewmbx.materialmic.ui

import io.github.andrewmbx.materialmic.widget.MicWidget
import io.github.andrewmbx.materialmic.audio.MicTileService
import android.Manifest
import android.os.Build
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.remember
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.shrinkVertically
import androidx.compose.animation.expandVertically
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.FilterChip
import androidx.compose.ui.draw.rotate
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
import io.github.andrewmbx.materialmic.net.Updates
import io.github.andrewmbx.materialmic.audio.CaptureStatus
import io.github.andrewmbx.materialmic.net.UpdateChannel
import io.github.andrewmbx.materialmic.net.UpdateState
import androidx.compose.ui.platform.LocalContext
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import io.github.andrewmbx.materialmic.settings.Appearance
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
import io.github.andrewmbx.materialmic.net.BtLink
import io.github.andrewmbx.materialmic.net.LinkStatus
import io.github.andrewmbx.materialmic.net.LinkVia
import io.github.andrewmbx.materialmic.net.label
import io.github.andrewmbx.materialmic.net.PairedPc
import kotlin.math.max
import kotlin.math.roundToInt

/** Microphone: which one, stereo, effects; the advanced options are a page of their own. */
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
    var advanced by rememberSaveable { mutableStateOf(false) }
    DepthPages(target = advanced, isDeep = { it }, root = false, onBack = { advanced = false }) { page ->
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            if (page) {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    IconButton(onClick = { advanced = false }) {
                        Icon(painterResource(R.drawable.ic_back), stringResource(R.string.action_back))
                    }
                    PageTitle(stringResource(R.string.section_advanced))
                }
                MicrophoneAdvanced(settings, micDetails, onChange)
            } else {
                MicrophoneMain(
                    settings = settings,
                    devices = devices,
                    selectedDeviceId = selectedDeviceId,
                    autoDeviceLabel = autoDeviceLabel,
                    capture = capture,
                    effects = effects,
                    onOpenAdvanced = { advanced = true },
                    onChange = onChange,
                )
            }
        }
    }
}

@Composable
private fun MicrophoneMain(
    settings: MicSettings,
    devices: List<InputDevice>,
    selectedDeviceId: Int?,
    autoDeviceLabel: String?,
    capture: CaptureState,
    effects: EffectsAvailability,
    onOpenAdvanced: () -> Unit,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
) {
    PageTitle(stringResource(R.string.tab_microphone))

    OptionGroup(title = stringResource(R.string.section_microphone)) {
        item { shape ->
            ChoiceOption(
                shape = shape,
                icon = R.drawable.ic_mic,
                title = stringResource(R.string.mic_auto),
                subtitle = autoDeviceLabel?.let { stringResource(R.string.mic_auto_using, it) },
                selected = selectedDeviceId == null,
                onClick = { onChange { it.copy(deviceId = null) } },
            )
        }
        devices.forEach { device ->
            item { shape ->
                ChoiceOption(
                    shape = shape,
                    icon = R.drawable.ic_phone,
                    title = device.label,
                    selected = selectedDeviceId == device.id,
                    onClick = { onChange { it.copy(deviceId = device.id) } },
                )
            }
        }
    }

    if (effects.stereo) {
        OptionGroup {
            item { shape ->
                SwitchOption(
                    shape = shape,
                    icon = R.drawable.ic_headphones,
                    title = stringResource(R.string.stereo_title),
                    subtitle = stringResource(R.string.stereo_desc),
                    checked = settings.stereo,
                    onCheckedChange = { value -> onChange { it.copy(stereo = value) } },
                )
            }
            if (settings.stereo) {
                item { shape ->
                    OptionExtra(shape) {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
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
                                )
                            } else if (capture.stereoRefused) {
                                Text(
                                    text = stringResource(R.string.stereo_refused),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.error,
                                )
                            } else {
                                Text(
                                    text = stringResource(R.string.stereo_hint),
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    OptionGroup(title = stringResource(R.string.section_processing)) {
        if (effects.echo && !settings.stereo) {
            item { shape ->
                SwitchOption(
                    shape = shape,
                    icon = R.drawable.ic_echo,
                    title = stringResource(R.string.effect_echo),
                    subtitle = stringResource(R.string.effect_echo_desc),
                    checked = settings.echoCancellation,
                    onCheckedChange = { value -> onChange { it.copy(echoCancellation = value) } },
                )
            }
        }
        item { shape ->
            SwitchOption(
                shape = shape,
                icon = R.drawable.ic_noise,
                title = stringResource(R.string.effect_noise),
                subtitle = stringResource(R.string.effect_noise_desc),
                checked = settings.noiseSuppression,
                onCheckedChange = { value -> onChange { it.copy(noiseSuppression = value) } },
            )
        }
        if (effects.gain && !settings.stereo) {
            item { shape ->
                SwitchOption(
                    shape = shape,
                    icon = R.drawable.ic_gain,
                    title = stringResource(R.string.effect_gain),
                    subtitle = stringResource(R.string.effect_gain_desc),
                    checked = settings.autoGain,
                    onCheckedChange = { value -> onChange { it.copy(autoGain = value) } },
                )
            }
        }
    }

    OptionGroup {
        item { shape ->
            ActionOption(
                shape = shape,
                icon = R.drawable.ic_tune,
                title = stringResource(R.string.section_advanced),
                onClick = onOpenAdvanced,
            ) {
                Icon(
                    painter = painterResource(R.drawable.ic_expand),
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.onSurfaceVariant,
                    modifier = Modifier.rotate(-90f),
                )
            }
        }
    }
}

@Composable
private fun MicrophoneAdvanced(
    settings: MicSettings,
    micDetails: List<String>,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
) {
    OptionGroup(title = stringResource(R.string.section_capture_mode)) {
        SourceOption.entries.forEach { option ->
            item { shape ->
                ChoiceOption(
                    shape = shape,
                    icon = R.drawable.ic_mic,
                    title = stringResource(sourceTitle(option)),
                    subtitle = stringResource(sourceDescription(option)),
                    selected = settings.source == option,
                    onClick = { onChange { it.copy(source = option) } },
                )
            }
        }
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            text = stringResource(R.string.section_direction),
            style = MaterialTheme.typography.titleSmall,
            color = MaterialTheme.colorScheme.primary,
            modifier = Modifier.padding(start = 12.dp),
        )
        val directions = DirectionOption.entries
        PillChoice(
            labels = directions.map { stringResource(directionTitle(it)) },
            selected = directions.indexOf(settings.direction),
            onSelect = { index -> onChange { it.copy(direction = directions[index]) } },
        )
        Text(
            text = stringResource(R.string.direction_hint),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.padding(start = 12.dp),
        )
    }
    if (micDetails.isNotEmpty()) {
        OptionGroup(title = stringResource(R.string.mic_details)) {
            item { shape ->
                OptionExtra(shape) {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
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
}

/** The groups the settings are split into. */
private enum class SettingsCategory(@DrawableRes val icon: Int, @StringRes val title: Int) {
    APPEARANCE(R.drawable.ic_palette, R.string.cat_appearance),
    BACKGROUND(R.drawable.ic_battery, R.string.section_battery),
    CONNECTION(R.drawable.ic_bolt, R.string.section_connection),
    READY(R.drawable.ic_ready, R.string.ready_title),
    NOTIFICATIONS(R.drawable.ic_bell, R.string.cat_notifications),
    ABOUT(R.drawable.ic_heart, R.string.cat_about),
}

/** Settings: a list of categories; each one opens its own page with its options. */
@Composable
internal fun SettingsTab(
    settings: MicSettings,
    allowed: Boolean,
    version: String,
    canStereo: Boolean,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
    onAllow: () -> Unit,
    onAppInfo: () -> Unit,
    onNotificationSettings: () -> Unit,
) {
    var open by rememberSaveable { mutableStateOf(-1) }
    DepthPages(target = open, isDeep = { it >= 0 }, root = -1, onBack = { open = -1 }) { index ->
        Column(
            modifier = Modifier.fillMaxWidth(),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            SettingsPage(
                open = index,
                setOpen = { open = it },
                settings = settings,
                allowed = allowed,
                version = version,
                canStereo = canStereo,
                onChange = onChange,
                onAllow = onAllow,
                onAppInfo = onAppInfo,
                onNotificationSettings = onNotificationSettings,
            )
        }
    }
}

@Composable
private fun SettingsPage(
    open: Int,
    setOpen: (Int) -> Unit,
    settings: MicSettings,
    allowed: Boolean,
    version: String,
    canStereo: Boolean,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
    onAllow: () -> Unit,
    onAppInfo: () -> Unit,
    onNotificationSettings: () -> Unit,
) {
    val appearance by Appearance.state.collectAsState()
    val updateState by Updates.state.collectAsState()
    val appContext = LocalContext.current
    LaunchedEffect(Unit) { Updates.checkIfDue(appContext, version) }
    val category = SettingsCategory.entries.getOrNull(open)
    val link by LinkStatus.state.collectAsState()
    val way = link.via?.let { " · " + stringResource(it.label) }.orEmpty()

    if (category == null) {
        PageTitle(stringResource(R.string.tab_settings))
        OptionGroup {
            SettingsCategory.entries.forEach { entry ->
                item { shape ->
                    ActionOption(
                        shape = shape,
                        icon = entry.icon,
                        title = stringResource(entry.title),
                        subtitle = when (entry) {
                            SettingsCategory.APPEARANCE -> stringResource(
                                when (appearance.theme) {
                                    1 -> R.string.theme_light
                                    2 -> R.string.theme_dark
                                    else -> R.string.theme_auto
                                },
                            )
                            SettingsCategory.BACKGROUND -> stringResource(
                                if (allowed) R.string.battery_status_ok else R.string.battery_status_restricted,
                            )
                            SettingsCategory.CONNECTION -> if (settings.lowLatency && link.via != LinkVia.BLUETOOTH) {
                                "PCM$way"
                            } else {
                                "Opus" + (if (settings.bitrateKbps > 0) " · ${settings.bitrateKbps} kbps" else "") + way
                            }
                            SettingsCategory.READY -> stringResource(if (settings.ready) R.string.tile_on else R.string.tile_off)
                            SettingsCategory.NOTIFICATIONS -> null
                            SettingsCategory.ABOUT -> (updateState as? UpdateState.Available)
                                ?.let { stringResource(R.string.update_about_hint, it.version) }
                                ?: stringResource(R.string.about_version, version)
                        },
                        highlight = entry == SettingsCategory.ABOUT && updateState is UpdateState.Available,
                        onClick = { setOpen(entry.ordinal) },
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_expand),
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                            modifier = Modifier.rotate(-90f),
                        )
                    }
                }
            }
        }
        return
    }

    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = { setOpen(-1) }) {
            Icon(painterResource(R.drawable.ic_back), stringResource(R.string.action_back))
        }
        PageTitle(stringResource(category.title))
    }

    when (category) {
        SettingsCategory.APPEARANCE -> AppearanceOptions(appearance)

        SettingsCategory.BACKGROUND -> OptionGroup {
            item { shape ->
                ActionOption(
                    shape = shape,
                    icon = R.drawable.ic_battery,
                    title = stringResource(if (allowed) R.string.battery_status_ok else R.string.battery_status_restricted),
                    subtitle = stringResource(R.string.battery_text),
                    highlight = allowed,
                    onClick = if (allowed) onAppInfo else onAllow,
                ) {
                    if (!allowed) {
                        FilledTonalButton(onClick = onAllow) { Text(stringResource(R.string.battery_button)) }
                    }
                }
            }
            item { shape ->
                ActionOption(
                    shape = shape,
                    icon = R.drawable.ic_settings,
                    title = stringResource(R.string.battery_app_info),
                    subtitle = stringResource(R.string.battery_samsung),
                    onClick = onAppInfo,
                )
            }
        }

        SettingsCategory.CONNECTION -> {
            ConnectionInfo(settings = settings, canStereo = canStereo, onChange = onChange)
            BluetoothOption(settings, onChange)
        }

        SettingsCategory.READY -> ReadyOptions(settings, onChange)

        SettingsCategory.NOTIFICATIONS -> OptionGroup {
            item { shape ->
                ActionOption(
                    shape = shape,
                    icon = R.drawable.ic_bell,
                    title = stringResource(R.string.notification_settings),
                    subtitle = stringResource(R.string.notification_settings_hint),
                    onClick = onNotificationSettings,
                )
            }
            if (Build.VERSION.SDK_INT >= 33) {
                item { shape ->
                    val context = LocalContext.current
                    ActionOption(
                        shape = shape,
                        icon = R.drawable.ic_mic,
                        title = stringResource(R.string.add_tile),
                        subtitle = stringResource(R.string.add_tile_hint),
                        onClick = { MicTileService.askToAdd(context) },
                    )
                }
            }
            item { shape ->
                val context = LocalContext.current
                ActionOption(
                    shape = shape,
                    icon = R.drawable.ic_ready,
                    title = stringResource(R.string.add_widget),
                    subtitle = stringResource(R.string.add_widget_hint),
                    onClick = { MicWidget.askToPin(context) },
                )
            }
        }

        SettingsCategory.ABOUT -> OptionGroup {
            item { shape ->
                OptionExtra(shape) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(
                            text = stringResource(R.string.about_version, version),
                            style = MaterialTheme.typography.titleMedium,
                        )
                        CreditLine()
                    }
                }
            }
            item { shape ->
                val context = LocalContext.current
                val state by Updates.state.collectAsState()
                val (title, hint) = when (val st = state) {
                    is UpdateState.Available -> stringResource(R.string.update_available, st.version) to stringResource(R.string.update_available_hint)
                    UpdateState.Checking -> stringResource(R.string.update_checking) to null
                    UpdateState.UpToDate -> stringResource(R.string.update_ok) to stringResource(R.string.update_ok_hint)
                    UpdateState.Failed -> stringResource(R.string.update_failed) to stringResource(R.string.update_failed_hint)
                    UpdateState.Idle -> stringResource(R.string.update_check) to null
                    is UpdateState.Downloading -> stringResource(R.string.update_downloading, st.percent) to null
                    is UpdateState.Installing -> stringResource(R.string.update_installing) to null
                    is UpdateState.InstallFailed -> stringResource(R.string.update_install_failed) to stringResource(R.string.update_install_failed_hint)
                    UpdateState.OtherSignature -> stringResource(R.string.update_install_failed) to stringResource(R.string.update_other_signature)
                }
                // Installing closes the app, which would cut a microphone that is on.
                val live = CaptureStatus.state.collectAsState().value.running
                ActionOption(
                    shape = shape,
                    icon = R.drawable.ic_download,
                    title = title,
                    subtitle = if (live && state is UpdateState.Available) stringResource(R.string.update_stop_mic) else hint,
                    highlight = state is UpdateState.Available,
                    onClick = {
                        when (val st = state) {
                            is UpdateState.Available -> if (!live) Updates.install(context, st.version)
                            is UpdateState.InstallFailed -> Updates.openDownload(context)
                            is UpdateState.Downloading -> Unit
                            is UpdateState.Installing -> Unit
                            else -> Updates.check(context, version)
                        }
                    },
                )
            }
            item { shape ->
                val context = LocalContext.current
                val channel by Updates.channel.collectAsState()
                OptionExtra(shape) {
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        Text(stringResource(R.string.update_channel), style = MaterialTheme.typography.titleMedium)
                        PillChoice(
                            labels = listOf(stringResource(R.string.update_stable), stringResource(R.string.update_nightly)),
                            selected = channel.ordinal,
                            onSelect = { Updates.setChannel(context, UpdateChannel.entries[it], version) },
                        )
                        if (channel == UpdateChannel.NIGHTLY) {
                            Text(
                                stringResource(R.string.update_nightly_note),
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                }
            }
        }
    }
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


/** The Bluetooth switch; turning it on asks for the "Nearby devices" permission first. */
@Composable
private fun BluetoothOption(settings: MicSettings, onChange: ((MicSettings) -> MicSettings) -> Unit) {
    val context = LocalContext.current
    var allowed by remember { mutableStateOf(BtLink.allowed(context)) }
    // The permission can be changed in Android's settings while the app is away.
    LifecycleResumeEffect(Unit) {
        allowed = BtLink.allowed(context)
        onPauseOrDispose { }
    }
    val ask = rememberLauncherForActivityResult(ActivityResultContracts.RequestPermission()) { granted ->
        allowed = granted
        if (granted) onChange { it.copy(bluetooth = true) } else Notices.show(R.string.perm_bluetooth_needed)
    }
    OptionGroup {
        item { shape ->
            SwitchOption(
                shape = shape,
                icon = R.drawable.ic_bluetooth,
                title = stringResource(R.string.bluetooth_title),
                subtitle = stringResource(R.string.bluetooth_desc),
                checked = settings.bluetooth && allowed,
                onCheckedChange = { value ->
                    if (value && !BtLink.allowed(context) && Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
                        ask.launch(Manifest.permission.BLUETOOTH_CONNECT)
                    } else {
                        onChange { it.copy(bluetooth = value) }
                    }
                },
            )
        }
    }
}

private val READY_CHOICES = listOf(60, 240, 720, 0)

@Composable
private fun readyLabel(minutes: Int): String = when (minutes) {
    0 -> stringResource(R.string.ready_no_limit)
    else -> stringResource(R.string.ready_hours, minutes / 60)
}

/** "Ready for the PC" and what goes with it (the Settings page, and a long press on Home). */
@Composable
internal fun ReadyOptions(settings: MicSettings, onChange: ((MicSettings) -> MicSettings) -> Unit) {
    OptionGroup {
        item { shape ->
            SwitchOption(
                shape = shape,
                icon = R.drawable.ic_ready,
                title = stringResource(R.string.ready_title),
                subtitle = stringResource(R.string.ready_desc),
                checked = settings.ready,
                onCheckedChange = { value -> onChange { it.withReady(value) } },
            )
        }
        if (settings.ready) {
            // How long it stays ready: it turns itself off, so the notice does not stay all day.
            item { shape ->
                OptionExtra(shape) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            painter = painterResource(R.drawable.ic_timer),
                            contentDescription = null,
                            tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        READY_CHOICES.forEach { minutes ->
                            FilterChip(
                                selected = settings.readyMinutes == minutes,
                                onClick = { onChange { it.copy(readyMinutes = minutes).withReady(true) } },
                                label = { Text(readyLabel(minutes)) },
                            )
                        }
                    }
                }
            }
            // Only the waiting notice: the one of a running microphone stays as it is.
            item { shape ->
                SwitchOption(
                    shape = shape,
                    icon = R.drawable.ic_bell,
                    title = stringResource(R.string.ready_quiet_title),
                    subtitle = stringResource(R.string.ready_quiet_desc),
                    checked = settings.quietWaiting,
                    onCheckedChange = { value -> onChange { it.copy(quietWaiting = value) } },
                )
            }
        }
    }
}
