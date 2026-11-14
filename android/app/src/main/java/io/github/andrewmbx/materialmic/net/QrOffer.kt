package io.github.andrewmbx.materialmic.net

/**
 * What a PC's QR code says (docs/PROTOCOL.md): where to find it, which key is its own and the
 * one-time secret that proves the phone saw the code. It arrives as a link, so the phone's camera
 * app opens Material Mic with it.
 */
class QrOffer(
    val pcId: String,
    val port: Int,
    val addrs: List<String>,
    val fingerprint: ByteArray,
    val token: ByteArray,
    val name: String,
) {
    companion object {
        /** The address the PC draws and the app claims (the website's `/p` page leads to the download). */
        const val HOST = "materialmic.pages.dev"
        private const val WEB = "https://$HOST/p#"
        private const val APP = "materialmic://p/"
        private const val VERSION = 1

        /** The offer in a link, or null if it is not a (current, whole) Material Mic code. */
        fun parse(link: String?): QrOffer? {
            val text = link?.trim() ?: return null
            val data = when {
                text.startsWith(WEB) -> text.removePrefix(WEB)
                text.startsWith(APP) -> text.removePrefix(APP)
                else -> return null
            }
            val b = try {
                data.fromB64Url()
            } catch (e: IllegalArgumentException) {
                return null
            }
            if (b.size < 20 || b[0].toInt() != VERSION) return null
            val count = b[19].toInt() and 0xFF
            val rest = 20 + count * 4
            if (count > 4 || b.size < rest + 32) return null
            val addrs = (0 until count).map { i ->
                (0 until 4).joinToString(".") { k -> (b[20 + i * 4 + k].toInt() and 0xFF).toString() }
            }
            return QrOffer(
                pcId = b.copyOfRange(1, 17).toHex(),
                port = ((b[17].toInt() and 0xFF) shl 8) or (b[18].toInt() and 0xFF),
                addrs = addrs,
                fingerprint = b.copyOfRange(rest, rest + 16),
                token = b.copyOfRange(rest + 16, rest + 32),
                name = String(b, rest + 32, b.size - rest - 32, Charsets.UTF_8),
            )
        }
    }
}
