//! The audio treatment as the phone sees and changes it (the simple page of the PC's audio tab):
//! the PC sends a small summary when it changes, the phone sends back one change at a time.
//! The messages are described in `docs/PROTOCOL.md`.

use crate::fx::{Fx, FxSet};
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
    if let Some(gains) = msg["eq"].as_array().filter(|a| a.len() == 5) {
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
    if let Some(v) = num("gate_margin", 3.0, 30.0) {
        fx.gate_margin_db = v;
    }
    if let Some(v) = msg["comp"].as_bool() {
        fx.comp_on = v;
    }
    // The phone only knows the compressor as one amount. When that is the amount the PC's compressor
    // already has, it is left alone: the settings made in the advanced page (or loaded with a saved
    // setting) are more than that amount says, and telling them back would wipe them.
    if let Some(v) = num("comp_amt", 0.0, 1.0) {
        if (v - fx.comp_amount()).abs() > 0.005 {
            fx.set_comp_amount(v);
        }
    }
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
        "voice" => match msg["v"].as_i64()? {
            i if (0..VOICES as i64).contains(&i) => FxSet::Preset(i as u8),
            -1 => FxSet::Clear,
            _ => return None,
        },
        _ => return None,
    })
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
        let mut phone = view(&Fx::default());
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
        // A different amount from the phone still changes the compressor.
        msg["comp_amt"] = json!(0.9);
        apply_all(&mut fx, &msg);
        assert!((fx.comp_amount() - 0.9).abs() < 0.01);
    }
}
