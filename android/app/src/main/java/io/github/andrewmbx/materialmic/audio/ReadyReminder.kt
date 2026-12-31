package io.github.andrewmbx.materialmic.audio

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import androidx.core.app.NotificationCompat
import io.github.andrewmbx.materialmic.MainActivity
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.settings.SettingsHub

/**
 * "Ready for the PC" is on but nothing is waiting for the PC (Android ended the app, the phone
 * restarted, the app was updated) and Android does not let the microphone service start by itself
 * from the background. Instead of leaving the switch on while nothing happens, a notice says so
 * and one tap starts waiting again.
 */
object ReadyReminder {
    private const val CHANNEL = "paused"
    private const val ID = 2

    fun post(context: Context) {
        if (!SettingsHub.settings.value.ready) return
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, context.getString(R.string.notification_channel_paused), NotificationManager.IMPORTANCE_LOW)
                .apply { setShowBadge(false) },
        )
        val open = PendingIntent.getActivity(
            context,
            10,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        // A tap on a notice's own button may start the microphone service from the background.
        val resume = PendingIntent.getForegroundService(
            context,
            11,
            MicCaptureService.standbyIntent(context),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notice: Notification = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_mic_off)
            .setContentTitle(context.getString(R.string.notification_ready_paused))
            .setContentText(context.getString(R.string.notification_ready_paused_text))
            .setContentIntent(open)
            .addAction(0, context.getString(R.string.action_resume), resume)
            .setAutoCancel(true)
            .setOnlyAlertOnce(true)
            .setSilent(true)
            .setShowWhen(false)
            .setCategory(NotificationCompat.CATEGORY_STATUS)
            .build()
        manager.notify(ID, notice)
    }

    fun cancel(context: Context) {
        context.getSystemService(NotificationManager::class.java)?.cancel(ID)
    }
}

/**
 * Android gives a microphone that was started from the background only silence (or refuses it). The
 * PC then shows the phone as connected with no sound until the app is opened, so say that, out loud:
 * this is the one notice that may pop up, and only while the app is not on the screen.
 */
object SilencedNotice {
    private const val CHANNEL = "silenced"
    private const val ID = 3

    fun post(context: Context) {
        if (AppForeground.visible) return
        val manager = context.getSystemService(NotificationManager::class.java) ?: return
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, context.getString(R.string.notification_channel_silenced), NotificationManager.IMPORTANCE_HIGH)
                .apply { setShowBadge(false) },
        )
        val open = PendingIntent.getActivity(
            context,
            12,
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP),
            PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT,
        )
        val notice: Notification = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.ic_mic_off)
            .setContentTitle(context.getString(R.string.notification_silenced))
            .setContentText(context.getString(R.string.notification_silenced_text))
            .setContentIntent(open)
            .setAutoCancel(true)
            .setOnlyAlertOnce(true)
            .setCategory(NotificationCompat.CATEGORY_STATUS)
            .build()
        manager.notify(ID, notice)
    }

    fun cancel(context: Context) {
        context.getSystemService(NotificationManager::class.java)?.cancel(ID)
    }
}

/** After a restart of the phone or an update of the app, the waiting is gone: say so (see above). */
class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent?) {
        when (intent?.action) {
            Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED -> ReadyReminder.post(context)
        }
    }
}
