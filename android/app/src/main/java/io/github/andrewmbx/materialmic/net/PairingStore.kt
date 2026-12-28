package io.github.andrewmbx.materialmic.net

import android.content.Context
import android.os.Build
import org.json.JSONArray
import org.json.JSONObject

data class PairedPc(val id: String, val name: String, val key: ByteArray)

/** This phone's id and the PCs it was paired with, in SharedPreferences. */
class PairingStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences("pairing", Context.MODE_PRIVATE)

    val phoneId: String
        @Synchronized get() {
            prefs.getString(KEY_PHONE_ID, null)?.let { return it }
            val id = Crypto.randomBytes(16).toHex()
            prefs.edit().putString(KEY_PHONE_ID, id).apply()
            return id
        }

    private val resolver = context.applicationContext.contentResolver

    /**
     * The name this phone shows to PCs: what the person typed, or else the name the phone has in its
     * settings ("Galaxy S20 FE"), or else the model code.
     */
    val phoneName: String
        @Synchronized get() = prefs.getString(KEY_PHONE_NAME, null)?.takeIf { it.isNotBlank() }
            ?: deviceName()
            ?: Build.MODEL ?: "Android"

    /** The name in the phone's settings (readable without any permission), if it has one. */
    private fun deviceName(): String? = try {
        android.provider.Settings.Global.getString(resolver, "device_name")?.trim()?.takeIf { it.isNotEmpty() }?.take(40)
    } catch (e: Exception) {
        null
    }

    /** An empty name goes back to the phone model. */
    @Synchronized
    fun setPhoneName(name: String) {
        prefs.edit().putString(KEY_PHONE_NAME, name.trim().take(40)).apply()
    }

    @Synchronized
    fun pcs(): List<PairedPc> {
        val array = JSONArray(prefs.getString(KEY_PCS, "[]"))
        return (0 until array.length()).map {
            val o = array.getJSONObject(it)
            val alias = o.optString("alias", "")
            PairedPc(o.getString("id"), alias.ifBlank { o.getString("name") }, o.getString("key").fromHex())
        }
    }

    /** A name the person gave to this PC (empty: back to the name the PC itself reports). */
    @Synchronized
    fun rename(id: String, alias: String) = edit(id) { it.put("alias", alias.trim().take(40)) }

    /** The PC reported its own name (it was renamed there). A name the person chose stays. */
    @Synchronized
    fun updateName(id: String, name: String) {
        if (name.isNotBlank()) edit(id) { it.put("name", name.trim().take(40)) }
    }

    /** Where this PC was last reached (it can have moved or changed port since). */
    @Synchronized
    fun lastAddress(id: String): java.net.InetSocketAddress? {
        val host = prefs.getString("addr_host_$id", null) ?: return null
        val port = prefs.getInt("addr_port_$id", 0)
        return if (port in 1..65535) java.net.InetSocketAddress(host, port) else null
    }

    @Synchronized
    fun rememberAddress(id: String, address: java.net.InetSocketAddress) {
        prefs.edit().putString("addr_host_$id", address.hostString).putInt("addr_port_$id", address.port).apply()
    }

    @Synchronized
    fun forgetAddress(id: String) {
        prefs.edit().remove("addr_host_$id").remove("addr_port_$id").apply()
    }

    /** The Bluetooth address of the computer that turned out to be this PC. */
    @Synchronized
    fun lastBluetooth(id: String): String? = prefs.getString("bt_$id", null)

    @Synchronized
    fun rememberBluetooth(id: String, address: String) {
        prefs.edit().putString("bt_$id", address).apply()
    }

    /**
     * The port the "ready" listener used the first time. It is used again afterwards, so a PC that
     * remembers where this phone was can wake it without searching the network.
     */
    @Synchronized
    fun wakePort(): Int = prefs.getInt("wake_port", 0)

    @Synchronized
    fun rememberWakePort(port: Int) {
        if (prefs.getInt("wake_port", 0) == 0) prefs.edit().putInt("wake_port", port).apply()
    }

    private fun edit(id: String, change: (JSONObject) -> Unit) {
        val array = JSONArray(prefs.getString(KEY_PCS, "[]"))
        for (i in 0 until array.length()) {
            val o = array.getJSONObject(i)
            if (o.getString("id") == id) change(o)
        }
        prefs.edit().putString(KEY_PCS, array.toString()).apply()
    }

    @Synchronized
    fun add(pc: PairedPc) {
        val kept = rawPcs().filter { it.getString("id") != pc.id }
        // Pairing again keeps the name the person gave to this PC.
        val alias = rawPcs().firstOrNull { it.getString("id") == pc.id }?.optString("alias", "").orEmpty()
        val entry = JSONObject().put("id", pc.id).put("name", pc.name).put("key", pc.key.toHex()).put("alias", alias)
        saveRaw(kept + entry)
        prefs.edit().putString(KEY_SELECTED, pc.id).apply()
    }

    @Synchronized
    fun remove(id: String) {
        saveRaw(rawPcs().filter { it.getString("id") != id })
        if (prefs.getString(KEY_SELECTED, null) == id) prefs.edit().remove(KEY_SELECTED).apply()
    }

    @Synchronized
    fun select(id: String) {
        prefs.edit().putString(KEY_SELECTED, id).apply()
    }

    /** The PC the phone connects to: the chosen one, or the only/first one paired. */
    @Synchronized
    fun selected(): PairedPc? {
        val all = pcs()
        val id = prefs.getString(KEY_SELECTED, null)
        return all.firstOrNull { it.id == id } ?: all.firstOrNull()
    }

    private fun rawPcs(): List<JSONObject> {
        val array = JSONArray(prefs.getString(KEY_PCS, "[]"))
        return (0 until array.length()).map { array.getJSONObject(it) }
    }

    private fun saveRaw(list: List<JSONObject>) {
        val array = JSONArray()
        list.forEach { array.put(it) }
        prefs.edit().putString(KEY_PCS, array.toString()).apply()
    }

    private companion object {
        const val KEY_PHONE_ID = "phone_id"
        const val KEY_PHONE_NAME = "phone_name"
        const val KEY_PCS = "pcs"
        const val KEY_SELECTED = "selected"
    }
}
