package io.github.andrewmbx.materialmic.audio

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.BatteryManager
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.ui.Notices

/**
 * Warns, once each time, when the phone gets hot or the battery gets low while the microphone is
 * sending (the two things that annoyed in other apps). Costs nothing while the phone is fine: it
 * only listens to the battery broadcast, which the system sends anyway.
 */
internal class BatteryWatch(private val context: Context, private val sending: () -> Boolean) {
    private var hotWarned = false
    private var lowWarned = false
    private var receiver: BroadcastReceiver? = null

    fun start() {
        if (receiver != null) return
        val r = object : BroadcastReceiver() {
            override fun onReceive(context: Context?, intent: Intent?) {
                if (intent != null) check(intent)
            }
        }
        receiver = r
        // The broadcast is sticky: the current state arrives right away.
        runCatching { context.registerReceiver(r, IntentFilter(Intent.ACTION_BATTERY_CHANGED)) }
    }

    fun stop() {
        receiver?.let { runCatching { context.unregisterReceiver(it) } }
        receiver = null
    }

    private fun check(intent: Intent) {
        // Tenths of a degree.
        val tenths = intent.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0)
        val level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1)
        val scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, 100).coerceAtLeast(1)
        val percent = if (level >= 0) level * 100 / scale else 100
        val status = intent.getIntExtra(BatteryManager.EXTRA_STATUS, -1)
        val charging = status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL

        // Armed again once the phone has cooled down a little / is charging or recovered.
        if (tenths <= HOT_TENTHS - 30) hotWarned = false
        if (charging || percent >= LOW_PERCENT + 5) lowWarned = false
        if (!sending()) return
        if (tenths >= HOT_TENTHS && !hotWarned) {
            hotWarned = true
            Notices.show(R.string.notice_hot)
        } else if (percent <= LOW_PERCENT && !charging && !lowWarned) {
            lowWarned = true
            Notices.show(R.string.notice_low_battery)
        }
    }

    private companion object {
        const val HOT_TENTHS = 420
        const val LOW_PERCENT = 15
    }
}
