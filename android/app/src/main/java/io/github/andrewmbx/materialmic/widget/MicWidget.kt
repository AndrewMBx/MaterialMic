package io.github.andrewmbx.materialmic.widget

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.widget.RemoteViews
import androidx.compose.ui.graphics.toArgb
import io.github.andrewmbx.materialmic.R
import io.github.andrewmbx.materialmic.TileLauncherActivity
import io.github.andrewmbx.materialmic.audio.CaptureStatus
import io.github.andrewmbx.materialmic.audio.MicCaptureService
import io.github.andrewmbx.materialmic.net.LinkStatus
import io.github.andrewmbx.materialmic.settings.Appearance
import io.github.andrewmbx.materialmic.ui.accentScheme
import io.github.andrewmbx.materialmic.ui.accentSeed
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.combine
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.launch

/** The home screen widget: one tap connects to the last PC, the next one disconnects. */
class MicWidget : AppWidgetProvider() {

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
        manager.updateAppWidget(ids, views(context))
    }

    companion object {
        /** Keeps the widgets showing what is going on, for as long as the app's process lives. */
        fun follow(context: Context) {
            val app = context.applicationContext
            CoroutineScope(SupervisorJob() + Dispatchers.Main).launch {
                combine(
                    CaptureStatus.state.map { it.running }.distinctUntilChanged(),
                    LinkStatus.state.map { it.pcName }.distinctUntilChanged(),
                    Appearance.state,
                ) { _, _, _ -> }.collect {
                    val manager = AppWidgetManager.getInstance(app) ?: return@collect
                    val ids = manager.getAppWidgetIds(ComponentName(app, MicWidget::class.java))
                    if (ids.isNotEmpty()) manager.updateAppWidget(ids, views(app))
                }
            }
        }

        /** Asks the home screen to take the widget (the person says yes or no). */
        fun askToPin(context: Context) {
            runCatching {
                AppWidgetManager.getInstance(context).requestPinAppWidget(ComponentName(context, MicWidget::class.java), null, null)
            }
        }

        private fun views(context: Context): RemoteViews {
            val running = CaptureStatus.state.value.running
            val look = Appearance.state.value
            val colors = accentScheme(accentSeed(context, look), dark = !running, plain = false, style = look.scheme)
            val fill = (if (running) colors.primary else colors.surfaceContainerHigh).toArgb()
            val ink = (if (running) colors.onPrimary else colors.onSurface).toArgb()
            val tap = if (running) {
                PendingIntent.getService(context, 20, MicCaptureService.stopIntent(context), PendingIntent.FLAG_IMMUTABLE)
            } else {
                val launch = Intent(context, TileLauncherActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                PendingIntent.getActivity(context, 21, launch, PendingIntent.FLAG_IMMUTABLE)
            }
            val pc = LinkStatus.state.value.pcName
            return RemoteViews(context.packageName, R.layout.widget_mic).apply {
                setInt(R.id.widget_fill, "setColorFilter", fill)
                setInt(R.id.widget_icon, "setColorFilter", ink)
                setTextViewText(R.id.widget_title, if (running && pc != null) pc else context.getString(R.string.app_name))
                setTextViewText(R.id.widget_hint, context.getString(if (running) R.string.widget_connected else R.string.widget_connect))
                setTextColor(R.id.widget_title, ink)
                setTextColor(R.id.widget_hint, ink)
                setOnClickPendingIntent(R.id.widget_root, tap)
            }
        }
    }
}
