package io.github.andrewmbx.materialmic.net

import android.content.Context
import android.content.Intent
import android.net.Uri
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/** What the update check found. */
sealed interface UpdateState {
    data object Idle : UpdateState
    data object Checking : UpdateState
    data object UpToDate : UpdateState
    data class Available(val version: String) : UpdateState
    data object Failed : UpdateState
}

/**
 * Looks at the newest release on GitHub and says whether it is newer than this app. It only asks
 * GitHub for the release's name (nothing about the person or the phone is sent), at most once every
 * 12 hours by itself, or whenever the person taps the button. Installing stays with Android: the
 * button opens the APK of the release and the system asks to install it.
 */
object Updates {
    private const val API = "https://api.github.com/repos/AndrewMBx/MaterialMic/releases/latest"
    const val APK_URL = "https://github.com/AndrewMBx/MaterialMic/releases/latest/download/MaterialMic.apk"
    private const val PREFS = "updates"
    private const val EVERY_MS = 12L * 60 * 60 * 1000

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val current = MutableStateFlow<UpdateState>(UpdateState.Idle)
    val state: StateFlow<UpdateState> = current.asStateFlow()

    /** Checks if it has been a while (the About page asks this when it opens). */
    fun checkIfDue(context: Context, installed: String) {
        val prefs = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val last = prefs.getLong("last", 0L)
        if (System.currentTimeMillis() - last < EVERY_MS && current.value !is UpdateState.Idle) return
        check(context, installed)
    }

    /** Checks now. */
    fun check(context: Context, installed: String) {
        if (current.value is UpdateState.Checking) return
        val prefs = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        current.value = UpdateState.Checking
        scope.launch {
            val latest = runCatching { latestTag() }.getOrNull()
            current.value = when {
                latest == null -> UpdateState.Failed
                isNewer(latest, installed) -> UpdateState.Available(latest)
                else -> UpdateState.UpToDate
            }
            if (latest != null) prefs.edit().putLong("last", System.currentTimeMillis()).apply()
        }
    }

    /** Opens the APK of the newest release: the browser downloads it and Android asks to install. */
    fun openDownload(context: Context) {
        runCatching {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(APK_URL)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }

    /** The tag of the newest release ("0.1.0"), "" when there is no release yet, null when it could not be asked. */
    private fun latestTag(): String? {
        val connection = URL(API).openConnection() as HttpURLConnection
        try {
            connection.connectTimeout = 8000
            connection.readTimeout = 8000
            connection.setRequestProperty("Accept", "application/vnd.github+json")
            connection.setRequestProperty("User-Agent", "MaterialMic-Android")
            return when (connection.responseCode) {
                200 -> JSONObject(connection.inputStream.bufferedReader().use { it.readText() })
                    .optString("tag_name").removePrefix("v")
                404 -> "" // no (stable) release published yet
                else -> null
            }
        } finally {
            connection.disconnect()
        }
    }

    /**
     * "0.1.0" > "0.0.58". A build suffix such as "-debug" is ignored, but a pre-release ("0.1.0-rc7") is older than
     * the release with the same number. An empty tag is never newer.
     */
    internal fun isNewer(latest: String, installed: String): Boolean {
        fun parts(v: String) = v.removePrefix("v").substringBefore('-').split('.').map { it.toIntOrNull() ?: 0 }
        fun preRelease(v: String) = v.substringAfter('-', "").let { it.isNotEmpty() && !it.startsWith("debug") }
        if (latest.isBlank()) return false
        val a = parts(latest)
        val b = parts(installed)
        for (i in 0 until maxOf(a.size, b.size)) {
            val x = a.getOrElse(i) { 0 }
            val y = b.getOrElse(i) { 0 }
            if (x != y) return x > y
        }
        return preRelease(installed) && !preRelease(latest)
    }
}
