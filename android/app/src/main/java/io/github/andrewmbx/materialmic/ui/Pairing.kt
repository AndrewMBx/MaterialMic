package io.github.andrewmbx.materialmic.ui

import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.res.stringResource
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.net.PairFail

/**
 * The pairing steps: waiting for the PC (its person says yes there), a PC that asks to pair with this
 * phone, or a failure. There is no code to compare: the PC shows this phone's name and the phone only waits.
 */
@Composable
internal fun PairingDialog(
    state: PairingUi,
    onAllow: () -> Unit,
    onDeny: () -> Unit,
    onDismiss: () -> Unit,
) {
    when (state) {
        PairingUi.Idle -> Unit

        is PairingUi.Connecting -> AlertDialog(
            onDismissRequest = {},
            title = { Text(state.pcName) },
            text = { Text(stringResource(R.string.pair_connecting)) },
            confirmButton = {},
        )

        is PairingUi.Invite -> AlertDialog(
            onDismissRequest = onDeny,
            title = { Text(state.pcName) },
            text = { Text(stringResource(R.string.pair_invite)) },
            confirmButton = {
                TextButton(onClick = onAllow) { Text(stringResource(R.string.pair_allow)) }
            },
            dismissButton = {
                TextButton(onClick = onDeny) { Text(stringResource(R.string.pair_deny)) }
            },
        )

        is PairingUi.Failed -> AlertDialog(
            onDismissRequest = onDismiss,
            title = { Text(state.pcName) },
            text = {
                Text(
                    stringResource(
                        when (state.reason) {
                            PairFail.UNREACHABLE -> R.string.pair_fail_unreachable
                            PairFail.EXPIRED -> R.string.pair_fail_expired
                            PairFail.REFUSED -> R.string.pair_fail_refused
                            PairFail.NOT_THE_PC -> R.string.pair_fail_not_pc
                            PairFail.OTHER -> R.string.pair_failed
                        },
                    ),
                )
            },
            confirmButton = {
                TextButton(onClick = onDismiss) { Text(stringResource(R.string.pair_ok)) }
            },
        )
    }
}
