package io.github.andrewmbx.materialmic.ui

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.expandHorizontally
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.shrinkHorizontally
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Icon
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.layout.layout
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInParent
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntOffset
import kotlin.math.roundToInt
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R

internal enum class Tab(
    @StringRes val label: Int,
    @DrawableRes val icon: Int,
) {
    HOME(R.string.tab_home, R.drawable.ic_home),
    MICROPHONE(R.string.tab_microphone, R.drawable.ic_mic),
    AUDIO(R.string.tab_audio, R.drawable.ic_tune),
    SETTINGS(R.string.tab_settings, R.drawable.ic_settings),
}

/**
 * A rounded dock that floats above the content. There is one pill, and it is part of the items' own
 * motion: as one item opens its label and the other closes, the pill is the mix of the two places,
 * so it slides and grows in the same beat. Nothing else changes color or flashes on a tap.
 */
@Composable
internal fun FloatingDock(
    selected: Tab,
    onSelect: (Tab) -> Unit,
    modifier: Modifier = Modifier,
) {
    val tabs = Tab.entries
    val motion = spring<Float>(dampingRatio = 0.82f, stiffness = Spring.StiffnessMediumLow)
    // 1 for the chosen item and 0 for the others; the two that change share the same spring, so they
    // always add up to 1.
    val open = tabs.map { animateFloatAsState(if (it == selected) 1f else 0f, motion, label = "dockOpen").value }
    // Where each item is in the row: left edge and width, in pixels (filled in as it is laid out).
    val spots = remember { FloatArray(tabs.size * 2) }
    val pill = MaterialTheme.colorScheme.secondaryContainer

    Surface(
        modifier = modifier
            .navigationBarsPadding()
            .padding(bottom = 12.dp),
        shape = CircleShape,
        color = MaterialTheme.colorScheme.surfaceContainerHigh,
        tonalElevation = 3.dp,
        shadowElevation = 10.dp,
    ) {
        Row(
            modifier = Modifier
                .padding(8.dp)
                .drawBehind {
                    var left = 0f
                    var width = 0f
                    for (i in tabs.indices) {
                        left += spots[2 * i] * open[i]
                        width += spots[2 * i + 1] * open[i]
                    }
                    drawRoundRect(
                        color = pill,
                        topLeft = Offset(left, 0f),
                        size = Size(width, size.height),
                        cornerRadius = CornerRadius(size.height / 2f),
                    )
                },
            horizontalArrangement = Arrangement.spacedBy(4.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            tabs.forEachIndexed { i, tab ->
                DockItem(
                    tab = tab,
                    open = open[i],
                    onClick = {
                        Haptics.tick(0.7f)
                        onSelect(tab)
                    },
                    modifier = Modifier.onGloballyPositioned {
                        spots[2 * i] = it.positionInParent().x
                        spots[2 * i + 1] = it.size.width.toFloat()
                    },
                )
            }
        }
    }
}

@Composable
private fun DockItem(
    tab: Tab,
    open: Float,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
) {
    val color = lerp(MaterialTheme.colorScheme.onSurfaceVariant, MaterialTheme.colorScheme.onSecondaryContainer, open.coerceIn(0f, 1f))
    val label = stringResource(tab.label)
    val source = remember { MutableInteractionSource() }
    val press = pressScale(source, 0.9f)

    Row(
        modifier = modifier
            .graphicsLayer {
                scaleX = press
                scaleY = press
            }
            .clip(CircleShape)
            .selectable(
                selected = open > 0.5f,
                interactionSource = source,
                indication = null,
                role = Role.Tab,
                onClick = onClick,
            )
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Icon(
            painter = painterResource(tab.icon),
            contentDescription = if (open > 0.5f) null else label,
            tint = color,
            modifier = Modifier.size(24.dp),
        )
        // The label is always laid out at its full width, and the item only shows the part that is
        // open, so the row grows and shrinks smoothly with the pill.
        Row(
            modifier = Modifier
                .layout { measurable, constraints ->
                    val placeable = measurable.measure(constraints.copy(minWidth = 0, maxWidth = Constraints.Infinity))
                    val width = (placeable.width * open.coerceIn(0f, 1f)).roundToInt()
                    layout(width, placeable.height) { placeable.placeRelative(0, 0) }
                }
                .clipToBounds()
                .graphicsLayer { alpha = ((open - 0.2f) / 0.8f).coerceIn(0f, 1f) },
        ) {
            Spacer(Modifier.width(8.dp))
            Text(text = label, style = MaterialTheme.typography.labelLarge, color = color, maxLines = 1, softWrap = false)
        }
    }
}
