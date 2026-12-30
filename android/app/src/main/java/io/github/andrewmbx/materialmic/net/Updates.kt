package io.github.andrewmbx.materialmic.net

import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageInstaller
import android.net.Uri
import android.os.Build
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
import java.security.MessageDigest
import io.github.andrewmbx.materialmic.BuildConfig

/** Which builds are offered: the releases, or the newest test build. */
enum class UpdateChannel { STABLE, NIGHTLY }

/** What the update check found. */
sealed interface UpdateState {
    data object Idle : UpdateState
    data object Checking : UpdateState
    data object UpToDate : UpdateState
    data class Available(val version: String) : UpdateState
    data object Failed : UpdateState
    data class Downloading(val version: String, val percent: Int) : UpdateState
    /** Handed to Android, which installs it (and may ask first). */
    data class Installing(val version: String) : UpdateState
    /** The app could not install it by itself; the browser is the way left. */
    data class InstallFailed(val version: String) : UpdateState
    /** The installed app is signed with another key: Android only takes this one after an uninstall. */
    data object OtherSignature : UpdateState
}

/**
 * Looks at the newest release on GitHub and says whether it is newer than this app. It only asks
 * GitHub for the release's name (nothing about the person or the phone is sent), at most once every
 * 12 hours by itself, or whenever the person taps the button. A tap on a newer version downloads its
 * APK, checks it against the release's checksums and hands it to Android, which installs it. Android
 * asks the first time (and always before Android 12); after that the app updates without asking.
 */
object Updates {
    private const val API = "https://api.github.com/repos/AndrewMBx/MaterialMic/releases/latest"
    const val APK_URL = "https://github.com/AndrewMBx/MaterialMic/releases/latest/download/MaterialMic.apk"
    private const val DOWNLOADS = "https://github.com/AndrewMBx/MaterialMic/releases/download"
    private const val APK_NAME = "MaterialMic.apk"
    private const val PREFS = "updates"
    private const val NIGHTLY = "nightly "
    private const val NIGHTLY_FILE = "nightly-android.txt"
    private const val EVERY_MS = 12L * 60 * 60 * 1000

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    private val current = MutableStateFlow<UpdateState>(UpdateState.Idle)
    val state: StateFlow<UpdateState> = current.asStateFlow()

    private val chosen = MutableStateFlow(UpdateChannel.STABLE)
    val channel: StateFlow<UpdateChannel> = chosen.asStateFlow()

    private fun load(context: Context) {
        val name = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString("channel", null)
        chosen.value = UpdateChannel.entries.firstOrNull { it.name == name } ?: UpdateChannel.STABLE
    }

    /** Keeps the choice and looks again, unless a download is running. */
    fun setChannel(context: Context, channel: UpdateChannel, installed: String) {
        val now = current.value
        if (now is UpdateState.Checking || now is UpdateState.Downloading || now is UpdateState.Installing) return
        context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString("channel", channel.name).apply()
        chosen.value = channel
        current.value = UpdateState.Idle
        check(context, installed)
    }

    /** Checks if it has been a while (the About page asks this when it opens). */
    fun checkIfDue(context: Context, installed: String) {
        load(context)
        val prefs = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val last = prefs.getLong("last", 0L)
        if (System.currentTimeMillis() - last < EVERY_MS && current.value !is UpdateState.Idle) return
        check(context, installed)
    }

    /** Checks now. */
    fun check(context: Context, installed: String) {
        val now = current.value
        if (now is UpdateState.Checking || now is UpdateState.Downloading || now is UpdateState.Installing) return
        val prefs = context.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        current.value = UpdateState.Checking
        load(context)
        val channel = chosen.value
        scope.launch {
            val latest = runCatching { if (channel == UpdateChannel.NIGHTLY) latestNightly() else latestTag() }.getOrNull()
            current.value = when {
                latest == null -> UpdateState.Failed
                channel == UpdateChannel.NIGHTLY && latest.removePrefix(NIGHTLY) != BuildConfig.BUILD -> UpdateState.Available(latest)
                channel == UpdateChannel.STABLE && isNewer(latest, installed) -> UpdateState.Available(latest)
                else -> UpdateState.UpToDate
            }
            if (latest != null) prefs.edit().putLong("last", System.currentTimeMillis()).apply()
        }
    }

    /** Downloads the APK of [version] and installs it. Nothing else to tap, except when Android asks. */
    fun install(context: Context, version: String) {
        if (current.value is UpdateState.Downloading) return
        val app = context.applicationContext
        current.value = UpdateState.Downloading(version, 0)
        scope.launch {
            runCatching { downloadAndCommit(app, version) }
                .onFailure { current.value = UpdateState.InstallFailed(version) }
        }
    }

    /** Opens the APK of the newest release in the browser: the way left when [install] did not work. */
    fun openDownload(context: Context) {
        runCatching {
            context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(if (chosen.value == UpdateChannel.NIGHTLY) "$DOWNLOADS/nightly/$APK_NAME" else APK_URL)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
    }

    private fun downloadAndCommit(app: Context, version: String) {
        val nightly = version.startsWith(NIGHTLY)
        val tag = if (nightly) "nightly" else "v$version"
        val expected = checkNotNull(sumFor(text("$DOWNLOADS/$tag/${if (nightly) NIGHTLY_FILE else "SHA256SUMS.txt"}"), APK_NAME))
        val installer = app.packageManager.packageInstaller
        val params = PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL)
        params.setAppPackageName(app.packageName)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            params.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED)
        }
        val id = installer.createSession(params)
        var committed = false
        try {
            installer.openSession(id).use { session ->
                val connection = open("$DOWNLOADS/$tag/$APK_NAME")
                val total = connection.contentLengthLong
                val digest = MessageDigest.getInstance("SHA-256")
                connection.inputStream.use { input ->
                    session.openWrite(APK_NAME, 0, total).use { output ->
                        val buffer = ByteArray(64 * 1024)
                        var done = 0L
                        var shown = 0
                        while (true) {
                            val read = input.read(buffer)
                            if (read < 0) break
                            output.write(buffer, 0, read)
                            digest.update(buffer, 0, read)
                            done += read
                            val percent = if (total > 0) (done * 100 / total).toInt() else 0
                            // In steps of five, so the screen is not redrawn for every piece.
                            if (percent >= shown + 5) {
                                shown = percent
                                current.value = UpdateState.Downloading(version, percent)
                            }
                        }
                        session.fsync(output)
                    }
                }
                check(digest.digest().joinToString("") { "%02x".format(it) } == expected) { "the APK does not match its checksum" }
                val status = PendingIntent.getBroadcast(
                    app,
                    id,
                    Intent(app, InstallReceiver::class.java).putExtra(InstallReceiver.VERSION, version),
                    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE,
                )
                current.value = UpdateState.Installing(version)
                session.commit(status.intentSender)
                committed = true
            }
        } finally {
            if (!committed) runCatching { installer.abandonSession(id) }
        }
    }

    private fun text(url: String): String = open(url).inputStream.bufferedReader().use { it.readText() }

    /** "nightly 0123456" for the test build on the page now. */
    private fun latestNightly(): String? = buildOf(text("$DOWNLOADS/nightly/$NIGHTLY_FILE"))?.let { NIGHTLY + it }

    /** The commit named by the "build <commit>" line of the nightly's file, shortened. */
    internal fun buildOf(info: String): String? = info.lineSequence()
        .firstOrNull { it.startsWith("build ") }
        ?.removePrefix("build ")?.trim()
        ?.takeIf { it.length >= 7 && it.all { c -> c in '0'..'9' || c in 'a'..'f' } }
        ?.take(7)

    private fun open(url: String): HttpURLConnection {
        val connection = URL(url).openConnection() as HttpURLConnection
        connection.connectTimeout = 8000
        connection.readTimeout = 20000
        connection.setRequestProperty("User-Agent", "MaterialMic-Android")
        check(connection.responseCode == 200) { "GitHub answered ${connection.responseCode}" }
        return connection
    }

    /** The checksum of [name] in the text of SHA256SUMS.txt ("<hex>  <name>" on each line). */
    internal fun sumFor(sums: String, name: String): String? = sums.lineSequence()
        .map { it.trim().split(Regex("\\s+"), limit = 2) }
        .firstOrNull { it.size == 2 && it[1].removePrefix("*") == name && it[0].length == 64 }
        ?.get(0)?.lowercase()

    /** What Android answered about the install. */
    internal fun answered(version: String, status: Int) {
        current.value = when (status) {
            PackageInstaller.STATUS_SUCCESS -> UpdateState.UpToDate
            // The person said no to Android's question: offer it again.
            PackageInstaller.STATUS_FAILURE_ABORTED -> UpdateState.Available(version)
            PackageInstaller.STATUS_FAILURE_CONFLICT -> UpdateState.OtherSignature
            else -> UpdateState.InstallFailed(version)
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

/** Hears from Android how the install of an update goes. */
class InstallReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val version = intent.getStringExtra(VERSION) ?: return
        val status = intent.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
        if (status != PackageInstaller.STATUS_PENDING_USER_ACTION) {
            Updates.answered(version, status)
            return
        }
        @Suppress("DEPRECATION")
        val ask = intent.getParcelableExtra<Intent>(Intent.EXTRA_INTENT) ?: return
        // Left in Available, a tap asks again in case Android's question was not shown or was left open.
        Updates.answered(version, PackageInstaller.STATUS_FAILURE_ABORTED)
        runCatching { context.startActivity(ask.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) }
    }

    companion object {
        const val VERSION = "version"
    }
}
