package io.github.andrewmbx.materialmic.ui

import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.background
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.dp

/**
 * A group of options as a list of soft tiles, one under the other with a thin gap: the first and
 * last have big rounded corners on the outside, the ones between have small corners. Each item
 * gets its shape from here.
 */
internal class OptionGroupScope {
    val items = mutableListOf<@Composable (Shape) -> Unit>()
    fun item(content: @Composable (Shape) -> Unit) {
        items += content
    }
}

@Composable
internal fun OptionGroup(title: String? = null, content: OptionGroupScope.() -> Unit) {
    val scope = OptionGroupScope().apply(content)
    if (scope.items.isEmpty()) return
    Column(verticalArrangement = Arrangement.spacedBy(3.dp)) {
        if (title != null) {
            Text(
                text = title,
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.primary,
                modifier = Modifier.padding(start = 12.dp, top = 4.dp, bottom = 4.dp),
            )
        }
        val last = scope.items.lastIndex
        scope.items.forEachIndexed { index, item ->
            val big = 28.dp
            val small = 8.dp
            item(
                RoundedCornerShape(
                    topStart = if (index == 0) big else small,
                    topEnd = if (index == 0) big else small,
                    bottomStart = if (index == last) big else small,
                    bottomEnd = if (index == last) big else small,
                ),
            )
        }
    }
}

/** The round-ish badge in front of an option: the logo's cookie when it is on, its sun when off. */
@Composable
internal fun OptionBadge(@DrawableRes icon: Int, on: Boolean, modifier: Modifier = Modifier) {
    val scheme = MaterialTheme.colorScheme
    val morph by animateFloatAsState(
        targetValue = if (on) 0f else 1f,
        animationSpec = spring(dampingRatio = 0.6f, stiffness = Spring.StiffnessLow),
        label = "badgeShape",
    )
    val container by animateColorAsState(
        targetValue = if (on) scheme.primary else scheme.surfaceContainerHighest,
        label = "badgeColor",
    )
    val content by animateColorAsState(
        targetValue = if (on) scheme.onPrimary else scheme.onSurfaceVariant,
        label = "badgeIcon",
    )
    Box(
        modifier = modifier
            .size(44.dp)
            .clip(LogoShape(morph))
            .background(container),
        contentAlignment = Alignment.Center,
    ) {
        Icon(painterResource(icon), contentDescription = null, tint = content, modifier = Modifier.size(22.dp))
    }
}

@Composable
private fun OptionBody(
    @DrawableRes icon: Int,
    on: Boolean,
    title: String,
    subtitle: String?,
    trailing: @Composable () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        OptionBadge(icon, on)
        Spacer(Modifier.width(16.dp))
        Column(modifier = Modifier.weight(1f)) {
            Text(text = title, style = MaterialTheme.typography.titleMedium)
            if (subtitle != null) {
                Text(
                    text = subtitle,
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        }
        Spacer(Modifier.width(12.dp))
        trailing()
    }
}

/** One option that is a switch. */
@Composable
internal fun SwitchOption(
    shape: Shape,
    @DrawableRes icon: Int,
    title: String,
    subtitle: String? = null,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    val source = remember { MutableInteractionSource() }
    val scale = pressScale(source, 0.98f)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(shape)
            .background(MaterialTheme.colorScheme.surfaceContainerHigh)
            .toggleable(
                value = checked,
                interactionSource = source,
                indication = LocalIndication.current,
                role = Role.Switch,
                onValueChange = onCheckedChange,
            ),
    ) {
        OptionBody(icon, checked, title, subtitle) {
            Switch(checked = checked, onCheckedChange = null)
        }
    }
}

/** One option out of several: the chosen one fills with the accent color and shows a check. */
@Composable
internal fun ChoiceOption(
    shape: Shape,
    @DrawableRes icon: Int,
    title: String,
    subtitle: String? = null,
    selected: Boolean,
    onClick: () -> Unit,
) {
    val scheme = MaterialTheme.colorScheme
    val container by animateColorAsState(
        targetValue = if (selected) scheme.secondaryContainer else scheme.surfaceContainerHigh,
        label = "choiceColor",
    )
    val source = remember { MutableInteractionSource() }
    val scale = pressScale(source, 0.98f)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(shape)
            .background(container)
            .selectable(
                selected = selected,
                interactionSource = source,
                indication = LocalIndication.current,
                role = Role.RadioButton,
                onClick = onClick,
            ),
    ) {
        OptionBody(icon, selected, title, subtitle) {
            if (selected) {
                Icon(
                    painter = painterResource(io.github.andrewmbx.materialmic.R.drawable.ic_check),
                    contentDescription = null,
                    tint = scheme.onSecondaryContainer,
                    modifier = Modifier.size(24.dp),
                )
            } else {
                Spacer(Modifier.size(24.dp))
            }
        }
    }
}

/** One option that does something when tapped (opens a screen, asks for a permission). */
@Composable
internal fun ActionOption(
    shape: Shape,
    @DrawableRes icon: Int,
    title: String,
    subtitle: String? = null,
    highlight: Boolean = false,
    onClick: () -> Unit,
    trailing: @Composable () -> Unit = {},
) {
    val source = remember { MutableInteractionSource() }
    val scale = pressScale(source, 0.98f)
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .graphicsLayer {
                scaleX = scale
                scaleY = scale
            }
            .clip(shape)
            .background(MaterialTheme.colorScheme.surfaceContainerHigh)
            .clickable(interactionSource = source, indication = LocalIndication.current, role = Role.Button, onClick = onClick),
    ) {
        OptionBody(icon, highlight, title, subtitle, trailing)
    }
}

/** A tile with only text and, if needed, something under it (e.g. the chips of the time limit). */
@Composable
internal fun OptionExtra(shape: Shape, content: @Composable () -> Unit) {
    Box(
        modifier = Modifier
            .fillMaxWidth()
            .clip(shape)
            .background(MaterialTheme.colorScheme.surfaceContainerHigh)
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) { content() }
}
