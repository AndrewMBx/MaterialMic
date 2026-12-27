package io.github.andrewmbx.materialmic.ui

import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.foundation.ScrollState
import androidx.activity.compose.PredictiveBackHandler
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.ModalBottomSheet
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.derivedStateOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R
import kotlin.coroutines.cancellation.CancellationException
import kotlinx.coroutines.launch

/** The switch of the app: the thumb holds a check while it is on. */
@Composable
internal fun CheckSwitch(checked: Boolean, onCheckedChange: ((Boolean) -> Unit)?) {
    Switch(
        checked = checked,
        onCheckedChange = onCheckedChange,
        thumbContent = if (checked) {
            {
                Icon(
                    painter = painterResource(R.drawable.ic_check),
                    contentDescription = null,
                    modifier = Modifier.size(SwitchDefaults.IconSize),
                )
            }
        } else {
            null
        },
    )
}

/** A sheet from the bottom with option tiles: what the app uses where a menu would drop down. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
internal fun OptionSheet(onDismiss: () -> Unit, content: @Composable ColumnScope.() -> Unit) {
    ModalBottomSheet(onDismissRequest = onDismiss, containerColor = MaterialTheme.colorScheme.surfaceContainerLow) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .verticalScroll(rememberScrollState())
                .padding(horizontal = 16.dp)
                .padding(bottom = 16.dp)
                .navigationBarsPadding(),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            content = content,
        )
    }
}

/** The scrolling of the screen the pages are in. */
internal val LocalPageScroll = staticCompositionLocalOf<ScrollState?> { null }

/** How pages move: quick, with no bounce at the end. */
internal val pageSlide = spring<IntOffset>(dampingRatio = 0.9f, stiffness = Spring.StiffnessMediumLow)

/** How far a page goes under the finger on the back gesture (of its width, at a full swipe). */
internal const val BACK_FOLLOW = 0.7f

/**
 * A page and the one on top of it. The one on top comes in from the right; on the back gesture it
 * follows the finger, showing the page under it, and leaves when the finger lets go far enough.
 */
@Composable
internal fun <T> DepthPages(target: T, isDeep: (T) -> Boolean, root: T, onBack: () -> Unit, content: @Composable (T) -> Unit) {
    val deep = isDeep(target)
    val scroll = LocalPageScroll.current
    var kept by rememberSaveable { mutableIntStateOf(0) }
    var wasDeep by rememberSaveable { mutableStateOf(deep) }
    LaunchedEffect(deep) {
        if (deep != wasDeep) {
            wasDeep = deep
            if (deep) {
                kept = scroll?.value ?: 0
                scroll?.scrollTo(0)
            } else {
                scroll?.scrollTo(kept)
            }
        }
    }
    var top by remember { mutableStateOf(if (deep) target else null) }
    // Of the page on top: 0 in place, 1 gone to the right.
    val away = remember { Animatable(if (deep) 0f else 1f) }
    val scope = rememberCoroutineScope()
    val spec = spring<Float>(dampingRatio = 0.95f, stiffness = Spring.StiffnessMediumLow)
    LaunchedEffect(target) {
        if (deep) {
            top = target
            away.animateTo(0f, spec)
        } else if (top != null) {
            away.animateTo(1f, spec)
            top = null
        }
    }
    PredictiveBackHandler(enabled = deep) { events ->
        try {
            events.collect { away.snapTo(it.progress * BACK_FOLLOW) }
            onBack()
        } catch (e: CancellationException) {
            scope.launch { away.animateTo(0f, spec) }
            throw e
        }
    }
    // Only changes when the page under starts or stops showing, not at every step of the slide.
    val under by remember { derivedStateOf { away.value > 0.001f } }
    Box(Modifier.fillMaxWidth()) {
        val shown = top
        if (shown == null || under) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .graphicsLayer {
                        val gone = away.value.coerceIn(0f, 1f)
                        translationX = -(1f - gone) * size.width * 0.25f
                        alpha = 0.3f + 0.7f * gone
                    },
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) { content(root) }
        }
        if (shown != null) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .graphicsLayer { translationX = away.value * size.width }
                    .background(MaterialTheme.colorScheme.background),
                verticalArrangement = Arrangement.spacedBy(16.dp),
            ) { content(shown) }
        }
    }
}
