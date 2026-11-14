package io.github.andrewmbx.materialmic.net

import java.util.Base64

fun ByteArray.toHex(): String = joinToString("") { "%02x".format(it) }

fun String.fromHex(): ByteArray = ByteArray(length / 2) { substring(it * 2, it * 2 + 2).toInt(16).toByte() }

fun ByteArray.toB64(): String = Base64.getEncoder().encodeToString(this)

fun String.fromB64(): ByteArray = Base64.getDecoder().decode(this)

/** URL-safe Base64 without padding (the form inside a QR link). */
fun String.fromB64Url(): ByteArray = Base64.getUrlDecoder().decode(this)
