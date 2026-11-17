package io.github.andrewmbx.materialmic.audio

import android.content.Context
import android.os.Handler
import android.os.HandlerThread
import io.github.andrewmbx.materialmic.settings.SettingsStore
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.abs

/** A ready-made voice: what it sets (the same ones the PC has). */
private class Voice(val gains: List<Float>, val hpHz: Float, val comp: Float, val gateMargin: Float?)

private val VOICES = listOf(
    Voice(listOf(-3f, -2f, 0f, 3f, 2f), 80f, 0.35f, null),
    Voice(listOf(2f, -2f, 0f, 2.5f, 1.5f), 70f, 0.6f, null),
    Voice(listOf(-4f, -1f, 0f, 2f, -3f), 110f, 0.5f, 9f),
    Voice(listOf(-5f, -2f, 0f, 2f, -2f), 120f, 0.5f, 12f),
)

/**
 * The audio treatment of this microphone. It is kept here, on the phone, because the voice is the
 * phone's: whichever PC it is connected to just does the treatment with these settings.
 */
data class PcFxState(
    val on: Boolean = true,
    val strength: Float = 1f,
    val hp: Boolean = false,
    val hpHz: Float = 90f,
    val eqOn: Boolean = false,
    /** The five equalizer gains in dB, or null when the PC's bands were made in its advanced page. */
    val eq: List<Float>? = List(5) { 0f },
    val gate: Boolean = false,
    val gateDb: Float = -50f,
    val gateAuto: Boolean = false,
    val gateMargin: Float = 9f,
    val comp: Boolean = false,
    val compAmt: Float = 0.4f,
) {
    /** The ready-made voice these settings are (0 to 3), or -1. */
    val voice: Int
        get() = VOICES.indexOfFirst { v ->
            eqOn && eq != null && eq.zip(v.gains).all { (a, b) -> abs(a - b) < 0.05f } &&
                hp && abs(hpHz - v.hpHz) < 0.5f && comp && abs(compAmt - v.comp) < 0.01f &&
                gate == (v.gateMargin != null) &&
                (v.gateMargin == null || (gateAuto && abs(gateMargin - v.gateMargin) < 0.1f))
        }

    fun withVoice(i: Int): PcFxState {
        val v = VOICES.getOrNull(i) ?: return PcFxState(on = on, strength = strength)
        return PcFxState(
            on = on,
            strength = strength,
            hp = true,
            hpHz = v.hpHz,
            eqOn = true,
            eq = v.gains,
            gate = v.gateMargin != null,
            gateAuto = v.gateMargin != null,
            gateMargin = v.gateMargin ?: 9f,
            comp = true,
            compAmt = v.comp,
        )
    }

    fun toJson(): JSONObject = JSONObject()
        .put("on", on).put("strength", strength.toDouble())
        .put("hp", hp).put("hp_hz", hpHz.toDouble())
        .put("eq_on", eqOn).put("eq", eq?.let { g -> JSONArray(g.map { it.toDouble() }) } ?: JSONObject.NULL)
        .put("gate", gate).put("gate_db", gateDb.toDouble()).put("gate_auto", gateAuto).put("gate_margin", gateMargin.toDouble())
        .put("comp", comp).put("comp_amt", compAmt.toDouble())

    companion object {
        /** From a message or what was saved; what it does not say stays as in [base]. */
        fun from(m: JSONObject, base: PcFxState): PcFxState {
            fun f(k: String, d: Float) = if (m.has(k) && !m.isNull(k)) m.optDouble(k, d.toDouble()).toFloat() else d
            fun b(k: String, d: Boolean) = if (m.has(k) && !m.isNull(k)) m.optBoolean(k, d) else d
            val eq = if (m.has("eq")) {
                m.optJSONArray("eq")?.let { a -> List(a.length()) { a.optDouble(it, 0.0).toFloat() } }?.takeIf { it.size == 5 }
            } else {
                base.eq
            }
            return PcFxState(
                on = b("on", base.on), strength = f("strength", base.strength),
                hp = b("hp", base.hp), hpHz = f("hp_hz", base.hpHz),
                eqOn = b("eq_on", base.eqOn), eq = eq,
                gate = b("gate", base.gate), gateDb = f("gate_db", base.gateDb),
                gateAuto = b("gate_auto", base.gateAuto), gateMargin = f("gate_margin", base.gateMargin),
                comp = b("comp", base.comp), compAmt = f("comp_amt", base.compAmt),
            )
        }
    }
}

/**
 * The audio treatment settings: always here, saved on the phone, changed in the Audio tab. When the
 * phone connects to a PC it hands them over (`fx_all`) and the PC does the treatment; a change made on
 * the PC's own screen comes back (`fx`) and is kept too. A phone that has never saved any settings
 * takes the PC's the first time (`fx_get`).
 */
object PcFx {
    private const val SEND_EVERY_MS = 60L
    private const val IGNORE_PC_MS = 700L

    private val _state = MutableStateFlow(PcFxState())
    val state: StateFlow<PcFxState> = _state.asStateFlow()

    private val thread = HandlerThread("MaterialMic-fx").apply { start() }
    private val handler = Handler(thread.looper)
    private val pending = LinkedHashMap<String, JSONObject>()
    private var store: SettingsStore? = null
    private var saved = false
    private var lastLocal = 0L
    @Volatile private var out: ((JSONObject) -> Unit)? = null

    @Synchronized
    fun init(context: Context) {
        if (store != null) return
        val s = SettingsStore(context)
        store = s
        s.loadFx()?.let { text ->
            try {
                _state.value = PcFxState.from(JSONObject(text), PcFxState())
                saved = true
            } catch (e: Exception) {
                // Unreadable: start again from the defaults.
            }
        }
    }

    /** A link to the PC is up: hand over the settings (or, with none saved yet, ask for the PC's). */
    fun attach(send: (JSONObject) -> Unit) {
        out = send
        val first = synchronized(this) { saved }
        send(if (first) _state.value.toJson().put("t", "fx_all") else JSONObject().put("t", "fx_get"))
        // The settings the person saved on the PC are kept here too: a PC that lost its own takes them back.
        val copy = store?.loadPresets()?.let { text -> try { JSONObject(text) } catch (e: Exception) { null } }
        send(JSONObject().put("t", "fx_presets").put("saved", copy ?: JSONObject.NULL))
    }

    /** The PC's saved settings (`{"t":"fx_presets",…}`): kept as they came, to give back if the PC loses them. */
    @Synchronized
    fun savePresets(m: JSONObject) {
        val saved = m.optJSONObject("saved") ?: return
        store?.savePresets(saved.toString())
    }

    fun detach() {
        out = null
        synchronized(this) { pending.clear() }
    }

    /** What the PC said (`{"t":"fx",…}`): its own screen changed something, or this is the first time. */
    @Synchronized
    fun update(m: JSONObject) {
        if (System.currentTimeMillis() - lastLocal < IGNORE_PC_MS) return
        val next = PcFxState.from(m, _state.value)
        if (next != _state.value || !saved) {
            _state.value = next
            save(next)
        }
    }

    /** Changes one thing: kept and shown at once, sent to the PC (a few times a second at most). */
    @Synchronized
    fun set(key: String, value: Any, index: Int? = null) {
        val s = _state.value
        val f = (value as? Number)?.toFloat()
        val next = when (key) {
            "on" -> s.copy(on = value as Boolean)
            "strength" -> s.copy(strength = f!!)
            "hp" -> s.copy(hp = value as Boolean)
            "hp_hz" -> s.copy(hpHz = f!!)
            "gate" -> s.copy(gate = value as Boolean)
            "gate_db" -> s.copy(gateDb = f!!)
            "comp" -> s.copy(comp = value as Boolean)
            "comp_amt" -> s.copy(compAmt = f!!)
            "eq" -> s.copy(eq = s.eq?.toMutableList()?.also { it[index ?: 0] = f!! })
            else -> return
        }
        val message = JSONObject().put("t", "fx_set").put("k", key).put("v", value)
        if (index != null) message.put("i", index)
        commit(next, if (key == "eq") "eq$index" else key, message)
    }

    /** The PC's equalizer had its own bands (made on its advanced page): back to the five simple ones, flat. */
    @Synchronized
    fun useSimpleEq() {
        val next = _state.value.copy(eq = List(5) { 0f })
        commit(next, "all", next.toJson().put("t", "fx_all"))
    }

    /** A ready-made voice (0 to 3), or -1 to take it back: everything goes to the PC at once. */
    @Synchronized
    fun voice(i: Int) {
        val next = _state.value.withVoice(i)
        commit(next, "all", next.toJson().put("t", "fx_all"))
    }

    private fun commit(next: PcFxState, id: String, message: JSONObject) {
        lastLocal = System.currentTimeMillis()
        _state.value = next
        saved = true
        save(next)
        val first = pending.isEmpty()
        if (id == "all") pending.clear()
        pending[id] = message
        if (first) handler.postDelayed({ flush() }, SEND_EVERY_MS)
    }

    private fun save(state: PcFxState) {
        store?.saveFx(state.toJson().toString())
    }

    private fun flush() {
        val batch = synchronized(this) { pending.values.toList().also { pending.clear() } }
        val send = out ?: return
        batch.forEach { send(it) }
    }
}
