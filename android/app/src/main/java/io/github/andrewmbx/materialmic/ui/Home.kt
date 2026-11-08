package io.github.andrewmbx.materialmic.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.audio.CaptureState
import io.github.andrewmbx.materialmic.audio.LiveControls
import io.github.andrewmbx.materialmic.audio.MicSettings
import io.github.andrewmbx.materialmic.net.LinkPhase
import io.github.andrewmbx.materialmic.net.LinkState
import io.github.andrewmbx.materialmic.net.PairedPc
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import kotlinx.coroutines.delay
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.roundToInt

/**
 * Home: a living shape that is the mute button, who the audio goes to, quick switches and volume.
 * Like the receiver on the PC, it is one soft shape that turns while the phone is sending and
 * becomes a pointed, still one when it is not.
 */
@Composable
internal fun HomeTab(
    capture: CaptureState,
    level: Float,
    settings: MicSettings,
    effects: EffectsAvailability,
    link: LinkState,
    pcs: List<PairedPc>,
    selectedPcId: String?,
    muted: Boolean,
    volume: Float,
    onMutedChange: (Boolean) -> Unit,
    onVolumeChange: (Float) -> Unit,
    onVolumeChangeFinished: () -> Unit,
    onOpenPc: () -> Unit,
    onStart: () -> Unit,
    onStop: () -> Unit,
    onSelectPc: (String) -> Unit,
    onChange: ((MicSettings) -> MicSettings) -> Unit,
) {
    val running = capture.running
    // "On" means the PC has it: until it answers, the phone is only looking for it.
    val connected = running && link.phase == LinkPhase.CONNECTED
    val connecting = running && !connected
    val ready = !running && settings.ready
    val live = connected && !muted

    // The orb landing in its stand (or leaving it) is felt as well as seen, however it began.
    var wasConnected by remember { mutableStateOf(connected) }
    LaunchedEffect(connected) {
        if (connected != wasConnected) {
            if (connected) Haptics.connect() else Haptics.disconnect()
            wasConnected = connected
        }
    }

    // After a while of looking, say what usually is wrong instead of searching in silence.
    var lost by remember { mutableStateOf(false) }
    LaunchedEffect(connecting) {
        lost = false
        if (connecting) {
            delay(10_000)
            lost = true
        }
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) { PageTitle(stringResource(R.string.home_title)) }
        PcChip(link = link, hasPc = pcs.isNotEmpty(), onClick = onOpenPc)
    }

    val heroColor by animateColorAsState(
        targetValue = if (live) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainerHigh,
        label = "heroColor",
    )
    val heroText = if (live) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurface
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(40.dp),
        colors = CardDefaults.cardColors(containerColor = heroColor),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 20.dp, vertical = 24.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
            verticalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            LiveOrb(
                running = running,
                connected = connected,
                ready = ready,
                muted = muted,
                level = if (connected) level else 0f,
                onClick = {
                    when {
                        connected -> {
                            Haptics.toggle(muted)
                            onMutedChange(!muted)
                        }
                        connecting -> {
                            Haptics.click(0.5f)
                            onStop()
                        }
                        else -> {
                            Haptics.click(0.5f)
                            onStart()
                        }
                    }
                },
            )
            Spacer(Modifier.height(10.dp))
            Text(
                text = stringResource(
                    when {
                        connecting -> R.string.status_connecting
                        connected && muted -> R.string.control_muted
                        connected -> R.string.notification_live
                        ready -> R.string.hero_ready
                        else -> R.string.status_stopped
                    },
                ),
                style = MaterialTheme.typography.headlineMedium,
                fontWeight = FontWeight.Bold,
                color = heroText,
                textAlign = TextAlign.Center,
            )
            Text(
                text = when {
                    connecting && lost -> stringResource(R.string.link_not_found)
                    connecting -> stringResource(R.string.link_searching, link.pcName ?: pcs.firstOrNull { it.id == selectedPcId }?.name ?: "PC")
                    connected && muted -> stringResource(R.string.hero_tap_unmute)
                    connected -> stringResource(R.string.hero_tap_mute)
                    ready -> stringResource(R.string.hero_ready_hint)
                    else -> stringResource(R.string.hero_tap_connect)
                },
                style = MaterialTheme.typography.bodyLarge,
                color = if (connecting && lost) MaterialTheme.colorScheme.error else heroText.copy(alpha = 0.72f),
                textAlign = TextAlign.Center,
            )
            capture.errorRes?.let { error ->
                Text(
                    text = stringResource(error),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.error,
                    textAlign = TextAlign.Center,
                )
            }
            Spacer(Modifier.height(10.dp))
            ConnectSplitButton(
                running = running,
                connected = connected,
                pcs = pcs,
                selectedId = selectedPcId,
                onConnect = onStart,
                onDisconnect = onStop,
                onSelect = onSelectPc,
                onPairNew = onOpenPc,
            )
        }
    }

    // Quick switches: what changes the sound, one tap away.
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        QuickTile(
            checked = muted && connected,
            danger = true,
            icon = if (muted && connected) R.drawable.ic_mic_off else R.drawable.ic_mic,
            label = stringResource(R.string.control_mute),
            modifier = Modifier.weight(1f),
            onCheckedChange = onMutedChange,
        )
        QuickTile(
            checked = settings.noiseSuppression,
            icon = R.drawable.ic_noise,
            label = stringResource(R.string.tile_noise),
            modifier = Modifier.weight(1f),
            onCheckedChange = { value -> onChange { it.copy(noiseSuppression = value) } },
        )
        if (effects.echo) {
            QuickTile(
                checked = settings.echoCancellation,
                icon = R.drawable.ic_echo,
                label = stringResource(R.string.tile_echo),
                modifier = Modifier.weight(1f),
                onCheckedChange = { value -> onChange { it.copy(echoCancellation = value) } },
            )
        }
        if (effects.gain) {
            QuickTile(
                checked = settings.autoGain,
                icon = R.drawable.ic_gain,
                label = stringResource(R.string.tile_gain),
                modifier = Modifier.weight(1f),
                onCheckedChange = { value -> onChange { it.copy(autoGain = value) } },
            )
        }
    }

    VolumeTile(volume = volume, max = LiveControls.MAX_VOLUME, onChange = onVolumeChange, onFinished = onVolumeChangeFinished)
}

/**
 * Volume as one wide tile: the color fills from the left as far as the volume goes, and a thin mark
 * shows 100% (the volume can go above it). Drag anywhere on it; near 100% it sticks.
 */
@Composable
private fun VolumeTile(volume: Float, max: Float, onChange: (Float) -> Unit, onFinished: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val fraction by animateFloatAsState(
        targetValue = (volume / max).coerceIn(0f, 1f),
        animationSpec = spring(dampingRatio = 0.9f, stiffness = Spring.StiffnessMedium),
        label = "volumeFill",
    )
    val label = stringResource(R.string.control_volume)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(76.dp)
            .clip(RoundedCornerShape(28.dp))
            .background(scheme.surfaceContainerHigh)
            .drawBehind {
                drawRect(scheme.primary, size = androidx.compose.ui.geometry.Size(size.width * fraction, size.height))
                val mark = size.width / max
                drawLine(
                    color = scheme.onSurfaceVariant.copy(alpha = 0.35f),
                    start = androidx.compose.ui.geometry.Offset(mark, size.height * 0.28f),
                    end = androidx.compose.ui.geometry.Offset(mark, size.height * 0.72f),
                    strokeWidth = 2.dp.toPx(),
                    cap = androidx.compose.ui.graphics.StrokeCap.Round,
                )
            }
            .pointerInput(max) {
                awaitEachGesture {
                    val down = awaitFirstDown()
                    var lastStep = Int.MIN_VALUE
                    var snapped = false
                    fun set(x: Float) {
                        var v = (x / size.width * max).coerceIn(0f, max)
                        val atSnap = abs(v - 1f) < 0.05f
                        if (atSnap) v = 1f
                        val value = (v * 100f).roundToInt() / 100f
                        // A mark at every 5%, a firmer one at every 25%, a thud at 100% and at the ends.
                        val step = (value * 20f).roundToInt()
                        if (atSnap && !snapped) {
                            Haptics.limit()
                        } else if (!atSnap && (value <= 0f || value >= max) && step != lastStep) {
                            Haptics.limit()
                        } else if (!atSnap && step != lastStep && lastStep != Int.MIN_VALUE) {
                            Haptics.step(step, 5)
                        }
                        snapped = atSnap
                        lastStep = step
                        onChange(value)
                    }
                    set(down.position.x)
                    drag(down.id) { change ->
                        set(change.position.x)
                        change.consume()
                    }
                    onFinished()
                }
            }
            .semantics { contentDescription = label },
        contentAlignment = Alignment.CenterStart,
    ) {
        @Composable
        fun content(tint: Color) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Icon(
                    painter = painterResource(R.drawable.ic_volume),
                    contentDescription = null,
                    tint = tint,
                    modifier = Modifier.size(26.dp),
                )
                Spacer(Modifier.width(14.dp))
                Text(
                    text = label,
                    style = MaterialTheme.typography.titleMedium,
                    color = tint,
                    modifier = Modifier.weight(1f),
                )
                Text(
                    text = "${(volume * 100).roundToInt()}%",
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                    color = tint,
                )
            }
        }
        // The text is drawn twice: in the usual color over the empty part and in the color made for
        // the fill over the filled part, so it can be read on both.
        content(scheme.onSurface)
        Box(
            modifier = Modifier
                .matchParentSize()
                .drawWithContent {
                    clipRect(right = size.width * fraction) { this@drawWithContent.drawContent() }
                },
            contentAlignment = Alignment.CenterStart,
        ) { content(scheme.onPrimary) }
    }
}

/** The pill at the top: which PC this is about; filled while the audio is going to it. */
@Composable
private fun PcChip(link: LinkState, hasPc: Boolean, onClick: () -> Unit) {
    val connected = link.phase == LinkPhase.CONNECTED
    val container by animateColorAsState(
        targetValue = if (connected) MaterialTheme.colorScheme.primaryContainer else MaterialTheme.colorScheme.surfaceContainerHigh,
        label = "chipColor",
    )
    val content = if (connected) MaterialTheme.colorScheme.onPrimaryContainer else MaterialTheme.colorScheme.onSurfaceVariant
    val dot = when (link.phase) {
        LinkPhase.CONNECTED -> MaterialTheme.colorScheme.primary
        LinkPhase.OFF -> MaterialTheme.colorScheme.outline
        else -> MaterialTheme.colorScheme.tertiary
    }
    val label = when {
        !hasPc -> stringResource(R.string.link_no_pc)
        link.pcName != null && link.phase != LinkPhase.OFF -> link.pcName
        else -> stringResource(R.string.tab_pc)
    }
    val source = remember { MutableInteractionSource() }
    val scale = pressScale(source)
    Surface(
        onClick = onClick,
        shape = CircleShape,
        color = container,
        contentColor = content,
        interactionSource = source,
        modifier = Modifier.graphicsLayer {
            scaleX = scale
            scaleY = scale
        },
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(Modifier.size(8.dp).background(dot, CircleShape))
            Spacer(Modifier.width(10.dp))
            Text(
                text = label,
                style = MaterialTheme.typography.labelLarge,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                modifier = Modifier.widthIn(max = 150.dp),
            )
            Spacer(Modifier.width(8.dp))
            Icon(painterResource(R.drawable.ic_computer), contentDescription = stringResource(R.string.tab_pc), modifier = Modifier.size(18.dp))
        }
    }
}

/** A switch as a big rounded tile: its corners tighten and its color fills in when it is on. */
@Composable
private fun QuickTile(
    checked: Boolean,
    @DrawableRes icon: Int,
    label: String,
    modifier: Modifier = Modifier,
    danger: Boolean = false,
    onCheckedChange: (Boolean) -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val container by animateColorAsState(
        targetValue = when {
            !checked -> scheme.surfaceContainerHigh
            danger -> scheme.errorContainer
            else -> scheme.primaryContainer
        },
        label = "tileColor",
    )
    val content by animateColorAsState(
        targetValue = when {
            !checked -> scheme.onSurfaceVariant
            danger -> scheme.onErrorContainer
            else -> scheme.onPrimaryContainer
        },
        label = "tileContent",
    )
    val radius: Dp by animateDpAsState(
        targetValue = if (checked) 18.dp else 32.dp,
        animationSpec = spring(dampingRatio = 0.6f, stiffness = Spring.StiffnessMediumLow),
        label = "tileRadius",
    )
    val source = remember { MutableInteractionSource() }
    val scale = pressScale(source)
    Column(
        modifier = modifier
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(RoundedCornerShape(radius))
            .background(container)
            .toggleable(
                value = checked,
                interactionSource = source,
                indication = LocalIndication.current,
                role = Role.Switch,
                onValueChange = { value ->
                    Haptics.toggle(value)
                    onCheckedChange(value)
                },
            )
            .padding(vertical = 14.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        OptionBadge(icon, on = checked, danger = danger)
        Text(text = label, style = MaterialTheme.typography.labelMedium, color = content, maxLines = 1)
    }
}

/** A small spring that shrinks something while it is pressed and lets it back with a little bounce. */
@Composable
internal fun pressScale(source: InteractionSource, pressedScale: Float = 0.94f): Float {
    val pressed by source.collectIsPressedAsState()
    val scale by animateFloatAsState(
        targetValue = if (pressed) pressedScale else 1f,
        animationSpec = spring(dampingRatio = 0.5f, stiffness = Spring.StiffnessMedium),
        label = "press",
    )
    return scale
}

/**
 * The logo's shape, big. Connected and sending: the cookie turns slowly and swells with the voice.
 * Looking for the PC: the cookie turns, but the phone is still out of its stand. Muted: it stops,
 * in the error color. Ready for the PC: the sun turns very slowly. Off: the sun rests. (A spring
 * takes it from one shape to the other and settles the turn on the next eighth of a turn.)
 */
@Composable
private fun LiveOrb(running: Boolean, connected: Boolean, ready: Boolean, muted: Boolean, level: Float, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val live = connected && !muted
    val searching = running && !connected
    val container by animateColorAsState(
        targetValue = when {
            live -> scheme.primary
            connected -> scheme.errorContainer
            searching || ready -> scheme.secondaryContainer
            else -> scheme.surfaceContainerHighest
        },
        label = "orbColor",
    )
    val content by animateColorAsState(
        targetValue = when {
            live -> scheme.onPrimary
            connected -> scheme.onErrorContainer
            searching || ready -> scheme.onSecondaryContainer
            else -> scheme.onSurfaceVariant
        },
        label = "orbIcon",
    )
    val morph by animateFloatAsState(
        targetValue = if (running) 0f else 1f,
        animationSpec = spring(dampingRatio = 0.55f, stiffness = Spring.StiffnessLow),
        label = "orbShape",
    )
    // Radians per second: the cookie while sending or looking, the sun very slowly while ready.
    val rate = when {
        live -> 0.6f
        searching -> 0.9f
        ready -> 0.12f
        else -> 0f
    }
    val angle = remember { Animatable(0f) }
    // Turns only while there is something to say, and costs nothing otherwise. When it stops it
    // glides to a resting place.
    LaunchedEffect(rate) {
        if (rate > 0f) {
            var last = withFrameNanos { it }
            while (true) {
                val now = withFrameNanos { it }
                angle.snapTo(angle.value + (now - last) / 1_000_000_000f * rate)
                last = now
            }
        } else {
            val step = LogoShapes.REST_STEP
            val target = ceil((angle.value + 0.25f) / step) * step
            angle.animateTo(target, spring(dampingRatio = 0.7f, stiffness = Spring.StiffnessLow))
        }
    }
    val source = remember { MutableInteractionSource() }
    val scale = pressScale(source, 0.95f)
    // Like the receiver: the phone sits in its stand while connected; when it is not, it is lifted
    // out and leans. Connecting drops it in with a little bounce (and the shape swells with it).
    val seated by animateFloatAsState(
        targetValue = if (connected) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.4f, stiffness = Spring.StiffnessMediumLow),
        label = "orbSeat",
    )
    val squeeze = pressScale(source, 0.84f)
    val swell = 1f + (seated - 1f).coerceAtLeast(0f) * 0.35f
    Box(
        modifier = Modifier
            .size(200.dp)
            .graphicsLayer {
                scaleX = scale * swell * (1f + 0.05f * level)
                scaleY = scale * swell * (1f + 0.05f * level)
            }
            .clickable(interactionSource = source, indication = null, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center,
    ) {
        LogoBlob(morph = morph, angle = angle.value, color = container)
        Box(
            modifier = Modifier
                .size(92.dp)
                .graphicsLayer {
                    scaleX = squeeze
                    scaleY = squeeze
                },
        ) {
            Crossfade(targetState = connected && muted, label = "orbIconState") { slashed ->
                if (slashed) {
                    Icon(
                        painter = painterResource(R.drawable.ic_mic_off_large),
                        contentDescription = null,
                        tint = content,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Box(Modifier.fillMaxSize()) {
                        Icon(
                            painter = painterResource(R.drawable.ic_mic_stand_large),
                            contentDescription = null,
                            tint = content,
                            modifier = Modifier.fillMaxSize(),
                        )
                        Icon(
                            painter = painterResource(R.drawable.ic_mic_phone_large),
                            contentDescription = null,
                            tint = content,
                            modifier = Modifier
                                .fillMaxSize()
                                .graphicsLayer {
                                    val away = 1f - seated
                                    translationY = -34f / 512f * size.height * away
                                    rotationZ = 7f * away
                                    transformOrigin = TransformOrigin(0.5f, 0.704f)
                                },
                        )
                    }
                }
            }
        }
    }
}
