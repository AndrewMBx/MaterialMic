package io.github.andrewmbx.materialmic.ui

import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.semantics.toggleableState
import androidx.compose.foundation.combinedClickable
import androidx.annotation.DrawableRes
import androidx.compose.animation.Crossfade
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.FastOutSlowInEasing
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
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
import kotlinx.coroutines.launch
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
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
import io.github.andrewmbx.materialmic.net.LinkInfoStatus
import io.github.andrewmbx.materialmic.net.LinkPhase
import io.github.andrewmbx.materialmic.net.LinkState
import io.github.andrewmbx.materialmic.net.label
import io.github.andrewmbx.materialmic.net.PairedPc
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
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
    volume: () -> Float,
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

    // The orb landing in its stand (or leaving it) is felt as well as seen, however it began. A phone
    // that connects already muted lands muted, with the bar already there; later changes get the
    // bar's animation and a feeling of their own.
    val shownMuted = connected && muted
    var wasConnected by remember { mutableStateOf(connected) }
    var wasShownMuted by remember { mutableStateOf(shownMuted) }
    LaunchedEffect(connected, shownMuted) {
        if (connected != wasConnected) {
            if (connected) Haptics.connect() else Haptics.disconnect()
        } else if (shownMuted != wasShownMuted) {
            // The bar coming in is a soft fall; going out, a step up.
            Haptics.toggle(!shownMuted)
        }
        wasConnected = connected
        wasShownMuted = shownMuted
    }

    Row(
        modifier = Modifier.fillMaxWidth(),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Box(Modifier.weight(1f)) { PageTitle(stringResource(R.string.home_title)) }
        PcChip(link = link, hasPc = pcs.isNotEmpty(), onClick = onOpenPc)
    }

    // The big card stays calm; the color is in the orb.
    val heroColor = MaterialTheme.colorScheme.surfaceContainer
    val heroText = MaterialTheme.colorScheme.onSurface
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
            val errors by Notices.count.collectAsStateWithLifecycle()
            LiveOrb(
                errorKey = errors,
                running = running,
                connected = connected,
                ready = ready,
                muted = shownMuted,
                level = if (connected) level else 0f,
                onClick = {
                    when {
                        connected -> onMutedChange(!muted)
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
                        shownMuted -> R.string.control_muted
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
                    connecting -> stringResource(R.string.link_searching, link.pcName ?: pcs.firstOrNull { it.id == selectedPcId }?.name ?: "PC")
                    shownMuted -> stringResource(R.string.hero_tap_unmute)
                    connected -> stringResource(R.string.hero_tap_mute)
                    ready -> stringResource(R.string.hero_ready_hint)
                    else -> stringResource(R.string.hero_tap_connect)
                },
                style = MaterialTheme.typography.bodyLarge,
                color = heroText.copy(alpha = 0.72f),
                textAlign = TextAlign.Center,
            )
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
            // How the link is doing; the line keeps its place when there is nothing to say.
            val info by LinkInfoStatus.state.collectAsStateWithLifecycle()
            val way = link.via?.takeIf { connected }?.let { stringResource(it.label) }
            val numbers = info?.takeIf { connected }?.let {
                stringResource(R.string.link_info, it.delayMs, it.lost, it.jitterMs)
            }
            Text(
                text = listOfNotNull(way, numbers).joinToString(" · ").ifEmpty { " " },
                style = MaterialTheme.typography.labelMedium,
                color = heroText.copy(alpha = 0.6f),
                textAlign = TextAlign.Center,
            )
        }
    }

    // Quick switches: what changes the sound, one tap away.
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        QuickTile(
            checked = muted,
            danger = true,
            icon = if (muted) R.drawable.ic_mic_off else R.drawable.ic_mic,
            label = stringResource(R.string.control_mute),
            modifier = Modifier.weight(1f),
            // Connected, the bar coming in is what vibrates (it is also felt when the PC mutes).
            haptic = !connected,
            onCheckedChange = onMutedChange,
        )
        QuickTile(
            checked = settings.noiseSuppression,
            icon = R.drawable.ic_noise,
            label = stringResource(R.string.tile_noise),
            modifier = Modifier.weight(1f),
            onCheckedChange = { value -> onChange { it.copy(noiseSuppression = value) } },
        )
        // "Ready for the PC" is a thing to leave on, so it has its place here; the echo canceler is
        // in the Microphone tab.
        var readySheet by remember { mutableStateOf(false) }
        if (readySheet) {
            OptionSheet(onDismiss = { readySheet = false }) { ReadyOptions(settings, onChange) }
        }
        QuickTile(
            checked = settings.ready,
            onLongClick = { readySheet = true },
            icon = R.drawable.ic_ready,
            label = stringResource(R.string.tile_ready),
            modifier = Modifier.weight(1f),
            onCheckedChange = { value -> onChange { it.withReady(value) } },
        )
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
 * Volume as one wide tile: a pill of color fills it from the left as far as the volume goes (the
 * volume can go above 100%). Drag anywhere on it; near 100% it sticks. A tap far away makes the fill
 * spring there and settle. A drag that starts far away first slides to the finger in a moment and then
 * follows it exactly, so it never wobbles. The height of the fill never changes.
 */
@Composable
private fun VolumeTile(volume: () -> Float, max: Float, onChange: (Float) -> Unit, onFinished: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    // Read here, so that only this tile redraws as the volume changes, not the whole screen.
    val shownVolume = volume()
    val target = (shownVolume / max).coerceIn(0f, 1f)
    val targetNow by rememberUpdatedState(target)
    // Where the finger is, set at once by the touch (it does not wait for the volume to go round).
    var finger by remember { mutableFloatStateOf(target) }
    val fraction = remember { Animatable(target) }
    // True once the finger has actually moved (a drag, not a tap).
    var moved by remember { mutableStateOf(false) }
    // Changes that do not come from a drag (a tap, or the PC changing it) spring into place.
    LaunchedEffect(target) {
        if (!moved) fraction.animateTo(target, spring(dampingRatio = 0.9f, stiffness = 420f))
    }
    LaunchedEffect(moved) {
        if (moved) {
            // From where the fill is now to the finger in about 140 ms, then exactly the finger: there is
            // nothing left chasing it, so nothing to wobble.
            val from = fraction.value
            var start = -1L
            while (true) {
                val shown = withFrameNanos { now ->
                    if (start < 0) start = now
                    val p = ((now - start) / 140_000_000f).coerceIn(0f, 1f)
                    val eased = 1f - (1f - p) * (1f - p) * (1f - p)
                    from + (finger - from) * eased
                }
                fraction.snapTo(shown)
            }
        } else {
            // The finger lifted: settle on the value without bouncing.
            fraction.animateTo(targetNow, spring(dampingRatio = 1f, stiffness = 700f))
        }
    }
    val label = stringResource(R.string.control_volume)
    val inset = 6.dp
    // The pill: it never gets narrower than it is tall (so it is round at 0), and it always has the
    // same height.
    fun DrawScope.pill(): Rect {
        val gap = inset.toPx()
        val h = size.height - 2f * gap
        val minW = size.height - 2f * gap
        // The end of the fill is where the finger is; it is round (never narrower than tall) at 0.
        val w = (size.width * fraction.value.coerceIn(0f, 1.04f) - gap).coerceIn(minW, size.width - 2f * gap)
        return Rect(gap, gap, gap + w, gap + h)
    }
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .height(76.dp)
            .clip(RoundedCornerShape(38.dp))
            .background(scheme.surfaceContainerHigh)
            .drawBehind {
                val r = pill()
                drawRoundRect(scheme.primary, r.topLeft, r.size, CornerRadius(r.height / 2f))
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
                        finger = (value / max).coerceIn(0f, 1f)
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
                        moved = true
                        set(change.position.x)
                        change.consume()
                    }
                    moved = false
                    onFinished()
                }
            }
            .semantics { contentDescription = label },
        contentAlignment = Alignment.CenterStart,
    ) {
        @Composable
        fun content(tint: Color) {
            Row(
                modifier = Modifier.fillMaxWidth().padding(horizontal = 28.dp),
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
                    text = "${(shownVolume * 100).roundToInt()}%",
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
                    val r = pill()
                    val path = Path().apply { addRoundRect(RoundRect(r, CornerRadius(r.height / 2f))) }
                    clipPath(path) { this@drawWithContent.drawContent() }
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
            FlowerDot(color = dot, turning = connected)
            Spacer(Modifier.width(8.dp))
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

/**
 * The small mark of the chip: a plain dot while nothing is connected, and a seven-lobed cookie that
 * keeps turning once the audio goes to the PC.
 */
@Composable
private fun FlowerDot(color: Color, turning: Boolean) {
    val grow by animateFloatAsState(
        targetValue = if (turning) 1f else 0f,
        animationSpec = spring(dampingRatio = 0.5f, stiffness = 200f),
        label = "flowerGrow",
    )
    var angle by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(turning) {
        if (!turning) return@LaunchedEffect
        var last = withFrameNanos { it }
        while (true) {
            val now = withFrameNanos { it }
            angle = (angle + (now - last) / 1e9f * 0.9f) % (2f * Math.PI.toFloat())
            last = now
        }
    }
    Canvas(Modifier.size(18.dp)) {
        val half = size.minDimension / 2f
        val radius = half * (0.4f + 0.16f * grow.coerceIn(0f, 1.3f))
        val depth = 0.2f * grow.coerceIn(0f, 1f)
        val path = Path()
        val steps = 96
        for (k in 0..steps) {
            val a = k.toFloat() / steps * 2f * Math.PI.toFloat()
            val r = radius * (1f - depth * 0.5f * (1f - kotlin.math.cos(7f * (a - angle))))
            val x = center.x + r * kotlin.math.cos(a)
            val y = center.y + r * kotlin.math.sin(a)
            if (k == 0) path.moveTo(x, y) else path.lineTo(x, y)
        }
        path.close()
        drawPath(path, color)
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
    haptic: Boolean = true,
    onLongClick: (() -> Unit)? = null,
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
            .combinedClickable(
                interactionSource = source,
                indication = LocalIndication.current,
                role = Role.Switch,
                onLongClick = onLongClick?.let { open ->
                    {
                        Haptics.click(0.9f)
                        open()
                    }
                },
                onClick = {
                    if (haptic) Haptics.toggle(!checked)
                    onCheckedChange(!checked)
                },
            )
            .semantics { toggleableState = ToggleableState(checked) }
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
private fun LiveOrb(errorKey: Long, running: Boolean, connected: Boolean, ready: Boolean, muted: Boolean, level: Float, onClick: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    val live = connected && !muted
    val searching = running && !connected
    // A problem makes the orb flash red and the icon shake sideways (and settle).
    val shake = remember { Animatable(0f) }
    val flash = remember { Animatable(0f) }
    val firstKey = remember { errorKey }
    LaunchedEffect(errorKey) {
        if (errorKey == firstKey) return@LaunchedEffect
        launch {
            flash.snapTo(1f)
            flash.animateTo(0f, tween(1300))
        }
        shake.snapTo(1f)
        shake.animateTo(0f, spring(dampingRatio = 0.2f, stiffness = 420f))
    }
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
    val iconColor = androidx.compose.ui.graphics.lerp(content, scheme.onErrorContainer, flash.value)
    val morph by animateFloatAsState(
        // Muted is the sun (as on the PC): the cookie is for a voice that is going out.
        targetValue = if (running && !muted) 0f else 1f,
        animationSpec = spring(dampingRatio = 0.55f, stiffness = Spring.StiffnessLow),
        label = "orbShape",
    )
    // Every change of shape adds a turn, always the same way (clockwise), so the shape never goes
    // back and forth: it only ever goes on.
    val spin = remember { Animatable(0f) }
    val firstShape = remember { running && !muted }
    var lastShape by remember { mutableStateOf(firstShape) }
    LaunchedEffect(running, muted) {
        val now = running && !muted
        if (now != lastShape) {
            lastShape = now
            spin.animateTo(spin.value + 1.4f, spring(dampingRatio = 0.7f, stiffness = Spring.StiffnessVeryLow))
        }
    }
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
    // While it looks for the PC it pulls back, further than the resting lean, like a spring being
    // wound up; when the PC answers it is let go and snaps into the stand.
    val seated by animateFloatAsState(
        targetValue = when {
            connected -> 1f
            searching -> -0.3f
            else -> 0f
        },
        animationSpec = if (connected) {
            spring(dampingRatio = 0.4f, stiffness = Spring.StiffnessMediumLow)
        } else {
            spring(dampingRatio = 1f, stiffness = 60f)
        },
        label = "orbSeat",
    )
    val squeeze = pressScale(source, 0.84f)
    // The bar counts every change (muting is one more, unmuting one more), as on the PC.
    val phase = remember { Animatable(if (muted) 1f else 0f) }
    val tilt = remember { Animatable(0f) }
    var changes by remember { mutableFloatStateOf(if (muted) 1f else 0f) }
    var wasConnected by remember { mutableStateOf(connected) }
    LaunchedEffect(muted, connected) {
        // The bar comes with the orb when the phone connects or leaves: it is part of the state, not
        // something that happened. Only a change while connected plays the animation.
        val instant = connected != wasConnected
        wasConnected = connected
        if ((changes % 2f == 1f) != muted) {
            changes += 1f
            if (instant) {
                phase.snapTo(changes)
            } else {
                launch { tilt.animateTo(0f, spring(dampingRatio = 0.22f, stiffness = 420f), initialVelocity = tilt.velocity + 4.5f) }
                phase.animateTo(changes, spring(dampingRatio = 1f, stiffness = 170f))
            }
        }
    }
    // A slow up and down while it looks for the PC (only then).
    val bob = remember { Animatable(0f) }
    LaunchedEffect(searching) {
        if (searching) {
            while (true) {
                bob.animateTo(1f, tween(1100, easing = FastOutSlowInEasing))
                bob.animateTo(0f, tween(1100, easing = FastOutSlowInEasing))
            }
        } else {
            bob.animateTo(0f, spring(dampingRatio = 1f, stiffness = 200f))
        }
    }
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
        LogoBlob(morph = morph, angle = angle.value + spin.value, color = androidx.compose.ui.graphics.lerp(container, scheme.errorContainer, flash.value))
        // The picture is 92 dp; the layer is bigger, with room around it, so the phone is not cut off
        // at the edge when it moves (the layer clips to its own bounds).
        val room = 24.dp
        Box(
            contentAlignment = Alignment.Center,
            modifier = Modifier
                .size(92.dp + room * 2)
                .graphicsLayer {
                    scaleX = squeeze
                    scaleY = squeeze
                    translationX = shake.value * 0.1f * size.width
                    // Every change shakes the icon, leaning to the side the bar is going.
                    rotationZ = tilt.value * (180f / Math.PI.toFloat())
                    compositingStrategy = CompositingStrategy.Offscreen
                }
                .drawWithContent {
                    drawContent()
                    // The muting bar grows from the lower left; unmuting takes it away through the
                    // upper right, so each change goes on the way the one before did. It cuts a gap
                    // around itself in the phone and the stand.
                    val q = phase.value.mod(2f)
                    val from = if (q <= 1f) 0f else q - 1f
                    val to = if (q <= 1f) q else 1f
                    if (to - from > 0.01f) {
                        val k = 92.dp.toPx() / 512f
                        fun at(t: Float) = Offset(
                            (93.93f + (423.93f - 93.93f) * t - 2.9f) * k,
                            (455.47f + (125.47f - 455.47f) * t - 34.5f) * k,
                        )
                        translate(room.toPx(), room.toPx()) {
                            drawLine(Color.Black, at(from), at(to), strokeWidth = 48.64f * k, cap = StrokeCap.Round, blendMode = BlendMode.Clear)
                            drawLine(iconColor, at(from), at(to), strokeWidth = 25.6f * k, cap = StrokeCap.Round)
                        }
                    }
                },
        ) {
            Icon(
                painter = painterResource(R.drawable.ic_mic_stand_large),
                contentDescription = null,
                tint = iconColor,
                modifier = Modifier.size(92.dp),
            )
            Icon(
                painter = painterResource(R.drawable.ic_mic_phone_large),
                contentDescription = null,
                tint = iconColor,
                modifier = Modifier
                    .size(92.dp)
                    .graphicsLayer {
                        // While it looks for the PC the phone floats a little higher and bobs gently; when
                        // the PC answers it is let go and snaps into the stand (seated goes to 1).
                        val lift = (1f - seated + 0.1f * bob.value).coerceIn(-0.3f, 1.5f)
                        translationY = -34f / 512f * size.height * lift
                        rotationZ = 7f * lift
                        transformOrigin = TransformOrigin(0.5f, 0.704f)
                    },
            )
        }
    }
}

