package io.github.andrewmbx.materialmic.net

import androidx.annotation.StringRes
import io.github.andrewmbx.materialmic.R

/** The short name of the way a connection goes, as the screens show it. */
@get:StringRes
val LinkVia.label: Int
    get() = when (this) {
        LinkVia.WIFI -> R.string.via_wifi
        LinkVia.USB -> R.string.via_usb
        LinkVia.BLUETOOTH -> R.string.via_bluetooth
    }
