package io.github.andrewmbx.materialmic.audio

import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.abs

/** The kinds of equalizer band, with the names the PC uses. */
enum class BandKind {
    Bell, LowShelf, HighShelf, HighPass, LowPass, Notch;

    /** Whether the band's height (gain) means something for this kind. */
    val hasGain: Boolean get() = this == Bell || this == LowShelf || this == HighShelf
}

data class EqBand(val kind: BandKind, val hz: Float, val gain: Float = 0f, val q: Float = 1f, val on: Boolean = true)

data class GateSet(
    val auto: Boolean = false,
    val db: Float = -50f,
    val margin: Float = 9f,
    val attack: Float = 4f,
    val hold: Float = 250f,
    val release: Float = 150f,
    val range: Float = -30f,
)

data class CompSet(
    val threshold: Float = -18f,
    val ratio: Float = 3.3f,
    val attack: Float = 8f,
    val release: Float = 180f,
    /** Null: the PC works out what keeps the voice as loud. */
    val makeup: Float? = null,
) {
    /** How strongly it works, 0 to 1, as the simple slider shows it. */
    val amount: Float get() = ((ratio - 1.5f) / 4.5f).coerceIn(0f, 1f)

    fun withAmount(a: Float): CompSet {
        val x = a.coerceIn(0f, 1f)
        return copy(threshold = -14f - 10f * x, ratio = 1.5f + 4.5f * x, makeup = null)
    }
}

const val MAX_BANDS = 8
private val EQ_HZ = listOf(100f, 320f, 1000f, 3200f, 9000f)

/** The simple equalizer's five bands: a shelf at each end and three bells. */
fun standardBands(gains: List<Float> = List(5) { 0f }): List<EqBand> = EQ_HZ.mapIndexed { i, hz ->
    val kind = when (i) {
        0 -> BandKind.LowShelf
        4 -> BandKind.HighShelf
        else -> BandKind.Bell
    }
    EqBand(kind, hz, gains[i])
}

fun List<EqBand>.isStandard(): Boolean =
    size == 5 && zip(standardBands()).all { (a, b) -> a.kind == b.kind && abs(a.hz - b.hz) < 0.5f && a.on }

/** A ready-made voice: what it sets (the same ones the PC has). */
private class Voice(val gains: List<Float>, val hpHz: Float, val comp: Float, val gateMargin: Float?)

private val VOICES = listOf(
    Voice(listOf(-3f, -2f, 0f, 3f, 2f), 80f, 0.35f, null),
    Voice(listOf(2f, -2f, 0f, 2.5f, 1.5f), 70f, 0.6f, null),
    Voice(listOf(-4f, -1f, 0f, 2f, -3f), 110f, 0.5f, 9f),
    Voice(listOf(-5f, -2f, 0f, 2f, -2f), 120f, 0.5f, 12f),
)

// The ready-made settings of each part, the same ones the PC has.
private fun highPass(hz: Float) = EqBand(BandKind.HighPass, hz, q = 0.707f)

val EQ_READY: List<List<EqBand>> = listOf(
    standardBands(),
    listOf(highPass(80f), EqBand(BandKind.Bell, 250f, -2.5f), EqBand(BandKind.Bell, 3000f, 3f, 0.9f), EqBand(BandKind.HighShelf, 9000f, 2f)),
    listOf(highPass(70f), EqBand(BandKind.Bell, 400f, -3f, 1.2f), EqBand(BandKind.Bell, 2500f, 4f, 0.8f), EqBand(BandKind.HighShelf, 8000f, 3f)),
    listOf(highPass(150f), EqBand(BandKind.Bell, 2000f, 3f, 0.9f), EqBand(BandKind.HighShelf, 6000f, -3f)),
)

val GATE_READY: List<GateSet> = listOf(
    GateSet(true, -50f, 6f, 6f, 300f, 250f, -12f),
    GateSet(true, -50f, 9f, 4f, 250f, 150f, -30f),
    GateSet(true, -50f, 12f, 3f, 180f, 120f, -50f),
)

val COMP_READY: List<CompSet> = listOf(
    CompSet(-22f, 2f, 15f, 200f),
    CompSet(-24f, 3f, 10f, 150f),
    CompSet(-30f, 6f, 5f, 90f),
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
    /** Null when the PC has bands of its own that this phone was never told. */
    val bands: List<EqBand>? = standardBands(),
    val gate: Boolean = false,
    val gateSet: GateSet = GateSet(),
    val comp: Boolean = false,
    val compSet: CompSet = CompSet(),
    /**
     * Whether the advanced settings of each part mean something here. Settings saved by 0.1.0 did not
     * have them: handing the defaults to the PC would wipe what was made there.
     */
    val eqKnown: Boolean = true,
    val gateKnown: Boolean = true,
    val compKnown: Boolean = true,
) {
    /** The five equalizer gains, or null when the bands are not the five simple ones. */
    val eq: List<Float>? get() = bands?.takeIf { it.isStandard() }?.map { it.gain }

    /** The ready-made voice these settings are (0 to 3), or -1. */
    val voice: Int
        get() {
            val gains = eq ?: return -1
            return VOICES.indexOfFirst { v ->
                eqOn && gains.zip(v.gains).all { (a, b) -> abs(a - b) < 0.05f } &&
                    hp && abs(hpHz - v.hpHz) < 0.5f && comp && abs(compSet.amount - v.comp) < 0.01f &&
                    gate == (v.gateMargin != null) &&
                    (v.gateMargin == null || (gateSet.auto && abs(gateSet.margin - v.gateMargin) < 0.1f))
            }
        }

    fun withVoice(i: Int): PcFxState {
        val v = VOICES.getOrNull(i) ?: return PcFxState(on = on, strength = strength)
        return PcFxState(
            on = on,
            strength = strength,
            hp = true,
            hpHz = v.hpHz,
            eqOn = true,
            bands = standardBands(v.gains),
            gate = v.gateMargin != null,
            gateSet = GateSet(auto = v.gateMargin != null, margin = v.gateMargin ?: 9f),
            comp = true,
            compSet = CompSet().withAmount(v.comp),
        )
    }

    fun toJson(): JSONObject {
        val json = JSONObject()
            .put("on", on).put("strength", num(strength))
            .put("hp", hp).put("hp_hz", num(hpHz))
            .put("eq_on", eqOn).put("eq", eq?.let { g -> JSONArray(g.map { num(it) }) } ?: JSONObject.NULL)
            .put("gate", gate).put("gate_db", num(gateSet.db)).put("gate_auto", gateSet.auto).put("gate_margin", num(gateSet.margin))
            .put("comp", comp).put("comp_amt", num(compSet.amount))
        if (eqKnown) bands?.let { json.put("bands", bandsJson(it)) }
        if (gateKnown) {
            json.put("gate_attack", num(gateSet.attack)).put("gate_hold", num(gateSet.hold))
                .put("gate_release", num(gateSet.release)).put("gate_range", num(gateSet.range))
        }
        if (compKnown) {
            json.put("comp_threshold", num(compSet.threshold)).put("comp_ratio", num(compSet.ratio))
                .put("comp_attack", num(compSet.attack)).put("comp_release", num(compSet.release))
                .put("comp_makeup", compSet.makeup?.let { num(it) } ?: JSONObject.NULL)
        }
        return json
    }

    companion object {
        /** From a message or what was saved; what it does not say stays as in [base]. */
        fun from(m: JSONObject, base: PcFxState): PcFxState {
            val bands = when {
                m.has("bands") -> bandsFrom(m.optJSONArray("bands")) ?: base.bands
                !m.has("eq") -> base.bands
                else -> {
                    val gains = m.optJSONArray("eq")?.takeIf { it.length() == 5 }
                    // No bands and no five gains: the PC has bands of its own.
                    gains?.let { g -> standardBands(List(5) { g.optDouble(it, 0.0).toFloat() }) }
                }
            }
            val g = base.gateSet
            val gateSet = GateSet(
                auto = m.flag("gate_auto", g.auto), db = m.float("gate_db", g.db), margin = m.float("gate_margin", g.margin),
                attack = m.float("gate_attack", g.attack), hold = m.float("gate_hold", g.hold),
                release = m.float("gate_release", g.release), range = m.float("gate_range", g.range),
            )
            var compSet = base.compSet
            if (m.has("comp_ratio")) {
                compSet = CompSet(
                    threshold = m.float("comp_threshold", compSet.threshold), ratio = m.float("comp_ratio", compSet.ratio),
                    attack = m.float("comp_attack", compSet.attack), release = m.float("comp_release", compSet.release),
                    makeup = if (m.has("comp_makeup")) {
                        if (m.isNull("comp_makeup")) null else m.float("comp_makeup", 0f)
                    } else {
                        compSet.makeup
                    },
                )
            } else if (m.has("comp_amt")) {
                val amount = m.float("comp_amt", compSet.amount)
                if (abs(amount - compSet.amount) > 0.005f) compSet = compSet.withAmount(amount)
            }
            return PcFxState(
                on = m.flag("on", base.on), strength = m.float("strength", base.strength),
                hp = m.flag("hp", base.hp), hpHz = m.float("hp_hz", base.hpHz),
                eqOn = m.flag("eq_on", base.eqOn), bands = bands,
                gate = m.flag("gate", base.gate), gateSet = gateSet,
                comp = m.flag("comp", base.comp), compSet = compSet,
                eqKnown = base.eqKnown || m.has("bands"),
                gateKnown = base.gateKnown || m.has("gate_attack"),
                compKnown = base.compKnown || m.has("comp_ratio"),
            )
        }
    }
}

private fun num(v: Float): Double = v.toDouble()

private fun JSONObject.float(k: String, d: Float): Float =
    if (has(k) && !isNull(k)) optDouble(k, d.toDouble()).toFloat() else d

private fun JSONObject.flag(k: String, d: Boolean): Boolean = if (has(k) && !isNull(k)) optBoolean(k, d) else d

fun EqBand.toJson(): JSONObject = JSONObject()
    .put("kind", kind.name).put("hz", num(hz)).put("gain", num(gain)).put("q", num(q)).put("on", on)

private fun bandsJson(bands: List<EqBand>) = JSONArray(bands.map { it.toJson() })

private fun bandsFrom(a: JSONArray?): List<EqBand>? {
    if (a == null) return null
    return (0 until minOf(a.length(), MAX_BANDS)).mapNotNull { i ->
        val o = a.optJSONObject(i) ?: return@mapNotNull null
        val kind = BandKind.entries.find { it.name == o.optString("kind") } ?: return@mapNotNull null
        EqBand(kind, o.float("hz", 1000f), o.float("gain", 0f), o.float("q", 1f), o.flag("on", true))
    }
}

/** The settings of the whole treatment, as the PC saves them. */
data class AllSet(
    val strength: Float?,
    val hp: Boolean,
    val hpHz: Float,
    val eqOn: Boolean,
    val bands: List<EqBand>,
    val gate: Boolean,
    val gateSet: GateSet,
    val comp: Boolean,
    val compSet: CompSet,
)

data class Named<T>(val name: String, val set: T)

/** The settings the person saved (the PC keeps them; the phone has a copy to use offline). */
data class SavedSets(
    val eq: List<Named<List<EqBand>>> = emptyList(),
    val gate: List<Named<GateSet>> = emptyList(),
    val comp: List<Named<CompSet>> = emptyList(),
    val all: List<Named<AllSet>> = emptyList(),
) {
    companion object {
        fun from(text: String?): SavedSets {
            val m = try {
                JSONObject(text ?: return SavedSets())
            } catch (e: Exception) {
                return SavedSets()
            }
            fun <T> list(key: String, read: (JSONObject) -> T?): List<Named<T>> {
                val a = m.optJSONArray(key) ?: return emptyList()
                return (0 until a.length()).mapNotNull { i ->
                    val o = a.optJSONObject(i) ?: return@mapNotNull null
                    val set = o.optJSONObject("set")?.let(read) ?: return@mapNotNull null
                    Named(o.optString("name"), set)
                }
            }
            fun gate(o: JSONObject): GateSet {
                val d = GateSet()
                return GateSet(
                    o.flag("auto", d.auto), o.float("db", d.db), o.float("margin", d.margin), o.float("attack", d.attack),
                    o.float("hold", d.hold), o.float("release", d.release), o.float("range", d.range),
                )
            }
            fun comp(o: JSONObject): CompSet {
                val d = CompSet()
                return CompSet(
                    o.float("threshold", d.threshold), o.float("ratio", d.ratio), o.float("attack", d.attack),
                    o.float("release", d.release), if (o.isNull("makeup")) null else o.float("makeup", 0f),
                )
            }
            return SavedSets(
                eq = list("eq") { bandsFrom(it.optJSONArray("bands")) },
                gate = list("gate", ::gate),
                comp = list("comp", ::comp),
                all = list("all") { o ->
                    AllSet(
                        strength = if (o.isNull("strength")) null else o.float("strength", 1f),
                        hp = o.flag("high_pass", false), hpHz = o.float("high_pass_hz", 90f),
                        eqOn = o.flag("eq_on", false),
                        bands = bandsFrom(o.optJSONObject("eq")?.optJSONArray("bands")) ?: standardBands(),
                        gate = o.flag("gate_on", false), gateSet = o.optJSONObject("gate")?.let(::gate) ?: GateSet(),
                        comp = o.flag("comp_on", false), compSet = o.optJSONObject("comp")?.let(::comp) ?: CompSet(),
                    )
                },
            )
        }
    }
}
