package io.github.andrewmbx.materialmic.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp

/**
 * A row of joined buttons where the chosen one is a full pill, the same as on the PC. The others keep
 * small corners where they touch, and every button squeezes a little while pressed.
 */
@Composable
internal fun PillChoice(labels: List<String>, selected: Int, onSelect: (Int) -> Unit, modifier: Modifier = Modifier) {
    Row(
        modifier = modifier.fillMaxWidth().height(48.dp),
        horizontalArrangement = Arrangement.spacedBy(4.dp),
    ) {
        labels.forEachIndexed { index, label ->
            PillCell(
                label = label,
                on = index == selected,
                first = index == 0,
                last = index == labels.lastIndex,
                onClick = { if (index != selected) onSelect(index) },
            )
        }
    }
}

@Composable
private fun RowScope.PillCell(label: String, on: Boolean, first: Boolean, last: Boolean, onClick: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val pressed by source.collectIsPressedAsState()
    val t by animateFloatAsState(if (on) 1f else 0f, spring(dampingRatio = 1f, stiffness = 600f), label = "pill")
    val squeeze by animateFloatAsState(if (pressed) 1f else 0f, spring(dampingRatio = 1f, stiffness = 900f), label = "pillPress")
    val full = 24.dp
    val inner = (8.dp + (full - 8.dp) * t) * (1f - 0.5f * squeeze)
    val shape = RoundedCornerShape(
        topStart = if (first) full else inner,
        topEnd = if (last) full else inner,
        bottomEnd = if (last) full else inner,
        bottomStart = if (first) full else inner,
    )
    val colors = MaterialTheme.colorScheme
    Box(
        modifier = Modifier
            .weight(1f)
            .fillMaxHeight()
            .clip(shape)
            .background(lerp(colors.secondaryContainer, colors.primary, t))
            .clickable(interactionSource = source, indication = LocalIndication.current, role = Role.RadioButton) {
                if (!on) Haptics.tick(0.5f)
                onClick()
            },
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.labelLarge,
            fontWeight = FontWeight.SemiBold,
            maxLines = 1,
            overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis,
            textAlign = androidx.compose.ui.text.style.TextAlign.Center,
            modifier = Modifier.padding(horizontal = 8.dp),
            color = lerp(colors.onSecondaryContainer, colors.onPrimary, t),
        )
    }
}
