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

    val phoneName: String get() = Build.MODEL ?: "Android"

    @Synchronized
    fun pcs(): List<PairedPc> {
        val array = JSONArray(prefs.getString(KEY_PCS, "[]"))
        return (0 until array.length()).map {
            val o = array.getJSONObject(it)
            PairedPc(o.getString("id"), o.getString("name"), o.getString("key").fromHex())
        }
    }

    @Synchronized
    fun add(pc: PairedPc) {
        val list = pcs().filter { it.id != pc.id } + pc
        save(list)
        prefs.edit().putString(KEY_SELECTED, pc.id).apply()
    }

    @Synchronized
    fun remove(id: String) {
        save(pcs().filter { it.id != id })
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

    private fun save(list: List<PairedPc>) {
        val array = JSONArray()
        list.forEach {
            array.put(JSONObject().put("id", it.id).put("name", it.name).put("key", it.key.toHex()))
        }
        prefs.edit().putString(KEY_PCS, array.toString()).apply()
    }

    private companion object {
        const val KEY_PHONE_ID = "phone_id"
        const val KEY_PCS = "pcs"
        const val KEY_SELECTED = "selected"
    }
}
