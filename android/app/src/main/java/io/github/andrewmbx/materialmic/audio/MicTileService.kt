package io.github.andrewmbx.materialmic.audio

import androidx.annotation.RequiresApi
import android.graphics.drawable.Icon
import android.content.Context
import android.content.ComponentName
import android.app.StatusBarManager
import android.app.PendingIntent
import android.content.Intent
import android.os.Build
import android.service.quicksettings.Tile
import android.service.quicksettings.TileService
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.TileLauncherActivity
import io.github.andrewmbx.materialmic.net.LinkStatus
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.launch

/** Quick settings tile: tap to connect to the last PC, tap again to disconnect. */
class MicTileService : TileService() {

    private var scope: CoroutineScope? = null
    private var job: Job? = null

    override fun onStartListening() {
        super.onStartListening()
        val s = CoroutineScope(Dispatchers.Main)
        scope = s
        job = s.launch {
            combine(CaptureStatus.state, LinkStatus.state) { capture, link -> capture.running to link.pcName }
                .collect { (running, pc) -> render(running, pc) }
        }
    }

    override fun onStopListening() {
        scope?.cancel()
        scope = null
        job = null
        super.onStopListening()
    }

    override fun onClick() {
        super.onClick()
        if (CaptureStatus.state.value.running) {
            try {
                MicCaptureService.stop(this)
            } catch (e: Exception) {
                // The service is already gone.
            }
            return
        }
        val launch = Intent(this, TileLauncherActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 0, launch, PendingIntent.FLAG_IMMUTABLE))
        } else {
            @Suppress("DEPRECATION")
            startActivityAndCollapse(launch)
        }
    }

    private fun render(running: Boolean, pcName: String?) {
        val tile = qsTile ?: return
        tile.state = if (running) Tile.STATE_ACTIVE else Tile.STATE_INACTIVE
        tile.label = getString(R.string.app_name)
        tile.subtitle = if (running) pcName ?: getString(R.string.tile_on) else getString(R.string.tile_off)
        tile.updateTile()
    }

    companion object {
        /** Android 13 and later can ask the person to put the button in the quick menu. */
        @RequiresApi(33)
        fun askToAdd(context: Context) {
            runCatching {
                context.getSystemService(StatusBarManager::class.java).requestAddTileService(
                    ComponentName(context, MicTileService::class.java),
                    context.getString(R.string.app_name),
                    Icon.createWithResource(context, R.drawable.ic_mic),
                    context.mainExecutor,
                ) { }
            }
        }
    }
}
