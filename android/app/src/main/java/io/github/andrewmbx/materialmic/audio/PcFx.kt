package io.github.andrewmbx.materialmic.audio

import android.os.Handler
import android.os.HandlerThread
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject

/** The audio treatment done by the PC, as the PC reports it (the simple page of its audio tab). */
data class PcFxState(
    val on: Boolean,
    val strength: Float,
    val hp: Boolean,
    val hpHz: Float,
    val gate: Boolean,
    val gateDb: Float,
    val comp: Boolean,
    val compAmt: Float,
    /** The five equalizer gains in dB, or null when the PC's bands were made in its advanced page. */
    val eq: List<Float>?,
    /** The ready-made voice in use (0 to 3), or -1. */
    val voice: Int,
)

/**
 * The PC's audio treatment: it tells the phone what is set (`fx`), and the phone asks for one
 * change at a time (`fx_set`). A control that was just touched here keeps its value for a moment, so
 * that what the PC reports about the step before does not pull a slider back while it is dragged.
 */
object PcFx {
    private const val HOLD_MS = 600L
    private const val SEND_EVERY_MS = 60L

    private val _state = MutableStateFlow<PcFxState?>(null)
    val state: StateFlow<PcFxState?> = _state.asStateFlow()

    private val thread = HandlerThread("MaterialMic-fx").apply { start() }
    private val handler = Handler(thread.looper)
    private val touched = HashMap<String, Long>()
    private val pending = LinkedHashMap<String, JSONObject>()
    @Volatile private var out: ((JSONObject) -> Unit)? = null

    /** A link to the PC is up: changes can be sent through [send]. */
    fun attach(send: (JSONObject) -> Unit) {
        out = send
    }

    /** The link is gone: nothing is known about the PC's treatment any more. */
    fun detach() {
        out = null
        synchronized(this) {
            pending.clear()
            touched.clear()
        }
        _state.value = null
    }

    /** What the PC said (`{"t":"fx",…}`). */
    @Synchronized
    fun update(m: JSONObject) {
        val now = System.currentTimeMillis()
        val old = _state.value
        fun fresh(k: String) = old == null || (touched[k] ?: 0L) + HOLD_MS < now
        val eq = m.optJSONArray("eq")?.let { a -> List(a.length()) { a.optDouble(it, 0.0).toFloat() } }?.takeIf { it.size == 5 }
        val n = PcFxState(
            on = m.optBoolean("on", true),
            strength = m.optDouble("strength", 1.0).toFloat(),
            hp = m.optBoolean("hp"),
            hpHz = m.optDouble("hp_hz", 90.0).toFloat(),
            gate = m.optBoolean("gate"),
            gateDb = m.optDouble("gate_db", -50.0).toFloat(),
            comp = m.optBoolean("comp"),
            compAmt = m.optDouble("comp_amt", 0.4).toFloat(),
            eq = eq,
            voice = m.optInt("voice", -1),
        )
        _state.value = if (old == null) n else n.copy(
            on = if (fresh("on")) n.on else old.on,
            strength = if (fresh("strength")) n.strength else old.strength,
            hp = if (fresh("hp")) n.hp else old.hp,
            hpHz = if (fresh("hp_hz")) n.hpHz else old.hpHz,
            gate = if (fresh("gate")) n.gate else old.gate,
            gateDb = if (fresh("gate_db")) n.gateDb else old.gateDb,
            comp = if (fresh("comp")) n.comp else old.comp,
            compAmt = if (fresh("comp_amt")) n.compAmt else old.compAmt,
            eq = if (fresh("eq")) n.eq else old.eq,
            voice = if (fresh("voice")) n.voice else old.voice,
        )
    }

    /** Changes one thing: shown at once here, sent to the PC (a few times a second at most). */
    fun set(key: String, value: Any, index: Int? = null) {
        val s = _state.value ?: return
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
            "voice" -> s.copy(voice = (value as Number).toInt())
            else -> s
        }
        val id = if (key == "eq") "eq$index" else key
        val message = JSONObject().put("t", "fx_set").put("k", key).put("v", value)
        if (index != null) message.put("i", index)
        synchronized(this) {
            touched[key] = System.currentTimeMillis()
            if (key == "voice") touched["eq"] = touched.getValue(key)
            _state.value = next
            val first = pending.isEmpty()
            pending[id] = message
            if (first) handler.postDelayed({ flush() }, SEND_EVERY_MS)
        }
    }

    private fun flush() {
        val batch = synchronized(this) { pending.values.toList().also { pending.clear() } }
        val send = out ?: return
        batch.forEach { send(it) }
    }
}
