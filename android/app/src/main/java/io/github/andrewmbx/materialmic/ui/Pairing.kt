package io.github.andrewmbx.materialmic.ui

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.sp
import io.github.andrewmbx.materialmic.R

/** The pairing steps: connecting, "does this code match?", or a failure. */
@Composable
internal fun PairingDialog(
    state: PairingUi,
    onMatch: () -> Unit,
    onNoMatch: () -> Unit,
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

        is PairingUi.Confirm -> AlertDialog(
            onDismissRequest = onNoMatch,
            title = { Text(state.pcName) },
            text = {
                Column {
                    Text(stringResource(R.string.pair_compare))
                    Text(
                        text = state.code,
                        fontSize = 44.sp,
                        fontWeight = FontWeight.Bold,
                        color = MaterialTheme.colorScheme.primary,
                        textAlign = TextAlign.Center,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
            },
            confirmButton = {
                TextButton(onClick = onMatch) { Text(stringResource(R.string.pair_match)) }
            },
            dismissButton = {
                TextButton(onClick = onNoMatch) { Text(stringResource(R.string.pair_no_match)) }
            },
        )

        is PairingUi.Failed -> AlertDialog(
            onDismissRequest = onDismiss,
            title = { Text(state.pcName) },
            text = { Text(stringResource(R.string.pair_failed)) },
            confirmButton = {
                TextButton(onClick = onDismiss) { Text(stringResource(R.string.pair_ok)) }
            },
        )
    }
}
