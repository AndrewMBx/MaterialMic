package io.github.andrewmbx.materialmic.ui

import androidx.annotation.StringRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.scaleIn
import androidx.compose.animation.scaleOut
import androidx.compose.animation.slideInVertically
import androidx.compose.animation.slideOutVertically
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.WindowInsetsSides
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.only
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawing
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import io.github.andrewmbx.materialmic.R
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/** A short message that floats over the screen, so it never moves what is under it. */
internal data class Notice(val id: Long, @StringRes val text: Int)

internal object Notices {
    private val current = MutableStateFlow<Notice?>(null)
    val state: StateFlow<Notice?> = current.asStateFlow()
    private var counter = 0L

    /** How many notices there have been: the orb shakes whenever this goes up. */
    private val total = MutableStateFlow(0L)
    val count: StateFlow<Long> = total.asStateFlow()

    fun show(@StringRes text: Int) {
        counter += 1
        current.value = Notice(counter, text)
        total.value = counter
    }

    fun dismiss(id: Long) {
        if (current.value?.id == id) current.value = null
    }
}

/** Draws the current notice at the top: it drops in with a spring, and leaves up (or by a tap or a swipe up). */
@Composable
internal fun NoticeHost(modifier: Modifier = Modifier) {
    val current by Notices.state.collectAsStateWithLifecycle()
    // Kept after it is dismissed, so the card still has its text while it leaves.
    var last by remember { mutableStateOf<Notice?>(null) }
    LaunchedEffect(current) {
        val notice = current ?: return@LaunchedEffect
        last = notice
        Haptics.click(0.6f)
        delay(6_000)
        Notices.dismiss(notice.id)
    }
    Box(
        modifier = modifier
            .fillMaxWidth()
            .windowInsetsPadding(WindowInsets.safeDrawing.only(WindowInsetsSides.Top + WindowInsetsSides.Horizontal))
            .padding(horizontal = 16.dp, vertical = 12.dp),
        contentAlignment = Alignment.TopCenter,
    ) {
        AnimatedVisibility(
            visible = current != null,
            enter = slideInVertically(
                animationSpec = spring(dampingRatio = 0.6f, stiffness = Spring.StiffnessMediumLow),
                initialOffsetY = { -it - 80 },
            ) + scaleIn(initialScale = 0.9f, animationSpec = spring(dampingRatio = 0.6f, stiffness = Spring.StiffnessMediumLow)) +
                fadeIn(tween(120)),
            exit = slideOutVertically(tween(200)) { -it - 80 } + scaleOut(targetScale = 0.95f, animationSpec = tween(200)) + fadeOut(tween(160)),
        ) {
            val notice = current ?: last
            if (notice != null) {
                NoticeCard(notice) { Notices.dismiss(notice.id) }
            }
        }
    }
}

@Composable
private fun NoticeCard(notice: Notice, onDismiss: () -> Unit) {
    val scheme = MaterialTheme.colorScheme
    Surface(
        shape = RoundedCornerShape(28.dp),
        color = scheme.errorContainer,
        contentColor = scheme.onErrorContainer,
        shadowElevation = 6.dp,
        modifier = Modifier
            .fillMaxWidth()
            .semantics { liveRegion = LiveRegionMode.Polite }
            .pointerInput(Unit) {
                var drag = 0f
                detectVerticalDragGestures(
                    onDragStart = { drag = 0f },
                    onVerticalDrag = { _, dy -> drag += dy },
                    onDragEnd = { if (drag < -24f) onDismiss() },
                )
            }
            .clickable(onClick = onDismiss),
    ) {
        Row(
            modifier = Modifier.padding(horizontal = 18.dp, vertical = 14.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Icon(
                painter = painterResource(R.drawable.ic_error),
                contentDescription = null,
                tint = scheme.error,
                modifier = Modifier.size(28.dp),
            )
            Spacer(Modifier.width(14.dp))
            Text(
                text = stringResource(notice.text),
                style = MaterialTheme.typography.bodyMedium,
                modifier = Modifier.weight(1f),
            )
        }
    }
}
