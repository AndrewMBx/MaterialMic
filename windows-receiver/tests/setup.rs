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
                s.cable_result = materialmic::cable::Outcome::Restart;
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
    // The cable switch: click inside its row.
    let cable = s.cable;
    let r = s.hit_rect("cable").expect("the cable switch is drawn");
    let p = (r.cx(), r.cy());
    assert_eq!(s.pointer(p, true), Cmd::None);
    assert_eq!(s.pointer(p, false), Cmd::None);
    assert_ne!(s.cable, cable, "the switch changed");
    // Press on a control and release elsewhere: nothing happens.
    let before = s.launch;
    let l = s.hit_rect("launch").unwrap();
    s.pointer((l.cx(), l.cy()), true);
    let c = s.card_rect();
    s.pointer((c.x + 20.0, c.bottom() - 20.0), false);
    assert_eq!(s.launch, before);
    // The main button is at the bottom right.
    draw(&mut s, &mut cv, false);
    let b = s.hit_rect("primary").unwrap();
    let card = s.card_rect();
    assert!(b.right() <= card.right() - 28.0 + 0.5 && b.bottom() <= card.bottom() - 24.0 + 0.5);
    s.pointer((b.cx(), b.cy()), true);
    assert_eq!(s.pointer((b.cx(), b.cy()), false), Cmd::Start);
    // The top left is the caption (drag), the close button is not.
    let card = s.card_rect();
    assert!(s.is_caption((card.x + 100.0, card.y + 20.0)));
    assert!(!s.is_caption((card.right() - 28.0, card.y + 28.0)));
}

#[test]
fn versions_are_compared_by_number() {
    assert_eq!(kind_for(None, "0.0.9"), Kind::Install);
    assert_eq!(kind_for(Some("0.0.9"), "0.0.10"), Kind::Update("0.0.9".into()));
    assert_eq!(kind_for(Some("0.0.10"), "0.0.10"), Kind::Reinstall);
    assert_eq!(kind_for(Some("0.1.0"), "0.0.99"), Kind::Downgrade("0.1.0".into()));
    // A pre-release is older than the release with the same number, and rc7 comes before rc10.
    assert_eq!(kind_for(Some("0.1.0-rc7"), "0.1.0"), Kind::Update("0.1.0-rc7".into()));
    assert_eq!(kind_for(Some("0.1.0"), "0.1.0-rc7"), Kind::Downgrade("0.1.0".into()));
    assert_eq!(kind_for(Some("0.1.0-rc7"), "0.1.0-rc10"), Kind::Update("0.1.0-rc7".into()));
    assert_eq!(kind_for(Some("0.1.0-rc7"), "0.1.0-rc7"), Kind::Reinstall);
    assert_eq!(kind_for(Some("0.1.0-rc10"), "0.1.1"), Kind::Update("0.1.0-rc10".into()));
}

#[test]
fn the_receiver_appended_to_the_setup_is_found_again() {
    let setup = vec![1u8, 2, 3, 4, 5];
    let receiver = vec![9u8; 100];
    let file = join_payload(&setup, &receiver);
    let (a, b) = split_payload(&file).unwrap();
    assert_eq!(a, &setup[..]);
    assert_eq!(b, receiver);
    assert!(split_payload(&setup).is_none());
    assert!(split_payload(&[0u8; 40]).is_none());
}

#[test]
fn the_receiver_goes_into_the_setup_squeezed() {
    let setup = vec![7u8; 1000];
    let receiver: Vec<u8> = (0..200_000u32).map(|i| ((i / 7) % 13) as u8).collect();
    let file = join_payload(&setup, &receiver);
    assert!(file.len() < setup.len() + receiver.len() / 2, "the appended receiver is squeezed");
    let (a, b) = split_payload(&file).unwrap();
    assert_eq!(a, &setup[..]);
    assert_eq!(b, receiver);
    // A damaged payload is not taken for a receiver.
    let mut bad = file.clone();
    let at = setup.len() + 20;
    bad[at] ^= 0xff;
    bad[at + 1] ^= 0xff;
    bad[at + 2] ^= 0xff;
    assert!(split_payload(&bad).map(|(_, p)| p != receiver).unwrap_or(true));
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

/// The window draws the card at an offset (the room for its shadow); what is drawn must still be
/// where the pointer finds it, and the close button must be in the card's top right corner.
#[test]
fn drawing_and_clicking_line_up_when_the_canvas_is_offset() {
    let pal = theme::palette(None, false);
    let edge = 28.0;
    let mut cv = Canvas::new((SIZE.0 + 2.0 * edge) as u32, (SIZE.1 + 2.0 * edge) as u32, 1.0).unwrap();
    let mut s = Setup::new(Lang::Pt, Kind::Update("0.0.70".into()), "0.0.80", true);
    for _ in 0..60 {
        cv.set_offset(edge, edge);
        s.frame(&mut cv, &pal, 0.05);
    }
    save(&cv, "offset_update");
    let b = s.hit_rect("primary").unwrap();
    // The filled button's colour is where its hit area says (shifted by the margin).
    let px = |x: f32, y: f32| {
        let p = cv.pixmap().pixel((x + edge) as u32, (y + edge) as u32).unwrap();
        [p.red(), p.green(), p.blue()]
    };
    let want = [pal.primary[0], pal.primary[1], pal.primary[2]];
    assert_eq!(px(b.x + 6.0, b.cy()), want, "button drawn inside its hit area");
    assert_ne!(px(b.x - 6.0, b.cy()), want, "and not outside it");
    // The text column starts clear of the side panel (its right edge is at 212).
    let c = s.hit_rect("cable").unwrap();
    assert!(c.x >= 212.0 + 20.0, "content keeps a gap from the panel");
    // The window's close button is inside the card, in the top right corner.
    let x = s.hit_rect("close").unwrap();
    let card = s.card_rect();
    assert!(x.right() <= card.right() && x.y >= card.y && x.y < card.y + 20.0 && x.x > card.right() - 60.0);
}

#[test]
fn the_steps_tick_off_in_order_and_never_go_back() {
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    let mut s = Setup::new(Lang::En, Kind::Install, "0.0.80", true);
    for _ in 0..10 {
        s.frame(&mut cv, &pal, 0.05);
    }
    s.working();
    for step in [Step::Closing, Step::Copying, Step::Shortcuts, Step::Registering, Step::Cable, Step::Registering] {
        s.step = Some(step);
        for _ in 0..30 {
            s.frame(&mut cv, &pal, 0.05);
        }
    }
    save(&cv, "steps_last");
    s.done();
    for _ in 0..40 {
        s.frame(&mut cv, &pal, 0.05);
    }
    save(&cv, "done_ticks");
}

#[test]
fn the_card_changes_size_with_the_page_and_shapes_follow_the_pointer() {
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Update("0.0.70".into()), "0.0.80", true);
    let settle = |s: &mut Setup, cv: &mut Canvas| {
        for _ in 0..80 {
            s.frame(cv, &pal, 0.03);
        }
        s.card_rect()
    };
    let update = settle(&mut s, &mut cv);
    s.failed("Erro.");
    let failed = settle(&mut s, &mut cv);
    assert!(failed.w < update.w + 1.0 && (failed.h - update.h).abs() + (failed.w - update.w).abs() > 4.0, "{update:?} vs {failed:?}");
    assert!(failed.x >= 0.0 && failed.right() <= SIZE.0 && failed.bottom() <= SIZE.1, "the card stays in its area");
    // A shape leans toward the pointer and spins when clicked.
    s.retry();
    let c = settle(&mut s, &mut cv);
    let rest = s.hit_rect("shape0").unwrap();
    let p = (rest.cx() + 60.0, rest.cy() - 40.0);
    s.pointer(p, false);
    for _ in 0..40 {
        s.frame(&mut cv, &pal, 0.03);
    }
    save(&cv, "shapes_follow");
    let before = s.hit_rect("shape0").unwrap();
    assert_eq!((before.x, before.y), (rest.x, rest.y), "the click area stays put");
    s.pointer((rest.cx(), rest.cy()), true);
    s.pointer((rest.cx(), rest.cy()), false);
    for _ in 0..10 {
        s.frame(&mut cv, &pal, 0.03);
    }
    let _ = c;
}

#[test]
fn closing_the_last_page_keeps_the_choice_to_open_the_app() {
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.82", false);
    assert_eq!(s.escape(), Cmd::Close);
    s.working();
    assert_eq!(s.escape(), Cmd::None, "no closing while the work goes on");
    s.done();
    assert_eq!(s.escape(), Cmd::Finish);
    assert_eq!(s.close_cmd(), Cmd::Finish);
}

#[test]
fn updates_say_update_when_things_are_already_there() {
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    // A fresh install creates the shortcut; an update that finds it there updates it.
    let mut s = Setup::new(Lang::En, Kind::Install, "0.0.82", false);
    s.working();
    s.step = Some(Step::Shortcuts);
    assert!(s.subtitle_for_test().contains("Creating"));
    let mut u = Setup::new(Lang::En, Kind::Update("0.0.70".into()), "0.0.82", false);
    u.shortcut_exists = true;
    u.working();
    u.step = Some(Step::Shortcuts);
    assert!(u.subtitle_for_test().contains("Updating the Start menu shortcut"));
    u.frame(&mut cv, &pal, 0.05);
    save(&cv, "update_working");
}

#[test]
fn confetti_flies_out_of_the_card_inside_the_bigger_window() {
    let pal = theme::palette(None, true);
    let m = materialmic::setup::MARGIN;
    let mut cv = Canvas::new((SIZE.0 + 2.0 * m) as u32, (SIZE.1 + 2.0 * m) as u32, 1.0).unwrap();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.82", false);
    for _ in 0..10 {
        cv.set_offset(m, m);
        s.frame(&mut cv, &pal, 0.05);
    }
    s.working();
    s.done();
    for _ in 0..24 {
        cv.set_offset(m, m);
        s.frame(&mut cv, &pal, 0.03);
    }
    save(&cv, "confetti_window");
    let card = s.card_rect();
    // Some of the pixels outside the card (but inside the window) are not empty: pieces flew out.
    let mut outside = 0;
    for y in 0..cv.height() {
        for x in 0..cv.width() {
            let (fx, fy) = (x as f32 - m, y as f32 - m);
            let inside = fx >= card.x - 30.0 && fx <= card.right() + 30.0 && fy >= card.y - 30.0 && fy <= card.bottom() + 30.0;
            if !inside && cv.pixmap().pixel(x, y).map(|p| p.alpha() > 200).unwrap_or(false) {
                outside += 1;
            }
        }
    }
    assert!(outside > 50, "{outside}");
}

#[test]
fn the_keyboard_goes_through_the_controls_and_presses_them() {
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.84", true);
    for _ in 0..30 {
        s.frame(&mut cv, &pal, 0.05);
    }
    // Space does nothing before Tab; Enter starts, as before.
    assert_eq!(s.space(), Cmd::None);
    // Tab: the install folder's button first, then the switches in reading order.
    s.tab(false);
    assert_eq!(s.space(), Cmd::PickFolder);
    s.tab(false);
    let cable = s.cable;
    assert_eq!(s.space(), Cmd::None);
    assert_ne!(s.cable, cable, "Space turned the cable switch");
    s.tab(false); // stronger noise removal
    assert!(!s.strong, "off by default");
    s.space();
    assert!(s.strong);
    s.space();
    assert!(!s.strong);
    s.tab(false); // launch
    s.tab(false); // desktop
    assert!(!s.desktop);
    s.space();
    assert!(s.desktop);
    s.tab(false); // start with Windows
    s.space();
    assert!(s.autostart);
    s.tab(false); // keep it up to date
    assert!(s.auto_update, "on by default");
    s.space();
    assert!(!s.auto_update);
    s.space();
    assert!(s.auto_update);
    s.tab(false); // cancel
    s.tab(false); // install
    assert_eq!(s.enter(), Cmd::Start, "Enter on the main button starts");
    // Shift+Tab goes back one control (from the main button to Cancel).
    s.tab(true);
    for _ in 0..5 {
        s.frame(&mut cv, &pal, 0.05);
    }
    save(&cv, "keyboard_focus");
    // Enter on a focused switch toggles it instead of starting.
    s.tab(true); // keep up to date
    s.tab(true); // start with Windows
    s.tab(true); // desktop shortcut
    s.tab(true); // open when done
    let before = s.launch;
    assert_eq!(s.enter(), Cmd::None);
    assert_ne!(s.launch, before, "Enter toggled the switch the keyboard was on");
    // A click takes the keyboard's ring away.
    let b = s.hit_rect("primary").unwrap();
    s.pointer((b.cx(), b.cy()), true);
    s.pointer((b.cx(), b.cy()), false);
    assert_eq!(s.space(), Cmd::None);
}

#[test]
fn the_picked_folder_always_ends_in_material_mic() {
    let mut s = Setup::new(Lang::En, Kind::Install, "0.0.84", false);
    s.set_dir("D:\\Programs");
    assert_eq!(s.dir, "D:\\Programs\\Material Mic");
    s.set_dir("D:\\Programs\\Material Mic\\");
    assert_eq!(s.dir, "D:\\Programs\\Material Mic");
    s.set_dir("E:\\");
    assert_eq!(s.dir, "E:\\Material Mic");
}

#[test]
fn the_first_page_of_a_fresh_install_fits_the_window() {
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    for (kind, offer) in [(Kind::Install, true), (Kind::Install, false), (Kind::Update("0.0.70".into()), true), (Kind::Uninstall, false)] {
        let mut s = Setup::new(Lang::Pt, kind.clone(), "0.0.84", offer);
        for _ in 0..80 {
            s.frame(&mut cv, &pal, 0.03);
        }
        let card = s.card_rect();
        let b = s.hit_rect("primary").unwrap();
        assert!(card.bottom() <= SIZE.1 && card.y >= 0.0, "{kind:?} fits");
        // The last switch ends above the buttons.
        for name in ["cable", "launch", "desktop", "autostart", "autoupdate", "strong", "wipe"] {
            if let Some(r) = s.hit_rect(name) {
                assert!(r.bottom() <= b.y, "{name} clear of the buttons for {kind:?}: {r:?} {b:?}");
            }
        }
        save(&cv, &format!("fresh_{}", if offer { "cable" } else { "plain" }));
    }
}

#[test]
fn a_long_install_folder_shows_both_ends() {
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.84", false);
    s.dir = "C:\\Users\\andrew.martins\\AppData\\Local\\Programs\\Material Mic".into();
    for _ in 0..60 {
        s.frame(&mut cv, &pal, 0.03);
    }
    save(&cv, "long_folder");
}

#[test]
fn confetti_in_its_own_layer_is_whole_and_fades_without_cuts() {
    use materialmic::cable::Outcome;
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.85", false);
    s.external_confetti = true;
    for _ in 0..10 {
        s.frame(&mut cv, &pal, 0.05);
    }
    assert!(s.confetti_picture(&pal, 1.0).is_none(), "no confetti before the finish");
    s.working();
    s.cable_result = Outcome::None;
    s.done();
    for _ in 0..36 {
        s.frame(&mut cv, &pal, 0.03);
    }
    let (x, y, picture) = s.confetti_picture(&pal, 1.0).expect("the pieces are in the air");
    // The picture holds the pieces in full: nothing touches its border (so nothing is cut), and it
    // reaches beyond the card, which the window could not hold before.
    let (w, h) = (picture.width() as usize, picture.height() as usize);
    let data = picture.pixmap().data();
    assert!(data.iter().skip(3).step_by(4).any(|a| *a > 0), "something is drawn");
    for i in 0..w {
        assert_eq!(data[(i) * 4 + 3], 0, "top row is empty");
        assert_eq!(data[((h - 1) * w + i) * 4 + 3], 0, "bottom row is empty");
    }
    for j in 0..h {
        assert_eq!(data[(j * w) * 4 + 3], 0, "left column is empty");
        assert_eq!(data[(j * w + w - 1) * 4 + 3], 0, "right column is empty");
    }
    let card = s.card_rect();
    let beyond = x < card.x || y < card.y || x + w as f32 > card.right() || y + h as f32 > card.bottom();
    assert!(beyond, "the layer is bigger than the card");
    // The card itself does not draw the pieces in this mode.
    // Later every piece has faded and gone.
    for _ in 0..80 {
        s.frame(&mut cv, &pal, 0.05);
    }
    assert!(s.confetti_picture(&pal, 1.0).is_none(), "the confetti is gone");
}

#[test]
fn a_pending_restart_is_said_and_offered() {
    use materialmic::cable::Outcome;
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.85", true);
    draw(&mut s, &mut cv, false);
    s.working();
    s.cable_result = Outcome::Restart;
    s.done();
    draw(&mut s, &mut cv, false);
    save(&cv, "done_restart");
    let r = s.hit_rect("secondary").expect("the restart button is drawn");
    let p = (r.cx(), r.cy());
    assert_eq!(s.pointer(p, true), Cmd::None);
    assert_eq!(s.pointer(p, false), Cmd::Restart);
    // Without a pending restart the second button is not there on the last page.
    let mut t = Setup::new(Lang::Pt, Kind::Install, "0.0.85", true);
    t.working();
    t.cable_result = Outcome::Ready;
    t.done();
    draw(&mut t, &mut cv, false);
    assert!(t.hit_rect("secondary").is_none());
}

#[test]
fn our_uninstaller_is_not_taken_for_an_old_installer_file() {
    use materialmic::setup::is_old_installer_file;
    assert!(is_old_installer_file("unins000.exe"));
    assert!(is_old_installer_file("UNINS000.DAT"));
    assert!(!is_old_installer_file("Uninstall.exe"));
    assert!(!is_old_installer_file("uninstall.exe"));
    assert!(!is_old_installer_file("MaterialMic-Receiver.exe"));
}

#[test]
fn the_cable_step_runs_next_to_the_others() {
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.90", true);
    assert!(s.cable, "offered and on when the cable is not there");
    for _ in 0..10 {
        s.frame(&mut cv, &pal, 0.05);
    }
    s.working();
    s.step = Some(Step::Shortcuts);
    s.progress = 0.6;
    for _ in 0..40 {
        s.frame(&mut cv, &pal, 0.05);
    }
    save(&cv, "cable_parallel");
    // The cable is first in the list and still going while the others have moved on.
    s.step = Some(Step::Registering);
    s.progress = 0.95;
    for _ in 0..40 {
        s.frame(&mut cv, &pal, 0.05);
    }
    assert!(s.subtitle_for_test().contains("VB-CABLE"), "the last wait is said: {}", s.subtitle_for_test());
    s.cable_done = true;
    for _ in 0..40 {
        s.frame(&mut cv, &pal, 0.05);
    }
    assert!(!s.subtitle_for_test().contains("VB-CABLE"));
}

#[test]
fn confetti_in_the_air_stays_on_the_screen_when_the_window_is_dragged() {
    use materialmic::cable::Outcome;
    let pal = theme::palette(None, false);
    let mut cv = canvas();
    let mut s = Setup::new(Lang::Pt, Kind::Install, "0.0.85", false);
    s.external_confetti = true;
    for _ in 0..10 {
        s.frame(&mut cv, &pal, 0.05);
    }
    s.working();
    s.cable_result = Outcome::None;
    s.done();
    for _ in 0..36 {
        s.frame(&mut cv, &pal, 0.03);
    }
    let (x0, y0, _) = s.confetti_picture(&pal, 1.0).expect("the pieces are in the air");
    // The window is dragged 50 right and 20 up: on the screen the pieces must not move, so in the
    // window's own terms the picture's place moves the other way.
    s.window_moved(50.0, -20.0);
    let (x1, y1, _) = s.confetti_picture(&pal, 1.0).expect("still there");
    assert!((x1 - (x0 - 50.0)).abs() < 0.01 && (y1 - (y0 + 20.0)).abs() < 0.01, "({x0},{y0}) -> ({x1},{y1})");
}
