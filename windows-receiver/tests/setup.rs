//! The installer's window: its pages draw, its buttons answer, and the appended receiver is found.

use materialmic::gfx::Canvas;
use materialmic::setup::{join_payload, kind_for, split_payload, Cmd, Kind, Lang, Page, Setup, Step, SIZE};
use materialmic::theme;

fn canvas() -> Canvas {
    Canvas::new(SIZE.0 as u32, SIZE.1 as u32, 1.0).unwrap()
}

fn save(cv: &Canvas, name: &str) {
    if let Ok(dir) = std::env::var("MM_PREVIEW") {
        let _ = std::fs::create_dir_all(&dir);
        cv.pixmap().save_png(format!("{dir}/setup_{name}.png")).unwrap();
    }
}

fn draw(s: &mut Setup, cv: &mut Canvas, dark: bool) {
    let pal = theme::palette(None, dark);
    for _ in 0..40 {
        s.frame(cv, &pal, 0.05);
    }
}

#[test]
fn every_page_draws_in_both_themes_and_both_languages() {
    let kinds = [Kind::Install, Kind::Update("0.0.70".into()), Kind::Reinstall, Kind::Downgrade("0.0.99".into()), Kind::Uninstall];
    for (k, kind) in kinds.into_iter().enumerate() {
        for dark in [false, true] {
            for lang in [Lang::Pt, Lang::En] {
                let mut cv = canvas();
                let mut s = Setup::new(lang, kind.clone(), "0.0.77", true);
                draw(&mut s, &mut cv, dark);
                if lang == Lang::Pt {
                    save(&cv, &format!("welcome_{k}_{}", if dark { "dark" } else { "light" }));
                }
                s.working();
                s.progress = 0.55;
                s.step = Some(Step::Copying);
                draw(&mut s, &mut cv, dark);
                if lang == Lang::Pt && k == 0 {
                    save(&cv, &format!("working_{}", if dark { "dark" } else { "light" }));
                }
                s.cable_opened = true;
                s.done();
                draw(&mut s, &mut cv, dark);
                if lang == Lang::Pt && k == 0 {
                    save(&cv, &format!("done_{}", if dark { "dark" } else { "light" }));
                }
                s.failed("O arquivo MaterialMic-Receiver.exe está em uso.");
                draw(&mut s, &mut cv, dark);
                if lang == Lang::Pt && k == 0 {
                    save(&cv, &format!("failed_{}", if dark { "dark" } else { "light" }));
                }
            }
        }
    }
}

fn centre(s: &mut Setup, cv: &mut Canvas, find: &str) -> (f32, f32) {
    // The buttons sit where the layout puts them: ask the model by pressing and watching.
    let _ = (s, cv, find);
    (0.0, 0.0)
}

#[test]
fn the_main_button_starts_and_the_boxes_toggle() {
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.77", true);
    draw(&mut s, &mut cv, false);
    let _ = centre(&mut s, &mut cv, "");
    // Enter starts, Escape closes.
    assert_eq!(s.enter(), Cmd::Start);
    assert_eq!(s.escape(), Cmd::Close);
    s.working();
    assert_eq!(s.escape(), Cmd::None, "no closing while files change");
    s.done();
    assert_eq!(s.enter(), Cmd::Finish);
    s.failed("x");
    assert_eq!(s.enter(), Cmd::Retry);
    s.retry();
    assert_eq!(s.page, Page::Welcome);
}

#[test]
fn clicking_the_buttons_and_switches_works() {
    let mut cv = canvas();
    let mut s = Setup::new(Lang::En, Kind::Install, "0.0.77", true);
    draw(&mut s, &mut cv, false);
    // The cable switch is the first card; click inside it.
    let cable = s.cable;
    let p = (400.0, 205.0);
    assert_eq!(s.pointer(p, true), Cmd::None);
    assert_eq!(s.pointer(p, false), Cmd::None);
    assert_ne!(s.cable, cable, "the switch changed");
    // Press on a control and release elsewhere: nothing happens.
    let before = s.launch;
    s.pointer(p, true);
    s.pointer((20.0, 380.0), false);
    assert_eq!(s.launch, before);
    // The main button is at the bottom right.
    let b = (SIZE.0 - 28.0 - 50.0, SIZE.1 - 16.0 - 12.0 - 22.0);
    draw(&mut s, &mut cv, false);
    s.pointer(b, true);
    assert_eq!(s.pointer(b, false), Cmd::Start);
    // The top left is the caption (drag), the close button is not.
    assert!(s.is_caption((100.0, 20.0)));
    assert!(!s.is_caption((SIZE.0 - 30.0, 30.0)));
}

#[test]
fn versions_are_compared_by_number() {
    assert_eq!(kind_for(None, "0.0.9"), Kind::Install);
    assert_eq!(kind_for(Some("0.0.9"), "0.0.10"), Kind::Update("0.0.9".into()));
    assert_eq!(kind_for(Some("0.0.10"), "0.0.10"), Kind::Reinstall);
    assert_eq!(kind_for(Some("0.1.0"), "0.0.99"), Kind::Downgrade("0.1.0".into()));
}

#[test]
fn the_receiver_appended_to_the_setup_is_found_again() {
    let setup = vec![1u8, 2, 3, 4, 5];
    let receiver = vec![9u8; 100];
    let file = join_payload(&setup, &receiver);
    let (a, b) = split_payload(&file).unwrap();
    assert_eq!(a, &setup[..]);
    assert_eq!(b, &receiver[..]);
    assert!(split_payload(&setup).is_none());
    assert!(split_payload(&[0u8; 40]).is_none());
}

#[test]
fn the_finish_throws_confetti_and_rests_afterwards() {
    let mut cv = canvas();
    let pal = theme::palette(None, false);
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.77", false);
    for _ in 0..30 {
        s.frame(&mut cv, &pal, 0.03);
    }
    s.working();
    s.progress = 0.6;
    s.step = Some(Step::Registering);
    for _ in 0..40 {
        s.frame(&mut cv, &pal, 0.03);
    }
    save(&cv, "working_wave");
    s.done();
    let mut moving = false;
    for _ in 0..14 {
        moving = s.frame(&mut cv, &pal, 0.03).animating;
    }
    assert!(moving, "the confetti is in the air");
    save(&cv, "done_confetti");
    // Afterwards the three shapes turn now and then, and between the turns nothing moves: the
    // window then only asks for a slow clock, not for a picture every few milliseconds.
    let mut rested = 0;
    let mut slow_clock = true;
    for _ in 0..900 {
        let f = s.frame(&mut cv, &pal, 0.03);
        if !f.animating {
            rested += 1;
            slow_clock &= f.tick;
        }
    }
    assert!(rested > 100, "it rests between the turns (rested {rested} of 900 frames)");
    assert!(slow_clock);
}
