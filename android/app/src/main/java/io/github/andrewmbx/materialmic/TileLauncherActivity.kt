package io.github.andrewmbx.materialmic

import android.Manifest
import android.app.Activity
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import io.github.andrewmbx.materialmic.audio.MicCaptureService
import io.github.andrewmbx.materialmic.net.PairingStore

/**
 * Opened by the quick settings tile for a split second: Android only lets the microphone start
 * while the app is on screen, so this invisible screen starts it and closes. Without a paired PC
 * or the microphone permission it opens the app instead, so the person can set that up.
 */
class TileLauncherActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val allowed = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        if (allowed && PairingStore(this).pcs().isNotEmpty()) {
            MicCaptureService.start(this)
        } else {
            startActivity(Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        }
        finish()
    }
}
