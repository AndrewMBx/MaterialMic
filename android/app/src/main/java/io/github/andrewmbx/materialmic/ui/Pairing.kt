package io.github.andrewmbx.materialmic.ui

import androidx.compose.animation.core.Spring
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilledTonalButton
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
import androidx.compose.ui.draw.scale
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.net.PairFail

/**
 * The pairing steps, as one card that pops in over the app: a PC that asks to pair with this phone
 * (allow or decline), waiting for the PC's person to accept there, or what went wrong. There is no
 * code to compare: the card shows the PC's name, which is what the person decides on.
 */
@Composable
internal fun PairingDialog(
    state: PairingUi,
    onAllow: () -> Unit,
    onDeny: () -> Unit,
    onDismiss: () -> Unit,
) {
    if (state == PairingUi.Idle) return
    val name = when (state) {
        is PairingUi.Connecting -> state.pcName
        is PairingUi.Invite -> state.pcName
        is PairingUi.Failed -> state.pcName
        PairingUi.Idle -> ""
    }
    val failed = state is PairingUi.Failed
    Dialog(
        onDismissRequest = when (state) {
            is PairingUi.Invite -> onDeny
            is PairingUi.Failed -> onDismiss
            else -> ({})
        },
        properties = DialogProperties(
            dismissOnBackPress = state !is PairingUi.Connecting,
            dismissOnClickOutside = false,
        ),
    ) {
        // The card pops in with a little spring.
        var shown by remember { mutableStateOf(false) }
        LaunchedEffect(Unit) { shown = true }
        val pop by animateFloatAsState(
            targetValue = if (shown) 1f else 0.86f,
            animationSpec = spring(dampingRatio = Spring.DampingRatioMediumBouncy, stiffness = Spring.StiffnessMediumLow),
            label = "pairingPop",
        )
        Surface(
            modifier = Modifier.scale(pop),
            shape = RoundedCornerShape(36.dp),
            color = MaterialTheme.colorScheme.surfaceContainerHigh,
            tonalElevation = 6.dp,
        ) {
            Column(
                modifier = Modifier.padding(start = 28.dp, end = 28.dp, top = 32.dp, bottom = 24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
            ) {
                // The brand's shape with what the card is about on it.
                Box(modifier = Modifier.size(104.dp), contentAlignment = Alignment.Center) {
                    LogoBlob(
                        morph = 0f,
                        angle = 0f,
                        color = if (failed) MaterialTheme.colorScheme.errorContainer else MaterialTheme.colorScheme.primaryContainer,
                    )
                    Icon(
                        painter = painterResource(if (failed) R.drawable.ic_error else R.drawable.ic_computer),
                        contentDescription = null,
                        tint = if (failed) MaterialTheme.colorScheme.onErrorContainer else MaterialTheme.colorScheme.onPrimaryContainer,
                        modifier = Modifier.size(40.dp),
                    )
                }
                Spacer(Modifier.height(20.dp))
                Text(
                    text = name,
                    style = MaterialTheme.typography.headlineSmall,
                    fontWeight = FontWeight.Bold,
                    textAlign = TextAlign.Center,
                    maxLines = 2,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    text = stringResource(
                        when (state) {
                            is PairingUi.Invite -> R.string.pair_invite
                            is PairingUi.Connecting -> R.string.pair_connecting
                            is PairingUi.Failed -> when (state.reason) {
                                PairFail.UNREACHABLE -> R.string.pair_fail_unreachable
                                PairFail.EXPIRED -> R.string.pair_fail_expired
                                PairFail.REFUSED -> R.string.pair_fail_refused
                                PairFail.NOT_THE_PC -> R.string.pair_fail_not_pc
                                PairFail.OTHER -> R.string.pair_failed
                            }
                            PairingUi.Idle -> R.string.pair_failed
                        },
                    ),
                    style = MaterialTheme.typography.bodyLarge,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    textAlign = TextAlign.Center,
                )
                Spacer(Modifier.height(28.dp))
                when (state) {
                    is PairingUi.Invite -> Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        FilledTonalButton(
                            onClick = onDeny,
                            modifier = Modifier
                                .weight(1f)
                                .height(52.dp),
                        ) { Text(stringResource(R.string.pair_deny)) }
                        Button(
                            onClick = onAllow,
                            modifier = Modifier
                                .weight(1f)
                                .height(52.dp),
                        ) { Text(stringResource(R.string.pair_allow)) }
                    }

                    is PairingUi.Connecting -> CircularProgressIndicator(
                        modifier = Modifier.size(40.dp),
                        color = MaterialTheme.colorScheme.primary,
                    )

                    is PairingUi.Failed -> Button(
                        onClick = onDismiss,
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(52.dp),
                    ) { Text(stringResource(R.string.pair_ok)) }

                    PairingUi.Idle -> Unit
                }
            }
        }
    }
}
