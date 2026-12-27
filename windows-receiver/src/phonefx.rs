//! The audio treatment as the phone sees and changes it (the simple page of the PC's audio tab):
//! the PC sends a small summary when it changes, the phone sends back one change at a time.
//! The messages are described in `docs/PROTOCOL.md`.

use crate::fx::{Band, Fx, FxSet, Part, MAX_BANDS};
use serde_json::{json, Value};

/// How many ready-made voices there are (`FxSet::Preset(0..N)`).
pub const VOICES: usize = 4;

/// What the phone shows of the treatment.
pub fn view(fx: &Fx) -> Value {
    let voice = (0..VOICES as u8)
        .find(|&i| {
            let mut probe = fx.clone();
            probe.apply(FxSet::Preset(i));
            probe == *fx
        })
        .map(|i| i as i32)
        .unwrap_or(-1);
    json!({
        "on": fx.enabled,
        "strength": fx.strength,
        "hp": fx.high_pass,
        "hp_hz": fx.high_pass_hz,
        "gate": fx.gate_on,
        "gate_db": fx.gate_db,
        "gate_auto": fx.gate_auto,
        "comp": fx.comp_on,
        "comp_amt": fx.comp_amount(),
        // The five sliders of the equalizer, or none when the bands were made in the advanced page.
        "eq_on": fx.eq_on,
        "gate_margin": fx.gate_margin_db,
        "eq": if fx.is_standard_layout() { json!(fx.bands.iter().map(|b| b.gain).collect::<Vec<_>>()) } else { Value::Null },
        "voice": voice,
        // Everything the advanced page has (older phones ignore these).
        "bands": fx.bands,
        "gate_attack": fx.gate_attack_ms,
        "gate_hold": fx.gate_hold_ms,
        "gate_release": fx.gate_release_ms,
        "gate_range": fx.gate_range_db,
        "comp_threshold": fx.comp_threshold_db,
        "comp_ratio": fx.comp_ratio,
        "comp_attack": fx.comp_attack_ms,
        "comp_release": fx.comp_release_ms,
        "comp_makeup": fx.comp_makeup_db,
    })
}

/// The whole treatment as the phone has it (`{"t":"fx_all",…}`, the same fields as `view`): the phone
/// is the one that keeps these settings, and the PC does the treatment with them. What the phone
/// does not say, or says out of range, is left as it is or kept in range. The equalizer gains put
/// the five simple bands back if the PC had others.
pub fn apply_all(fx: &mut Fx, msg: &Value) {
    let num = |k: &str, lo: f64, hi: f64| msg[k].as_f64().filter(|v| v.is_finite()).map(|v| v.clamp(lo, hi) as f32);
    if let Some(v) = msg["on"].as_bool() {
        fx.enabled = v;
    }
    if let Some(v) = num("strength", 0.0, 1.0) {
        fx.strength = v;
    }
    if let Some(v) = msg["hp"].as_bool() {
        fx.high_pass = v;
    }
    if let Some(v) = num("hp_hz", 40.0, 300.0) {
        fx.high_pass_hz = v;
    }
    if let Some(v) = msg["eq_on"].as_bool() {
        fx.eq_on = v;
    }
    // A phone that has every band says them all; an older one only the five gains.
    if let Some(list) = msg["bands"].as_array() {
        fx.bands = list.iter().filter_map(band).take(MAX_BANDS).collect();
    } else if let Some(gains) = msg["eq"].as_array().filter(|a| a.len() == 5) {
        if !fx.is_standard_layout() {
            fx.bands = crate::fx::Band::standard();
        }
        for (band, g) in fx.bands.iter_mut().zip(gains) {
            band.gain = g.as_f64().filter(|v| v.is_finite()).unwrap_or(0.0).clamp(-12.0, 12.0) as f32;
        }
    }
    if let Some(v) = msg["gate"].as_bool() {
        fx.gate_on = v;
    }
    if let Some(v) = num("gate_db", -80.0, -10.0) {
        fx.gate_db = v;
    }
    if let Some(v) = msg["gate_auto"].as_bool() {
        fx.gate_auto = v;
    }
    if let Some(v) = num("gate_margin", 3.0, 24.0) {
        fx.gate_margin_db = v;
    }
    if let Some(v) = msg["comp"].as_bool() {
        fx.comp_on = v;
    }
    if let Some(v) = num("gate_attack", 0.5, 50.0) {
        fx.gate_attack_ms = v;
    }
    if let Some(v) = num("gate_hold", 0.0, 1000.0) {
        fx.gate_hold_ms = v;
    }
    if let Some(v) = num("gate_release", 10.0, 1000.0) {
        fx.gate_release_ms = v;
    }
    if let Some(v) = num("gate_range", -80.0, -6.0) {
        fx.gate_range_db = v;
    }
    if msg["comp_ratio"].is_number() {
        if let Some(v) = num("comp_threshold", -50.0, -3.0) {
            fx.comp_threshold_db = v;
        }
        if let Some(v) = num("comp_ratio", 1.0, 20.0) {
            fx.comp_ratio = v;
        }
        if let Some(v) = num("comp_attack", 0.5, 100.0) {
            fx.comp_attack_ms = v;
        }
        if let Some(v) = num("comp_release", 10.0, 1000.0) {
            fx.comp_release_ms = v;
        }
        // Absent leaves it; null is "work it out".
        if msg.get("comp_makeup").is_some() {
            fx.comp_makeup_db = num("comp_makeup", 0.0, 24.0);
        }
    } else if let Some(v) = num("comp_amt", 0.0, 1.0) {
        // An older phone only knows the compressor as one amount. When that is the amount the PC's
        // compressor already has, it is left alone: what was made in the advanced page is more than
        // that amount says, and telling it back would wipe it.
        if (v - fx.comp_amount()).abs() > 0.005 {
            fx.set_comp_amount(v);
        }
    }
}

/// One equalizer band from the phone, with its values kept in range.
fn band(v: &Value) -> Option<Band> {
    serde_json::from_value::<Band>(v.clone()).ok().map(Band::clamped)
}

fn part(msg: &Value) -> Option<Part> {
    serde_json::from_value(msg["part"].clone()).ok()
}

/// A new name for a saved setting (`{"t":"fx_set","k":"rename","part":…,"i":…,"v":"name"}`).
pub fn rename(msg: &Value) -> Option<(Part, usize, String)> {
    if msg["k"].as_str()? != "rename" {
        return None;
    }
    Some((part(msg)?, msg["i"].as_u64()? as usize, msg["v"].as_str()?.to_string()))
}

/// The change the phone asked for (`{"t":"fx_set","k":…,"v":…}`), with its values kept in range.
pub fn change(msg: &Value) -> Option<FxSet> {
    let flag = || msg["v"].as_bool();
    let num = |lo: f64, hi: f64| msg["v"].as_f64().filter(|v| v.is_finite()).map(|v| v.clamp(lo, hi) as f32);
    Some(match msg["k"].as_str()? {
        "on" => FxSet::Enabled(flag()?),
        "strength" => FxSet::Strength(num(0.0, 1.0)?),
        "hp" => FxSet::HighPass(flag()?),
        "hp_hz" => FxSet::HighPassHz(num(40.0, 300.0)?),
        "gate" => FxSet::GateOn(flag()?),
        "gate_db" => FxSet::GateDb(num(-80.0, -10.0)?),
        "comp" => FxSet::CompOn(flag()?),
        "comp_amt" => FxSet::CompAmount(num(0.0, 1.0)?),
        "eq" => {
            let band = msg["i"].as_u64()? as usize;
            if band >= 5 {
                return None;
            }
            FxSet::Eq(band, num(-12.0, 12.0)?)
        }
        "eq_flat" => FxSet::EqFlat,
        "eq_on" => FxSet::EqOn(flag()?),
        "band" => FxSet::Band(msg["i"].as_u64()? as usize, band(&msg["v"])?),
        "gate_auto" => FxSet::GateAuto(flag()?),
        "gate_margin" => FxSet::GateMargin(num(3.0, 24.0)?),
        "gate_attack" => FxSet::GateAttack(num(0.5, 50.0)?),
        "gate_hold" => FxSet::GateHold(num(0.0, 1000.0)?),
        "gate_release" => FxSet::GateRelease(num(10.0, 1000.0)?),
        "gate_range" => FxSet::GateRange(num(-80.0, -6.0)?),
        "comp_threshold" => FxSet::CompThreshold(num(-50.0, -3.0)?),
        "comp_ratio" => FxSet::CompRatio(num(1.0, 20.0)?),
        "comp_attack" => FxSet::CompAttack(num(0.5, 100.0)?),
        "comp_release" => FxSet::CompRelease(num(10.0, 1000.0)?),
        "comp_makeup" => FxSet::CompMakeup(if msg["v"].is_null() { None } else { Some(num(0.0, 24.0)?) }),
        "save" => FxSet::Save(part(msg)?),
        "update" => FxSet::Update(part(msg)?, msg["i"].as_u64()? as usize),
        "delete" => FxSet::Delete(part(msg)?, msg["i"].as_u64()? as usize),
        "voice" => match msg["v"].as_i64()? {
            i if (0..VOICES as i64).contains(&i) => FxSet::Preset(i as u8),
            -1 => FxSet::Clear,
            _ => return None,
        },
        _ => return None,
    })
}

/// The same JSON with its numbers cut to three decimals: an `f32` written as it is takes some
/// eighteen digits, and every saved setting together would not fit in one frame.
pub fn compact(value: Value) -> Value {
    match value {
        Value::Number(n) if n.is_f64() => json!((n.as_f64().unwrap_or(0.0) * 1000.0).round() / 1000.0),
        Value::Array(a) => Value::Array(a.into_iter().map(compact).collect()),
        Value::Object(o) => Value::Object(o.into_iter().map(|(k, v)| (k, compact(v))).collect()),
        other => other,
    }
}

/// The phone keeps a copy of the settings the person saved (`{"t":"fx_presets","saved":…}`), so they
/// survive when this program is removed together with its settings. Returns true if they were taken
/// back: only when this PC has none of its own (the PC's are the ones that are edited).
pub fn adopt_saved(fx: &mut Fx, theirs: &Value) -> bool {
    let Ok(saved) = serde_json::from_value::<crate::fx::Saved>(theirs.clone()) else { return false };
    if !fx.saved.is_empty() || saved.is_empty() {
        return false;
    }
    fx.saved = saved;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_follows_the_treatment() {
        let mut fx = Fx::default();
        let v = view(&fx);
        assert_eq!(v["on"], json!(true));
        assert_eq!(v["voice"], json!(-1));
        assert_eq!(v["eq"].as_array().unwrap().len(), 5);
        fx.apply(FxSet::Preset(2));
        assert_eq!(view(&fx)["voice"], json!(2));
        fx.apply(FxSet::AddBand(crate::fx::Band::standard()[0].clone()));
        assert!(view(&fx)["eq"].is_null());
    }

    #[test]
    fn the_phones_settings_are_applied_whole() {
        let mut fx = Fx::default();
        fx.apply(FxSet::AddBand(crate::fx::Band::standard()[0].clone()));
        // An older phone: no bands of its own.
        let mut phone = view(&Fx::default());
        phone.as_object_mut().unwrap().remove("bands");
        phone["strength"] = json!(0.5);
        phone["gate"] = json!(true);
        phone["gate_db"] = json!(-300.0);
        phone["eq_on"] = json!(true);
        phone["eq"] = json!([1.0, 2.0, 3.0, 4.0, 40.0]);
        apply_all(&mut fx, &phone);
        assert_eq!((fx.strength, fx.gate_on, fx.gate_db), (0.5, true, -80.0));
        assert!(fx.is_standard_layout() && fx.eq_on);
        assert_eq!(fx.bands.iter().map(|b| b.gain).collect::<Vec<_>>(), vec![1.0, 2.0, 3.0, 4.0, 12.0]);
        // Without the equalizer in the message the bands stay.
        let mut custom = Fx::default();
        custom.apply(FxSet::AddBand(crate::fx::Band::standard()[0].clone()));
        let mut m = phone.clone();
        m["eq"] = Value::Null;
        apply_all(&mut custom, &m);
        assert!(!custom.is_standard_layout());
    }

    #[test]
    fn changes_from_the_phone_are_checked_and_kept_in_range() {
        let set = |k: &str, v: Value| change(&json!({"t":"fx_set","k":k,"v":v}));
        assert_eq!(set("on", json!(false)), Some(FxSet::Enabled(false)));
        assert_eq!(set("strength", json!(7.0)), Some(FxSet::Strength(1.0)));
        assert_eq!(set("hp_hz", json!(1.0)), Some(FxSet::HighPassHz(40.0)));
        assert_eq!(set("gate_db", json!(-200.0)), Some(FxSet::GateDb(-80.0)));
        assert_eq!(set("comp_amt", json!(0.4)), Some(FxSet::CompAmount(0.4)));
        assert_eq!(set("voice", json!(-1)), Some(FxSet::Clear));
        assert_eq!(set("voice", json!(9)), None);
        assert_eq!(set("on", json!("yes")), None);
        assert_eq!(set("nothing", json!(1)), None);
        assert_eq!(change(&json!({"k":"eq","i":4,"v":99})), Some(FxSet::Eq(4, 12.0)));
        assert_eq!(change(&json!({"k":"eq","i":5,"v":1})), None);
        assert_eq!(set("strength", json!(f64::NAN)), None);
    }

    #[test]
    fn a_pc_without_saved_settings_takes_the_phones_copy_but_never_overwrites_its_own() {
        let mut mine = Fx::default();
        mine.saved.eq.push(crate::fx::Named { name: "Minha voz".into(), set: crate::fx::eq_presets()[0].clone() });
        let copy = serde_json::to_value(&mine.saved).unwrap();

        let mut fresh = Fx::default();
        assert!(adopt_saved(&mut fresh, &copy));
        assert_eq!(fresh.saved, mine.saved);

        let mut other = Fx::default();
        other.saved.gate.push(crate::fx::Named { name: "Sala".into(), set: crate::fx::gate_presets()[0].clone() });
        let before = other.saved.clone();
        assert!(!adopt_saved(&mut other, &copy), "the PC's own are kept");
        assert_eq!(other.saved, before);

        let mut empty = Fx::default();
        assert!(!adopt_saved(&mut empty, &serde_json::to_value(crate::fx::Saved::default()).unwrap()));
        assert!(!adopt_saved(&mut empty, &Value::Null));
    }
    #[test]
    fn the_phone_handing_over_its_summary_keeps_a_compressor_made_in_the_advanced_page() {
        let mut fx = Fx { advanced: true, ..Fx::default() };
        for c in [FxSet::CompOn(true), FxSet::CompThreshold(-30.0), FxSet::CompRatio(4.0), FxSet::CompAttack(20.0), FxSet::CompMakeup(Some(6.0))] {
            fx.apply(c);
        }
        let before = fx.comp_set();
        // The phone has what the PC told it, and hands it back when it connects.
        let mut msg = view(&fx);
        msg["t"] = json!("fx_all");
        apply_all(&mut fx, &msg);
        assert_eq!(fx.comp_set(), before);
        assert!(fx.comp_on);
        // A different amount from an older phone still changes the compressor.
        msg.as_object_mut().unwrap().remove("comp_ratio");
        msg["comp_amt"] = json!(0.9);
        apply_all(&mut fx, &msg);
        assert!((fx.comp_amount() - 0.9).abs() < 0.01);
    }

    #[test]
    fn the_phone_edits_everything_the_advanced_page_has() {
        let mut theirs = Fx::default();
        for c in [FxSet::AddBand(Band::standard()[1]), FxSet::GateAttack(12.0), FxSet::GateRange(-60.0), FxSet::CompRatio(8.0), FxSet::CompMakeup(Some(5.0))] {
            theirs.apply(c);
        }
        let mut fx = Fx::default();
        apply_all(&mut fx, &view(&theirs));
        assert_eq!(view(&fx), view(&theirs));

        let set = |m: Value| change(&m);
        let b = json!({"kind":"Notch","hz":5.0,"gain":0,"q":99,"on":true});
        match set(json!({"k":"band","i":1,"v":b})) {
            Some(FxSet::Band(1, b)) => assert_eq!((b.hz, b.q), (20.0, 10.0)),
            other => panic!("{other:?}"),
        }
        assert_eq!(set(json!({"k":"comp_makeup","v":null})), Some(FxSet::CompMakeup(None)));
        assert_eq!(set(json!({"k":"save","part":"Gate"})), Some(FxSet::Save(Part::Gate)));
        assert_eq!(set(json!({"k":"delete","part":"Eq","i":2})), Some(FxSet::Delete(Part::Eq, 2)));
        assert_eq!(rename(&json!({"k":"rename","part":"All","i":0,"v":"Sala"})), Some((Part::All, 0, "Sala".into())));
    }

    #[test]
    fn every_saved_setting_together_still_fits_in_one_frame() {
        use crate::fx::{Band, FxSet, Part, MAX_BANDS, MAX_NAME, MAX_SAVED};
        let mut fx = Fx::default();
        fx.apply(FxSet::EqStandard);
        while fx.bands.len() < MAX_BANDS {
            fx.apply(FxSet::AddBand(Band { q: 0.707, hz: 12345.678, gain: -11.3, ..Band::standard()[1] }));
        }
        for part in [Part::Eq, Part::Gate, Part::Comp, Part::All] {
            for i in 0..MAX_SAVED {
                fx.apply(FxSet::Save(part));
                fx.saved.rename(part, i, &"a".repeat(MAX_NAME));
            }
        }
        let msg = json!({"t":"fx_presets","saved":compact(serde_json::to_value(&fx.saved).unwrap())});
        let len = serde_json::to_vec(&msg).unwrap().len();
        assert!(len + 16 <= 16_384, "{len}");
    }
}
