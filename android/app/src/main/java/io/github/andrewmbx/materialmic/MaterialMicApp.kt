package io.github.andrewmbx.materialmic

import android.app.Application
import io.github.andrewmbx.materialmic.audio.LiveControls
import io.github.andrewmbx.materialmic.settings.Appearance
import io.github.andrewmbx.materialmic.settings.SettingsHub
import io.github.andrewmbx.materialmic.ui.Haptics

class MaterialMicApp : Application() {
    override fun onCreate() {
        super.onCreate()
        SettingsHub.init(this)
        io.github.andrewmbx.materialmic.audio.PcFx.init(this)
        Appearance.init(this)
        Haptics.init(this)
        LiveControls.setVolume(SettingsHub.loadVolume())
        io.github.andrewmbx.materialmic.widget.MicWidget.follow(this)
    }
}
