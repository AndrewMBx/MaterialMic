package io.github.andrewmbx.materialmic.audio

import android.content.Context
import android.os.Handler
import android.os.HandlerThread
import io.github.andrewmbx.materialmic.settings.SettingsStore
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONObject

/** How the link to the PC stands, for what can be changed there. */
enum class FxLink {
    Offline,
    Ready,

    /** The PC's program is from before the advanced settings could be changed from the phone. */
    OldPc,
}

/** The three parts with ready-made settings, and the whole treatment, with the names the PC uses. */
enum class FxPart { Eq, Gate, Comp, All }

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

    private val _saved = MutableStateFlow(SavedSets())
    val savedSets: StateFlow<SavedSets> = _saved.asStateFlow()
    private val _link = MutableStateFlow(FxLink.Offline)
    val link: StateFlow<FxLink> = _link.asStateFlow()

    private val thread = HandlerThread("MaterialMic-fx").apply { start() }
    private val handler = Handler(thread.looper)
    private val pending = LinkedHashMap<String, JSONObject>()
    private var store: SettingsStore? = null
    private var saved = false
    private var lastLocal = 0L
    private var held: JSONObject? = null
    @Volatile private var out: ((JSONObject) -> Unit)? = null

    @Synchronized
    fun init(context: Context) {
        if (store != null) return
        val s = SettingsStore(context)
        store = s
        s.loadFx()?.let { text ->
            try {
                _state.value = PcFxState.from(JSONObject(text), PcFxState(eqKnown = false, gateKnown = false, compKnown = false))
                saved = true
            } catch (e: Exception) {
                // Unreadable: start again from the defaults.
            }
        }
        _saved.value = SavedSets.from(s.loadPresets())
    }

    /** A link to the PC is up: hand over the settings (or, with none saved yet, ask for the PC's). */
    fun attach(send: (JSONObject) -> Unit) {
        out = send
        _link.value = FxLink.Ready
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
        _saved.value = SavedSets.from(saved.toString())
    }

    fun detach() {
        out = null
        _link.value = FxLink.Offline
        synchronized(this) {
            pending.clear()
            held = null
        }
    }

    /** What the PC said (`{"t":"fx",…}`): its own screen changed something, or this is the first time. */
    @Synchronized
    fun update(m: JSONObject) {
        _link.value = if (m.has("bands")) FxLink.Ready else FxLink.OldPc
        // Right after a change made here, what the PC says may be older than it: it is looked at when the
        // PC has had time to catch up (not dropped: the PC only says each thing once).
        held = m
        handler.removeCallbacks(applyLater)
        applyHeld()
    }

    private val applyLater = Runnable { applyHeld() }

    @Synchronized
    private fun applyHeld() {
        val m = held ?: return
        val wait = lastLocal + IGNORE_PC_MS - System.currentTimeMillis()
        if (wait > 0) {
            handler.postDelayed(applyLater, wait)
        } else {
            held = null
            take(m)
        }
    }

    private fun take(m: JSONObject) {
        val next = PcFxState.from(m, _state.value)
        if (next != _state.value || !saved) {
            _state.value = next
            save(next)
        }
    }

    /** Changes one thing: kept and shown at once, sent to the PC (a few times a second at most). */
    @Synchronized
    fun set(key: String, value: Any?, index: Int? = null) {
        val s = _state.value
        val f = (value as? Number)?.toFloat() ?: 0f
        val flag = value as? Boolean ?: false
        val g = s.gateSet
        val c = s.compSet
        val next = when (key) {
            "on" -> s.copy(on = flag)
            "strength" -> s.copy(strength = f)
            "hp" -> s.copy(hp = flag)
            "hp_hz" -> s.copy(hpHz = f)
            "eq_on" -> s.copy(eqOn = flag)
            "eq" -> {
                val bands = s.bands?.toMutableList() ?: return
                val i = index ?: return
                bands[i] = bands[i].copy(gain = f)
                s.copy(bands = bands, eqOn = true)
            }
            "gate" -> s.copy(gate = flag)
            "gate_db" -> s.copy(gateSet = g.copy(db = f))
            "gate_auto" -> s.copy(gateSet = g.copy(auto = flag))
            "gate_margin" -> s.copy(gateSet = g.copy(margin = f))
            "gate_attack" -> s.copy(gateSet = g.copy(attack = f), gateKnown = true)
            "gate_hold" -> s.copy(gateSet = g.copy(hold = f), gateKnown = true)
            "gate_release" -> s.copy(gateSet = g.copy(release = f), gateKnown = true)
            "gate_range" -> s.copy(gateSet = g.copy(range = f), gateKnown = true)
            "comp" -> s.copy(comp = flag)
            "comp_amt" -> s.copy(compSet = c.withAmount(f))
            "comp_threshold" -> s.copy(compSet = c.copy(threshold = f), compKnown = true)
            "comp_ratio" -> s.copy(compSet = c.copy(ratio = f), compKnown = true)
            "comp_attack" -> s.copy(compSet = c.copy(attack = f), compKnown = true)
            "comp_release" -> s.copy(compSet = c.copy(release = f), compKnown = true)
            "comp_makeup" -> s.copy(compSet = c.copy(makeup = (value as? Number)?.toFloat()), compKnown = true)
            else -> return
        }
        if (_link.value == FxLink.OldPc && (key == "eq_on" || key == "gate_margin")) {
            commit(next, "all", next.toJson().put("t", "fx_all"))
            return
        }
        val message = JSONObject().put("t", "fx_set").put("k", key).put("v", value ?: JSONObject.NULL)
        if (index != null) message.put("i", index)
        commit(next, if (index != null) "$key$index" else key, message)
    }

    /** Changes one band of the equalizer. */
    @Synchronized
    fun setBand(index: Int, band: EqBand) {
        val bands = _state.value.bands?.toMutableList() ?: return
        if (index !in bands.indices) return
        bands[index] = band
        val message = JSONObject().put("t", "fx_set").put("k", "band").put("i", index).put("v", band.toJson())
        commit(_state.value.copy(bands = bands, eqOn = true, eqKnown = true), "band$index", message)
    }

    /** Changes several things at once (a band added or removed, a ready-made or saved setting). */
    @Synchronized
    fun replace(change: (PcFxState) -> PcFxState) {
        val before = _state.value
        val changed = change(before)
        val next = changed.copy(
            eqKnown = changed.eqKnown || changed.bands != before.bands,
            gateKnown = changed.gateKnown || changed.gateSet != before.gateSet,
            compKnown = changed.compKnown || changed.compSet != before.compSet,
        )
        commit(next, "all", next.toJson().put("t", "fx_all"))
    }

    /** The PC's equalizer had bands this phone was never told: back to the five simple ones, flat. */
    fun useSimpleEq() = replace { it.copy(bands = standardBands()) }

    /** A ready-made voice (0 to 3), or -1 to take it back: everything goes to the PC at once. */
    @Synchronized
    fun voice(i: Int) {
        val next = _state.value.withVoice(i)
        commit(next, "all", next.toJson().put("t", "fx_all"))
    }

    /** Saves, replaces, deletes or renames a saved setting: the PC keeps them, so only while connected. */
    fun savedSet(action: String, part: FxPart, index: Int? = null, name: String? = null) {
        val message = JSONObject().put("t", "fx_set").put("k", action).put("part", part.name)
        if (index != null) message.put("i", index)
        if (name != null) message.put("v", name)
        // After what was changed just before, so that is what gets saved.
        handler.post {
            flush()
            out?.invoke(message)
        }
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
