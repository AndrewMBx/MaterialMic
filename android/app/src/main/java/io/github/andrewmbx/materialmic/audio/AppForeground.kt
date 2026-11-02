package io.github.andrewmbx.materialmic.audio

/** Whether the app's screen is showing now. The microphone may only stay on without a PC while it is. */
object AppForeground {
    @Volatile
    var visible: Boolean = false
}
