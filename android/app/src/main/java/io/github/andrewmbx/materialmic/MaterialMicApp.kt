package io.github.andrewmbx.materialmic

import android.app.Application
import io.github.andrewmbx.materialmic.audio.LiveControls
import io.github.andrewmbx.materialmic.settings.Appearance
import io.github.andrewmbx.materialmic.settings.SettingsHub

class MaterialMicApp : Application() {
    override fun onCreate() {
        super.onCreate()
        SettingsHub.init(this)
        Appearance.init(this)
        LiveControls.setVolume(SettingsHub.loadVolume())
    }
}
