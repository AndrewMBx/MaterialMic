package io.github.andrewmbx.materialmic.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.slideInHorizontally
import androidx.compose.animation.slideOutHorizontally
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import io.github.andrewmbx.materialmic.R

/**
 * The first time the app opens: what it is, the permissions it needs and how to find the PC. Three
 * short steps, with the brand's shape turning on the first. It can be skipped at any point.
 */
@Composable
internal fun Onboarding(
    micGranted: Boolean,
    notificationsGranted: Boolean,
    onAllow: () -> Unit,
    onFindPc: () -> Unit,
    onDone: () -> Unit,
) {
    var step by rememberSaveable { mutableIntStateOf(0) }
    BackHandler(enabled = step > 0) { step-- }
    val last = 2
    Surface(modifier = Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .statusBarsPadding()
                .navigationBarsPadding()
                .padding(horizontal = 24.dp, vertical = 16.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.End) {
                TextButton(onClick = onDone) { Text(stringResource(R.string.onboard_skip)) }
            }
            AnimatedContent(
                targetState = step,
                modifier = Modifier.weight(1f),
                transitionSpec = {
                    val forward = targetState > initialState
                    (fadeIn(tween(200, delayMillis = 80)) + slideInHorizontally(tween(260)) { if (forward) it / 5 else -it / 5 })
                        .togetherWith(fadeOut(tween(80)) + slideOutHorizontally(tween(200)) { if (forward) -it / 8 else it / 8 })
                },
                label = "onboardingStep",
            ) { page ->
                Column(
                    modifier = Modifier.fillMaxSize(),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.Center,
                ) {
                    when (page) {
                        0 -> {
                            TurningShape()
                            Spacer(Modifier.height(32.dp))
                            Title(R.string.onboard_welcome_title)
                            Body(R.string.onboard_welcome_desc)
                        }
                        1 -> {
                            Title(R.string.onboard_perm_title)
                            Body(R.string.onboard_perm_desc)
                            Spacer(Modifier.height(24.dp))
                            OptionGroup {
                                item { shape ->
                                    ActionOption(
                                        shape = shape,
                                        icon = R.drawable.ic_mic,
                                        title = stringResource(R.string.onboard_mic),
                                        subtitle = stringResource(if (micGranted) R.string.onboard_allowed else R.string.onboard_mic_why),
                                        highlight = micGranted,
                                        onClick = onAllow,
                                    )
                                }
                                item { shape ->
                                    ActionOption(
                                        shape = shape,
                                        icon = R.drawable.ic_bell,
                                        title = stringResource(R.string.onboard_notif),
                                        subtitle = stringResource(if (notificationsGranted) R.string.onboard_allowed else R.string.onboard_notif_why),
                                        highlight = notificationsGranted,
                                        onClick = onAllow,
                                    )
                                }
                            }
                        }
                        else -> {
                            Box(
                                modifier = Modifier
                                    .size(96.dp)
                                    .clip(CircleShape)
                                    .background(MaterialTheme.colorScheme.primaryContainer),
                                contentAlignment = Alignment.Center,
                            ) {
                                Icon(
                                    painter = painterResource(R.drawable.ic_computer),
                                    contentDescription = null,
                                    tint = MaterialTheme.colorScheme.onPrimaryContainer,
                                    modifier = Modifier.size(44.dp),
                                )
                            }
                            Spacer(Modifier.height(32.dp))
                            Title(R.string.onboard_pc_title)
                            Body(R.string.onboard_pc_desc)
                        }
                    }
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp), modifier = Modifier.padding(vertical = 16.dp)) {
                repeat(last + 1) { i ->
                    Box(
                        Modifier
                            .size(if (i == step) 24.dp else 8.dp, 8.dp)
                            .clip(CircleShape)
                            .background(if (i == step) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.outlineVariant),
                    )
                }
            }
            Button(
                onClick = { if (step < last) step++ else onFindPc() },
                modifier = Modifier
                    .fillMaxWidth()
                    .height(56.dp),
            ) {
                Text(stringResource(if (step < last) R.string.onboard_next else R.string.onboard_find))
            }
        }
    }
}

@Composable
private fun Title(res: Int) {
    Text(
        text = stringResource(res),
        style = MaterialTheme.typography.headlineMedium,
        fontWeight = FontWeight.Bold,
        textAlign = TextAlign.Center,
    )
    Spacer(Modifier.height(12.dp))
}

@Composable
private fun Body(res: Int) {
    Text(
        text = stringResource(res),
        style = MaterialTheme.typography.bodyLarge,
        color = MaterialTheme.colorScheme.onSurfaceVariant,
        textAlign = TextAlign.Center,
    )
}

/** The brand's cookie turning slowly, always the same way. */
@Composable
private fun TurningShape() {
    val turn = rememberInfiniteTransition(label = "onboardingShape")
    val angle by turn.animateFloat(
        initialValue = 0f,
        targetValue = (2 * Math.PI).toFloat(),
        animationSpec = infiniteRepeatable(tween(16_000, easing = LinearEasing), RepeatMode.Restart),
        label = "onboardingAngle",
    )
    Box(Modifier.size(168.dp)) {
        LogoBlob(morph = 0f, angle = angle, color = MaterialTheme.colorScheme.primary)
    }
}
