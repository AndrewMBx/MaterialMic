package io.github.andrewmbx.materialmic.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.animateDpAsState
import androidx.compose.animation.core.Spring
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.DpOffset
import androidx.compose.material3.MenuDefaults
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.rotate
import androidx.compose.ui.platform.LocalUriHandler
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.net.FoundPc
import io.github.andrewmbx.materialmic.net.LinkPhase
import io.github.andrewmbx.materialmic.net.LinkState
import io.github.andrewmbx.materialmic.net.label
import io.github.andrewmbx.materialmic.net.LinkVia
import io.github.andrewmbx.materialmic.net.PairedPc

private const val AUTHOR_URL = "https://yoursit.ee/andrewmb"

/**
 * Connect (or disconnect) with one tap. Next to it, a second button is joined to it: an arrow
 * that opens a dropdown with the paired PCs (the chosen one has a check) and "Pair a new device"
 * at the end. With no PC paired, the whole button is "Pair a PC". The two halves have small
 * corners where they meet.
 */
@Composable
internal fun ConnectSplitButton(
    running: Boolean,
    connected: Boolean,
    pcs: List<PairedPc>,
    selectedId: String?,
    onConnect: () -> Unit,
    onDisconnect: () -> Unit,
    onSelect: (String) -> Unit,
    onPairNew: () -> Unit,
) {
    var open by remember { mutableStateOf(false) }
        val outer = 28.dp
    val inner = 6.dp
    val leading = if (pcs.isEmpty()) {
        RoundedCornerShape(outer)
    } else {
        RoundedCornerShape(topStart = outer, bottomStart = outer, topEnd = inner, bottomEnd = inner)
    }
    // The arrow's button is a round one while it is pressed or its menu is open: its inner side
    // opens up (with a spring) to match the outer.
    val trailSource = remember { MutableInteractionSource() }
    val trailPressed by trailSource.collectIsPressedAsState()
    val trailInner by animateDpAsState(
        targetValue = if (open || trailPressed) outer else inner,
        animationSpec = spring(dampingRatio = 0.55f, stiffness = Spring.StiffnessMediumLow),
        label = "arrowShape",
    )
    val trailing = RoundedCornerShape(topStart = trailInner, bottomStart = trailInner, topEnd = outer, bottomEnd = outer)
    val turn by animateFloatAsState(targetValue = if (open) 180f else 0f, label = "arrow")
    val full = Modifier.fillMaxHeight()

    if (running) {
        // Connected (or looking): one wide button to end it. Choosing another PC makes no sense now.
        val scheme = MaterialTheme.colorScheme
        FilledTonalButton(
            onClick = onDisconnect,
            shape = RoundedCornerShape(outer),
            colors = if (connected) {
                ButtonDefaults.filledTonalButtonColors(containerColor = scheme.errorContainer, contentColor = scheme.onErrorContainer)
            } else {
                ButtonDefaults.filledTonalButtonColors()
            },
            modifier = Modifier
                .fillMaxWidth()
                .height(60.dp),
        ) {
            Text(stringResource(if (connected) R.string.action_stop else R.string.action_cancel))
        }
        return
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .height(60.dp),
        horizontalArrangement = Arrangement.spacedBy(3.dp),
    ) {
        when {
            pcs.isEmpty() -> Button(onClick = onPairNew, shape = leading, modifier = full.weight(1f)) {
                Icon(painterResource(R.drawable.ic_add), contentDescription = null, modifier = Modifier.size(20.dp))
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.pc_pair_first))
            }
            else -> Button(onClick = onConnect, shape = leading, modifier = full.weight(1f)) {
                Icon(painterResource(R.drawable.ic_mic), contentDescription = null, modifier = Modifier.size(22.dp))
                Spacer(Modifier.width(8.dp))
                Text(stringResource(R.string.action_start))
            }
        }
        if (pcs.isNotEmpty()) {
            Box(full) {
                val glyph: @Composable () -> Unit = {
                    Icon(
                        painter = painterResource(R.drawable.ic_expand),
                        contentDescription = stringResource(R.string.pc_choose),
                        modifier = Modifier.rotate(turn),
                    )
                }
                val click: () -> Unit = {
                    Haptics.tick(0.6f)
                    open = true
                }
                val sizeMod = Modifier
                    .width(60.dp)
                    .fillMaxHeight()
                Button(onClick = click, shape = trailing, contentPadding = PaddingValues(0.dp), interactionSource = trailSource, modifier = sizeMod) { glyph() }
                val scheme = MaterialTheme.colorScheme
                DropdownMenu(
                    expanded = open,
                    onDismissRequest = { open = false },
                    shape = RoundedCornerShape(28.dp),
                    containerColor = scheme.surfaceContainerHigh,
                    tonalElevation = 3.dp,
                    shadowElevation = 8.dp,
                    offset = DpOffset(0.dp, 8.dp),
                ) {
                    pcs.forEach { pc ->
                        val chosen = pc.id == selectedId
                        DropdownMenuItem(
                            text = { Text(pc.name, fontWeight = if (chosen) FontWeight.SemiBold else FontWeight.Normal) },
                            leadingIcon = { Icon(painterResource(R.drawable.ic_computer), contentDescription = null) },
                            trailingIcon = if (chosen) {
                                { Icon(painterResource(R.drawable.ic_check), contentDescription = null) }
                            } else {
                                null
                            },
                            colors = MenuDefaults.itemColors(
                                textColor = if (chosen) scheme.onSecondaryContainer else scheme.onSurface,
                                leadingIconColor = if (chosen) scheme.onSecondaryContainer else scheme.onSurfaceVariant,
                                trailingIconColor = scheme.onSecondaryContainer,
                            ),
                            modifier = Modifier
                                .padding(horizontal = 8.dp, vertical = 2.dp)
                                .clip(RoundedCornerShape(20.dp))
                                .background(if (chosen) scheme.secondaryContainer else Color.Transparent),
                            onClick = {
                                Haptics.click(0.6f)
                                open = false
                                onSelect(pc.id)
                            },
                        )
                    }
                    HorizontalDivider(modifier = Modifier.padding(horizontal = 20.dp, vertical = 4.dp), color = scheme.outlineVariant)
                    DropdownMenuItem(
                        text = { Text(stringResource(R.string.pc_add)) },
                        leadingIcon = { Icon(painterResource(R.drawable.ic_add), contentDescription = null) },
                        colors = MenuDefaults.itemColors(textColor = scheme.primary, leadingIconColor = scheme.primary),
                        modifier = Modifier
                            .padding(horizontal = 8.dp, vertical = 2.dp)
                            .clip(RoundedCornerShape(20.dp)),
                        onClick = {
                            Haptics.tick(0.7f)
                            open = false
                            onPairNew()
                        },
                    )
                }
            }
        }
    }
}

/** The devices screen, opened from the button on Home: this phone, my PCs, PCs on the network. */
@Composable
internal fun PcScreen(
    link: LinkState,
    phoneName: String,
    paired: List<PairedPc>,
    selectedId: String?,
    nearby: List<FoundPc>,
    onlineIds: Set<String>,
    onBack: () -> Unit,
    onSelect: (String) -> Unit,
    onForget: (String) -> Unit,
    onRenamePc: (String, String) -> Unit,
    onRenamePhone: (String) -> Unit,
    onPair: (FoundPc) -> Unit,
    onScanQr: () -> Unit,
) {
    var renamingPhone by remember { mutableStateOf(false) }
    var renamingPc by remember { mutableStateOf<PairedPc?>(null) }
    var forgetting by remember { mutableStateOf<PairedPc?>(null) }

    Row(verticalAlignment = Alignment.CenterVertically) {
        IconButton(onClick = onBack) {
            Icon(painterResource(R.drawable.ic_back), stringResource(R.string.action_back))
        }
        PageTitle(stringResource(R.string.devices_title))
    }

    // This phone.
    DeviceCard(
        icon = R.drawable.ic_phone,
        title = phoneName,
        status = stringResource(R.string.this_phone),
        statusColor = MaterialTheme.colorScheme.onSurfaceVariant,
        highlighted = false,
        onClick = { renamingPhone = true },
    ) {
        IconButton(onClick = { renamingPhone = true }) {
            Icon(painterResource(R.drawable.ic_edit), stringResource(R.string.action_rename))
        }
    }

    paired.forEach { pc ->
        val mine = link.pcId == pc.id
        val connected = mine && link.phase == LinkPhase.CONNECTED
        val trying = mine && (link.phase == LinkPhase.SEARCHING || link.phase == LinkPhase.CONNECTING)
        val status = when {
            connected -> stringResource(R.string.pc_status_connected) +
                link.via?.let { " · " + stringResource(it.label) }.orEmpty()
            trying -> stringResource(R.string.pc_status_searching)
            pc.id in onlineIds -> stringResource(R.string.pc_online)
            else -> stringResource(R.string.pc_status_offline)
        }
        DeviceCard(
            icon = R.drawable.ic_computer,
            title = pc.name,
            status = status,
            statusColor = if (connected) {
                MaterialTheme.colorScheme.primary
            } else {
                MaterialTheme.colorScheme.onSurfaceVariant
            },
            highlighted = pc.id == selectedId,
            onClick = { onSelect(pc.id) },
        ) {
            IconButton(onClick = { renamingPc = pc }) {
                Icon(painterResource(R.drawable.ic_edit), stringResource(R.string.action_rename))
            }
            IconButton(onClick = { forgetting = pc }) {
                Icon(painterResource(R.drawable.ic_delete), stringResource(R.string.pc_forget))
            }
        }
    }

    SectionCard(title = stringResource(R.string.add_pc_title)) {
        Text(
            text = stringResource(R.string.add_pc_hint),
            style = MaterialTheme.typography.bodyMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        FilledTonalButton(onClick = onScanQr) { Text(stringResource(R.string.add_pc_scan)) }
    }

    SectionCard(title = stringResource(R.string.pc_nearby)) {
        if (nearby.isEmpty()) {
            Text(
                text = stringResource(R.string.pc_none_nearby),
                style = MaterialTheme.typography.bodyMedium,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
        }
        nearby.forEach { pc ->
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text(
                    text = when (pc.via) {
                        LinkVia.WIFI -> pc.name
                        LinkVia.USB -> "${pc.name} · USB"
                        LinkVia.BLUETOOTH -> "${pc.name} · Bluetooth"
                    },
                    style = MaterialTheme.typography.bodyLarge,
                    modifier = Modifier.weight(1f),
                )
                FilledTonalButton(onClick = { onPair(pc) }) { Text(stringResource(R.string.pc_pair)) }
            }
        }
    }

    if (renamingPhone) {
        RenameDialog(
            title = stringResource(R.string.rename_phone),
            initial = phoneName,
            onConfirm = {
                renamingPhone = false
                onRenamePhone(it)
            },
            onDismiss = { renamingPhone = false },
        )
    }
    renamingPc?.let { pc ->
        RenameDialog(
            title = stringResource(R.string.rename_pc),
            initial = pc.name,
            onConfirm = {
                renamingPc = null
                onRenamePc(pc.id, it)
            },
            onDismiss = { renamingPc = null },
        )
    }
    forgetting?.let { pc ->
        AlertDialog(
            onDismissRequest = { forgetting = null },
            title = { Text(stringResource(R.string.pc_forget_title, pc.name)) },
            text = { Text(stringResource(R.string.pc_forget_text)) },
            confirmButton = {
                TextButton(onClick = {
                    forgetting = null
                    onForget(pc.id)
                }) { Text(stringResource(R.string.pc_forget)) }
            },
            dismissButton = {
                TextButton(onClick = { forgetting = null }) { Text(stringResource(R.string.action_cancel)) }
            },
        )
    }
}

/** One device: round icon, name, a line of status, and its buttons. Tapping it chooses it. */
@Composable
private fun DeviceCard(
    icon: Int,
    title: String,
    status: String,
    statusColor: androidx.compose.ui.graphics.Color,
    highlighted: Boolean,
    onClick: () -> Unit,
    actions: @Composable () -> Unit,
) {
    val container by animateColorAsState(
        targetValue = if (highlighted) {
            MaterialTheme.colorScheme.secondaryContainer
        } else {
            MaterialTheme.colorScheme.surfaceContainerHigh
        },
        label = "deviceCard",
    )
    Card(
        onClick = onClick,
        modifier = Modifier.fillMaxWidth(),
        shape = MaterialTheme.shapes.extraLarge,
        colors = CardDefaults.cardColors(containerColor = container),
    ) {
        Row(
            modifier = Modifier.padding(start = 16.dp, top = 12.dp, bottom = 12.dp, end = 8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Box(
                modifier = Modifier
                    .size(48.dp)
                    .clip(CircleShape)
                    .background(
                        if (highlighted) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.surfaceContainerHighest,
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Icon(
                    painter = painterResource(icon),
                    contentDescription = null,
                    tint = if (highlighted) MaterialTheme.colorScheme.onPrimary else MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
            Spacer(Modifier.width(16.dp))
            Column(modifier = Modifier.weight(1f)) {
                Text(text = title, style = MaterialTheme.typography.titleMedium, maxLines = 1)
                Text(text = status, style = MaterialTheme.typography.bodyMedium, color = statusColor, maxLines = 1)
            }
            actions()
        }
    }
}

@Composable
private fun RenameDialog(
    title: String,
    initial: String,
    onConfirm: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var text by remember { mutableStateOf(initial) }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = text,
                    onValueChange = { text = it.take(40) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Text(
                    text = stringResource(R.string.rename_hint),
                    style = MaterialTheme.typography.bodyMedium,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
            }
        },
        confirmButton = {
            TextButton(onClick = { onConfirm(text.trim()) }) { Text(stringResource(R.string.action_save)) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.action_cancel)) }
        },
    )
}

/** "Made with ♥ by AndrewMB", the name opens the author's page. */
@Composable
internal fun CreditLine(modifier: Modifier = Modifier) {
    val uri = LocalUriHandler.current
    Row(modifier = modifier, verticalAlignment = Alignment.CenterVertically) {
        val style = MaterialTheme.typography.bodyMedium
        Text(
            text = stringResource(R.string.credit_with) + " ",
            style = style,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Icon(
            painter = painterResource(R.drawable.ic_heart),
            contentDescription = null,
            tint = MaterialTheme.colorScheme.error,
            modifier = Modifier.size(16.dp),
        )
        Text(
            text = " " + stringResource(R.string.credit_by) + " ",
            style = style,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Text(
            text = "AndrewMB",
            style = style,
            color = MaterialTheme.colorScheme.primary,
            textDecoration = TextDecoration.Underline,
            modifier = Modifier.clickable { runCatching { uri.openUri(AUTHOR_URL) } },
        )
    }
}
