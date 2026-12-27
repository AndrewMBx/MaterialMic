package io.github.andrewmbx.materialmic.ui

import androidx.compose.runtime.LaunchedEffect
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.launch
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.core.Animatable
import androidx.activity.compose.PredictiveBackHandler
import android.Manifest
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.media.audiofx.AcousticEchoCanceler
import android.media.audiofx.AutomaticGainControl
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import androidx.activity.compose.BackHandler
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.tween
import androidx.compose.animation.scaleIn
import androidx.compose.animation.togetherWith
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import kotlin.math.max
import androidx.lifecycle.compose.LifecycleResumeEffect
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.lifecycle.viewmodel.compose.viewModel
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.AudioInputs
import io.github.andrewmbx.materialmic.audio.CaptureStatus
import io.github.andrewmbx.materialmic.audio.LiveControls
import io.github.andrewmbx.materialmic.audio.MicCaptureService
import io.github.andrewmbx.materialmic.net.AppWake
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.net.LinkStatus
import io.github.andrewmbx.materialmic.settings.SettingsHub

/**
 * Reads the PC's QR code. Google's scanner opens over the app (it needs no camera permission) and
 * hands back the link; without it (a phone with no Google services) the camera app is opened, which
 * reads the code and opens this app with the same link.
 */
private fun scanQr(context: android.content.Context, onLink: (String?) -> Unit) {
    // Google's scanner opens its own screen over an activity, so give it the activity itself (the
    // composition's context can be a wrapper around it).
    var host = context
    while (host is android.content.ContextWrapper && host !is android.app.Activity) host = host.baseContext
    // Anything going wrong in the scanner (a phone with no Google services, a module that is not
    // there, an error inside it) ends in the camera app instead of closing this app.
    try {
        val options = com.google.mlkit.vision.codescanner.GmsBarcodeScannerOptions.Builder()
            .setBarcodeFormats(com.google.mlkit.vision.barcode.common.Barcode.FORMAT_QR_CODE)
            .build()
        com.google.mlkit.vision.codescanner.GmsBarcodeScanning.getClient(host, options)
            .startScan()
            .addOnSuccessListener { onLink(it.rawValue) }
            .addOnFailureListener { error ->
                // Closing the scanner is not a failure to react to.
                if (error is com.google.mlkit.common.MlKitException && error.errorCode == com.google.mlkit.common.MlKitException.CODE_SCANNER_CANCELLED) return@addOnFailureListener
                // The reason stays in Logcat (tag MaterialMic) so a phone where this happens can be looked into.
                android.util.Log.w("MaterialMic", "QR scanner failed, opening the camera app", error)
                openCameraApp(context)
            }
    } catch (e: Throwable) {
        openCameraApp(context)
    }
}

/** The camera app reads the code and opens this app (or the website, when it is not installed) with the link. */
private fun openCameraApp(context: android.content.Context) {
    try {
        context.startActivity(
            Intent(android.provider.MediaStore.INTENT_ACTION_STILL_IMAGE_CAMERA).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
        )
    } catch (e: Exception) {
        // No camera app either.
    }
}

@Composable
fun HomeScreen(viewModel: MicViewModel = viewModel()) {
    val context = LocalContext.current
    val capture by CaptureStatus.state.collectAsStateWithLifecycle()
    val settings by viewModel.settings.collectAsStateWithLifecycle()
    val link by LinkStatus.state.collectAsStateWithLifecycle()
    val level by animateFloatAsState(targetValue = max(capture.levelL, capture.levelR), label = "level")
    val live by LiveControls.state.collectAsStateWithLifecycle()
    // Only what changes the screen: the volume moves very often while dragging.
    val muted by remember { androidx.compose.runtime.derivedStateOf { live.muted } }

    // Problems come as a notice that floats over the screen (nothing under it moves): the capture
    // failing, and the PC not being found (the service gives up after a while).
    androidx.compose.runtime.LaunchedEffect(capture.errorRes) {
        capture.errorRes?.let { Notices.show(it) }
    }

    var tabIndex by rememberSaveable { mutableStateOf(0) }
    val tab = Tab.entries[tabIndex]
    var showPc by rememberSaveable { mutableStateOf(false) }

    // First run: a few steps (what it is, permissions, finding the PC). Someone who already uses the
    // app (it has the permission or a paired PC) does not see them.
    var showOnboarding by rememberSaveable {
        mutableStateOf(
            !SettingsHub.onboarded() &&
                !hasPermission(context, Manifest.permission.RECORD_AUDIO) &&
                viewModel.pcs.isEmpty(),
        )
    }
    androidx.compose.runtime.LaunchedEffect(Unit) {
        if (!showOnboarding) SettingsHub.finishOnboarding()
    }
    var permissionsTick by remember { mutableStateOf(0) }
    // How many times a permission was asked for and still is missing. After two refusals Android
    // stops showing its dialog, so then the app's own settings screen is the only way.
    var permDenials by rememberSaveable { mutableStateOf(0) }
    val onboardingLauncher = rememberLauncherForActivityResult(ActivityResultContracts.RequestMultiplePermissions()) {
        permissionsTick++
        if (requiredPermissions().any { !hasPermission(context, it) }) permDenials++
    }
    // Coming back from the settings screen: the permission rows read the new answer.
    LifecycleResumeEffect(Unit) {
        permissionsTick++
        onPauseOrDispose { }
    }

    val effects = remember {
        EffectsAvailability(
            echo = AcousticEchoCanceler.isAvailable(),
            gain = AutomaticGainControl.isAvailable(),
            stereo = AudioInputs.builtInMicCount(context) >= 2,
        )
    }
    val micDetails = remember { AudioInputs.describeMicrophones(context) }
    val version = remember {
        runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }
            .getOrNull().orEmpty()
    }

    val nearby by viewModel.nearby.collectAsStateWithLifecycle()
    // Look for PCs on the network only while the PC screen is open.
    DisposableEffect(showPc || showOnboarding) {
        if (showPc || showOnboarding) {
            viewModel.refreshPcs()
            viewModel.startDiscovery()
        }
        onDispose { viewModel.stopDiscovery() }
    }
    // The back gesture drags the PC screen away under the finger before it closes.
    val pcDrag = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    LaunchedEffect(showPc) { if (showPc) pcDrag.snapTo(0f) }
    PredictiveBackHandler(enabled = showPc) { events ->
        try {
            events.collect { pcDrag.snapTo(it.progress * BACK_FOLLOW) }
            showPc = false
        } catch (e: CancellationException) {
            scope.launch { pcDrag.animateTo(0f) }
            throw e
        }
    }

    PairingDialog(
        state = viewModel.pairing,
        onAllow = { viewModel.answerInvite(true) },
        onDeny = { viewModel.answerInvite(false) },
        onDismiss = { viewModel.dismissPairing() },
    )

    // Re-read the battery permission every time the app comes back to the foreground, so the
    // status is right after the system dialog or the settings screen closes.
    var unrestricted by remember { mutableStateOf(isUnrestricted(context)) }
    LifecycleResumeEffect(Unit) {
        unrestricted = isUnrestricted(context)
        onPauseOrDispose { }
    }

    // With the screen open, a paired PC can connect even if "Ready for the PC" is off.
    LifecycleResumeEffect(settings.ready) {
        if (!settings.ready) AppWake.start(context)
        // While the app is open the phone also tells the network it can be added from a PC (the
        // listener above, or the one of the "ready" mode, is what answers).
        viewModel.setAddingPc(true)
        onPauseOrDispose {
            viewModel.setAddingPc(false)
            AppWake.stop()
        }
    }

    // Back to the app: if "Ready" is on, make sure it is really waiting (Android may have ended the
    // service while the app was away, and the screen itself was never closed).
    LifecycleResumeEffect(settings.ready) {
        if (settings.ready && !CaptureStatus.state.value.running && hasPermission(context, Manifest.permission.RECORD_AUDIO)) {
            MicCaptureService.standby(context)
        }
        onPauseOrDispose { }
    }

    // "Ready" mode: wait quietly for the PC to ask for a connection. Runs when the app opens
    // (the microphone service may only start while the app is visible) and when the switch changes.
    var readyChecked by remember { mutableStateOf(false) }
    var askedUnrestricted by remember { mutableStateOf(false) }
    androidx.compose.runtime.LaunchedEffect(settings.ready, settings.readyUntil, settings.quietWaiting) {
        val first = !readyChecked
        readyChecked = true
        if (settings.ready) {
            if (hasPermission(context, Manifest.permission.RECORD_AUDIO)) MicCaptureService.standby(context)
            // Waiting in the background is what some makers' battery rules (Samsung's, for one) end first:
            // once, when the person turns it on, ask to let the app run unrestricted.
            if (!first && !askedUnrestricted && !isUnrestricted(context)) {
                askedUnrestricted = true
                requestUnrestricted(context)
            }
        } else if (!first && !capture.running) {
            MicCaptureService.stop(context)
        }
    }

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) {
        if (hasPermission(context, Manifest.permission.RECORD_AUDIO)) {
            MicCaptureService.start(context)
        } else {
            // Said out loud: a button that does nothing after a refusal looks broken.
            permDenials++
            Notices.show(R.string.perm_mic_needed)
        }
    }

    fun startOrRequest() {
        val missing = requiredPermissions().filter { !hasPermission(context, it) }
        val micMissing = !hasPermission(context, Manifest.permission.RECORD_AUDIO)
        when {
            missing.isEmpty() -> MicCaptureService.start(context)
            // Only the notifications are missing: the microphone works without them.
            !micMissing && permDenials >= 2 -> MicCaptureService.start(context)
            permDenials >= 2 -> {
                Notices.show(R.string.perm_mic_needed)
                openAppInfo(context)
            }
            else -> permissionLauncher.launch(missing.toTypedArray())
        }
    }

    // Saves the change and, if the capture is running, restarts it with the new settings.
    fun change(transform: (MicSettings) -> MicSettings) {
        val restart = transform(settings).needsRestartFrom(settings)
        viewModel.update(transform)
        if (capture.running && restart) MicCaptureService.start(context)
    }

    val selectedDeviceId = settings.deviceId?.takeIf { id -> viewModel.devices.any { it.id == id } }
    val autoDevice = AudioInputs.resolve(viewModel.devices, settings.copy(deviceId = null))

    val pageScroll = rememberScrollState()
    val pageModifier = Modifier
        .fillMaxSize()
        .windowInsetsPadding(
            WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal),
        )
        .verticalScroll(pageScroll)
        .padding(horizontal = 16.dp, vertical = 16.dp)

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MaterialTheme.colorScheme.background,
    ) {
        Box(modifier = Modifier.fillMaxSize()) {
            // One screen leaves, then the next comes in (no moment with both on screen).
            CompositionLocalProvider(LocalPageScroll provides pageScroll) {
                AnimatedContent(
                    targetState = tab,
                    // The pages lie side by side in the order of the dock.
                    transitionSpec = {
                        val side = if (targetState.ordinal > initialState.ordinal) 1 else -1
                        (slideInHorizontally(pageSlide) { side * it / 5 } + fadeIn(tween(200, delayMillis = 50)))
                            .togetherWith(slideOutHorizontally(pageSlide) { -side * it / 8 } + fadeOut(tween(90)))
                    },
                    label = "tab",
                ) { current ->
                    Column(
                        modifier = pageModifier,
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        when (current) {
                            Tab.HOME -> HomeTab(
                                capture = capture,
                                level = level,
                                settings = settings,
                                effects = effects,
                                link = link,
                                pcs = viewModel.pcs,
                                selectedPcId = viewModel.selectedPcId,
                                muted = muted,
                                volume = { live.volume },
                                onMutedChange = { LiveControls.setMuted(it) },
                                onVolumeChange = { LiveControls.setVolume(it) },
                                onVolumeChangeFinished = { SettingsHub.saveVolume(live.volume) },
                                onOpenPc = { showPc = true },
                                onStart = { startOrRequest() },
                                onStop = { MicCaptureService.stop(context) },
                                onSelectPc = {
                                    viewModel.selectPc(it)
                                    if (capture.running) MicCaptureService.start(context)
                                },
                                onChange = { transform -> change(transform) },
                            )

                            Tab.MICROPHONE -> MicrophoneTab(
                                settings = settings,
                                devices = viewModel.devices,
                                selectedDeviceId = selectedDeviceId,
                                autoDeviceLabel = autoDevice?.label,
                                capture = capture,
                                effects = effects,
                                micDetails = micDetails,
                                onChange = { transform -> change(transform) },
                            )

                            Tab.AUDIO -> AudioTab()

                            Tab.SETTINGS -> SettingsTab(
                                settings = settings,
                                allowed = unrestricted,
                                version = version,
                                canStereo = effects.stereo,
                                onChange = { transform -> change(transform) },
                                onAllow = { requestUnrestricted(context) },
                                onAppInfo = { openAppInfo(context) },
                                onNotificationSettings = { openNotificationSettings(context) },
                            )
                        }
                        // Room so the last card is never hidden behind the floating dock.
                        Spacer(Modifier.navigationBarsPadding().height(96.dp))
                    }
            }
            }

            FloatingDock(
                selected = tab,
                onSelect = { tabIndex = it.ordinal },
                modifier = Modifier.align(Alignment.BottomCenter),
            )

            // The first-run steps cover everything until they are finished or skipped.
            AnimatedVisibility(visible = showOnboarding, enter = fadeIn(), exit = fadeOut()) {
                val tick = permissionsTick
                Onboarding(
                    micGranted = tick >= 0 && hasPermission(context, Manifest.permission.RECORD_AUDIO),
                    notificationsGranted = tick >= 0 && (
                        android.os.Build.VERSION.SDK_INT < android.os.Build.VERSION_CODES.TIRAMISU ||
                            hasPermission(context, Manifest.permission.POST_NOTIFICATIONS)
                        ),
                    onAllow = {
                        val missing = requiredPermissions().filter { !hasPermission(context, it) }
                        if (missing.isNotEmpty()) {
                            if (permDenials >= 2) openAppInfo(context) else onboardingLauncher.launch(missing.toTypedArray())
                        }
                    },
                    found = nearby.values.toList(),
                    pairedNames = viewModel.pcs.map { it.name },
                    onScanQr = { scanQr(context) { viewModel.pairWithLink(it) } },
                    onPair = { viewModel.pairWith(it) },
                    onFindPc = {
                        SettingsHub.finishOnboarding()
                        showOnboarding = false
                        showPc = true
                    },
                    onDone = {
                        SettingsHub.finishOnboarding()
                        showOnboarding = false
                    },
                )
            }

            // The PC screen covers everything, dock included, until the person goes back.
            AnimatedVisibility(
                visible = showPc,
                enter = slideInHorizontally(pageSlide) { it / 3 } + fadeIn(tween(180)),
                exit = slideOutHorizontally(pageSlide) { it } + fadeOut(tween(220)),
            ) {
                Surface(modifier = Modifier.fillMaxSize().graphicsLayer { translationX = pcDrag.value * size.width }, color = MaterialTheme.colorScheme.background) {
                    Column(
                        modifier = pageModifier,
                        verticalArrangement = Arrangement.spacedBy(16.dp),
                    ) {
                        PcScreen(
                            link = link,
                            phoneName = viewModel.phoneName,
                            paired = viewModel.pcs,
                            selectedId = viewModel.selectedPcId,
                            nearby = nearby.values.filter { found -> viewModel.pcs.none { it.id == found.id } },
                            onlineIds = nearby.keys,
                            onBack = { showPc = false },
                            onSelect = {
                                viewModel.selectPc(it)
                                if (capture.running) MicCaptureService.start(context)
                            },
                            onForget = {
                                viewModel.forgetPc(it)
                                if (capture.running) MicCaptureService.start(context)
                            },
                            onRenamePc = { id, name ->
                                viewModel.renamePc(id, name)
                                if (capture.running) MicCaptureService.start(context)
                            },
                            onRenamePhone = {
                                viewModel.renamePhone(it)
                                if (capture.running) MicCaptureService.start(context)
                            },
                            onPair = { viewModel.pairWith(it) },
                            onScanQr = { scanQr(context) { viewModel.pairWithLink(it) } },
                        )
                    }
                }
            }

            // Over everything, the PC screen included.
            NoticeHost(modifier = Modifier.align(Alignment.TopCenter))
        }
    }
}

private fun requiredPermissions(): List<String> = buildList {
    add(Manifest.permission.RECORD_AUDIO)
    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        add(Manifest.permission.POST_NOTIFICATIONS)
    }
}

private fun hasPermission(context: Context, permission: String): Boolean =
    ContextCompat.checkSelfPermission(context, permission) == PackageManager.PERMISSION_GRANTED

private fun isUnrestricted(context: Context): Boolean =
    context.getSystemService(PowerManager::class.java)
        ?.isIgnoringBatteryOptimizations(context.packageName) == true

/**
 * Opens the small system dialog that asks to let only this app run unrestricted.
 * Falls back to the app's own info screen if the dialog is not available.
 */
private fun requestUnrestricted(context: Context) {
    try {
        context.startActivity(
            Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS)
                .setData(Uri.parse("package:${context.packageName}")),
        )
    } catch (e: ActivityNotFoundException) {
        openAppInfo(context)
    } catch (e: SecurityException) {
        openAppInfo(context)
    }
}

private fun openNotificationSettings(context: Context) {
    try {
        context.startActivity(
            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName),
        )
    } catch (e: ActivityNotFoundException) {
        openAppInfo(context)
    }
}

private fun openAppInfo(context: Context) {
    try {
        context.startActivity(
            Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS)
                .setData(Uri.parse("package:${context.packageName}")),
        )
    } catch (e: ActivityNotFoundException) {
        // No screen to open on this device; the hint on the page still applies.
    }
}
