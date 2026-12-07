//! What the window shows and what its buttons do, without any real window.

use materialmic::app::*;
use materialmic::gfx::Canvas;
use materialmic::playback::Playback;
use materialmic::output::AudioOut;
use materialmic::server::{Controller, Server, Stats};
use materialmic::store::Store;
use materialmic::strings::PT;
use materialmic::theme::{palette, palette_styled};
use materialmic::ui::{Input, Ui, DEFAULT_SIZE};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

fn rig(demo: Option<Demo>) -> Arc<App> {
    let ui = PairingUi::new(false);
    let playback = Arc::new(Playback::default());
    let monitor = Arc::new(Playback::default());
    let server = Arc::new(Server {
        store: Arc::new(Store::open(None).unwrap()),
        ui: ui.clone(),
        playback: playback.clone(),
        monitor: monitor.clone(),
        noise_on: Arc::new(AtomicBool::new(false)),
        controller: Arc::new(Controller::default()),
        stats: Arc::new(Stats::default()),
        name: "TEST-PC".into(),
    });
    let audio = AudioOut::spawn(playback, monitor);
    Arc::new(App::new(server, audio, ui, demo))
}

#[test]
fn a_waiting_receiver_has_no_phone() {
    let app = rig(None);
    let s = app.snapshot();
    assert!(s.phone.is_none());
    assert_eq!(s.pc_name, "TEST-PC");
    assert!(!s.monitor.enabled);
    // Without a phone there is no delay, loss or jitter to show.
    assert_eq!((s.stats.delay_ms, s.stats.lost), (0, 0));
    assert!(s.pairing.is_none());
}

#[test]
fn the_demo_phone_follows_the_buttons() {
    let app = rig(Some(Demo::new(true)));
    let s = app.snapshot();
    let phone = s.phone.expect("demo phone");
    assert!(!phone.muted && phone.noise && !phone.gain);
    assert_eq!(phone.mics.len(), 3);

    app.act(Action::Mute(true));
    app.act(Action::Volume(9.0));
    app.act(Action::Gain(true));
    app.act(Action::Mic(Some(2)));
    let phone = app.snapshot().phone.unwrap();
    assert!(phone.muted && phone.gain);
    assert_eq!(phone.volume, 3.0, "volume is limited to 300%");
    assert_eq!(phone.mic, Some(2));
    app.act(Action::Mic(None));
    assert_eq!(app.snapshot().phone.unwrap().mic, None);
}

#[test]
fn output_listening_and_forgetting_are_saved() {
    let app = rig(None);
    app.act(Action::Output("Speakers".into()));
    app.act(Action::Monitor(true));
    app.act(Action::MonitorDevice("Headphones".into()));
    app.act(Action::MonitorVolume(0.5));
    let s = app.snapshot();
    assert_eq!(s.output.wanted, "Speakers");
    assert!(s.monitor.enabled);
    assert_eq!(s.monitor.device, "Headphones");
    assert_eq!(s.monitor.volume, 0.5);
    assert_eq!(app.server.monitor.gain(), 0.5);

    app.server.store.add_phone("abc", "Old phone", &[7u8; 32]).unwrap();
    assert_eq!(app.snapshot().phones, vec![("abc".to_string(), "Old phone".to_string())]);
    app.act(Action::Forget("abc".into()));
    assert!(app.snapshot().phones.is_empty());
}

#[test]
fn pairing_answer_reaches_the_server() {
    let app = rig(None);
    app.act(Action::Pair(true));
    app.ui.show_fake("Fake phone", "123456");
    assert_eq!(app.snapshot().pairing, Some(("Fake phone".to_string(), "123456".to_string())));
    app.act(Action::Pair(true));
    assert!(app.snapshot().pairing.is_none());
}

// ----- the screen --------------------------------------------------------------------------

fn demo_snapshot() -> Snapshot {
    rig(Some(Demo::new(true))).snapshot()
}

struct Screen {
    ui: Ui,
    cv: Canvas,
    snap: Snapshot,
    now: u64,
}

impl Screen {
    fn new(snap: Snapshot) -> Self {
        Self::sized(snap, DEFAULT_SIZE, false)
    }

    fn sized(snap: Snapshot, size: (f32, f32), dark: bool) -> Self {
        Self::in_language(snap, size, dark, &PT)
    }

    fn in_language(snap: Snapshot, size: (f32, f32), dark: bool, texts: &'static materialmic::strings::Strings) -> Self {
        let cv = Canvas::new(size.0 as u32, size.1 as u32, 1.0).unwrap();
        Self { ui: Ui::new(palette(None, dark), texts), cv, snap, now: 5000 }
    }

    fn frame(&mut self, input: Input) -> Vec<Action> {
        self.now += 200;
        let input = Input { now_ms: self.now, dt: 0.2, ..input };
        self.ui.frame(&mut self.cv, &self.snap, &input).actions
    }

    /// A picture `ms` later, with everything it says (not only the actions).
    fn out(&mut self, ms: u64) -> materialmic::ui::FrameOut {
        self.now += ms;
        let input = Input { mouse: (5.0, 300.0), now_ms: self.now, dt: ms as f32 / 1000.0, ..Input::default() };
        self.ui.frame(&mut self.cv, &self.snap, &input)
    }

    fn click(&mut self, at: (f32, f32)) -> Vec<Action> {
        self.frame(Input { mouse: at, ..Input::default() });
        let mut actions = self.frame(Input { mouse: at, down: true, pressed: true, ..Input::default() });
        actions.extend(self.frame(Input { mouse: at, released: true, ..Input::default() }));
        actions
    }
}

#[test]
fn drawing_covers_the_window_and_uses_the_theme() {
    let mut screen = Screen::new(demo_snapshot());
    screen.frame(Input::default());
    let px = screen.cv.pixmap().data();
    // Background is the surface color; something else (the cards) is drawn on top.
    let surface = palette(None, false).surface;
    assert_eq!(&px[..3], &surface[..3]);
    let different = px.chunks(4).filter(|p| p[..3] != surface[..3]).count();
    assert!(different > px.len() / 4 / 3, "cards and controls should cover a good part of the window");
}

#[test]
fn mute_button_and_a_switch_ask_for_their_actions() {
    let mut screen = Screen::new(demo_snapshot());
    assert_eq!(screen.click((62.0, 106.0)), vec![Action::Mute(true)]);
    // The first switch is echo cancellation, which the demo phone has on.
    assert_eq!(screen.click((500.0, 105.0)), vec![Action::Echo(false)]);
}

#[test]
fn the_sound_switches_work_with_no_phone_connected_and_show_what_was_saved() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.prefs.send.insert("echo".into(), true);
    let mut screen = Screen::new(snap);
    // The same first switch (echo) asks for its action even with no phone; it shows the saved "on".
    assert_eq!(screen.click((500.0, 105.0)), vec![Action::Echo(false)]);
}

#[test]
fn dragging_the_volume_slider_asks_for_the_new_volume() {
    let mut screen = Screen::new(demo_snapshot());
    // Press at the far right of the slider: 200%.
    let actions = screen.frame(Input { mouse: (330.0, 186.0), down: true, pressed: true, ..Input::default() });
    assert_eq!(actions.len(), 1);
    match actions[0] {
        Action::Volume(v) => assert!(v > 1.9, "got {v}"),
        ref other => panic!("unexpected {other:?}"),
    }
}

/// Where a row of the list of phones is (its middle), for a list of `n` phones in the default window.
fn phone_row_at(n: usize, i: usize) -> (f32, f32) {
    let rows = n.min(5) as f32;
    let h = 76.0 + rows * 72.0 + 16.0;
    let top = ((DEFAULT_SIZE.1 - h) / 2.0).max(52.0 + 6.0);
    ((DEFAULT_SIZE.0 - 440.0) / 2.0 + 16.0 + 140.0, top + 76.0 + i as f32 * 72.0 + 32.0)
}

fn forget_cross_at(n: usize, i: usize) -> (f32, f32) {
    let row = phone_row_at(n, i);
    ((DEFAULT_SIZE.0 + 440.0) / 2.0 - 16.0 - 10.0 - 18.0, row.1)
}

#[test]
fn the_phones_dialog_opens_and_closes_and_nothing_behind_it_reacts() {
    let mut snap = demo_snapshot();
    snap.phones = vec![("id1".into(), "Galaxy".into())];
    let mut screen = Screen::new(snap);
    assert!(screen.click((460.0, 26.0)).is_empty(), "the button only opens the dialog");
    settle(&mut screen);
    // The mute button is covered by the dialog's dim layer now.
    assert!(screen.click((62.0, 106.0)).is_empty());
    // Escape closes the dialog; then the mute button works again.
    screen.frame(Input { escape: true, ..Input::default() });
    settle(&mut screen);
    assert_eq!(screen.click((62.0, 106.0)), vec![Action::Mute(true)]);
}

#[test]
fn a_phone_is_forgotten_after_a_few_seconds_unless_it_is_brought_back() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = vec![("id1".into(), "Galaxy".into()), ("id2".into(), "Pixel".into())];
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    save(&screen, "phones_two");
    // The cross takes the row out of the list at once and a notice offers to undo; nothing is forgotten yet.
    let first = screen.click(forget_cross_at(2, 0));
    assert!(first.is_empty(), "got {first:?}");
    screen.out(1200);
    save(&screen, "phones_undo");
    // Undo (in the notice) brings it back.
    let undo = (UNDO_AT.0, UNDO_AT.1);
    assert!(screen.click(undo).is_empty());
    for _ in 0..500 {
        assert!(screen.frame(Input { mouse: (5.0, 300.0), ..Input::default() }).is_empty());
    }
    // Again, and this time nobody undoes it: six seconds later it is forgotten.
    let again = screen.click(forget_cross_at(2, 0));
    assert!(again.is_empty(), "got {again:?}");
    save(&screen, "phones_undo_again");
    let mut forgotten = Vec::new();
    for _ in 0..500 {
        forgotten.extend(screen.frame(Input { mouse: (5.0, 300.0), ..Input::default() }));
    }
    assert!(forgotten.contains(&Action::Forget("id1".into())), "got {forgotten:?}");
    assert!(!forgotten.contains(&Action::Forget("id2".into())));
}

#[test]
fn a_forgotten_phone_folds_away_slowly_and_does_not_come_back_while_the_list_is_behind() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = vec![("id1".into(), "Galaxy".into()), ("id2".into(), "Pixel".into()), ("id3".into(), "Moto".into())];
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    let shot = |s: &Screen| s.cv.pixmap().data().to_vec();
    let before = shot(&screen);
    screen.click(forget_cross_at(3, 0));
    // A moment later the rows are half way: neither as they were nor as they will be.
    screen.out(60);
    let mid = shot(&screen);
    assert_ne!(mid, before, "the row is already folding");
    save(&screen, "phones_fold");
    screen.out(1200);
    let after = shot(&screen);
    assert_ne!(mid, after, "and it was not finished yet");
    // When the time to undo ends the window asks to forget it, but its list (the snapshot) is still the old
    // one for a while: the row must not show up again meanwhile.
    let mut asked = false;
    let mut rest = after.clone();
    for _ in 0..40 {
        let out = screen.out(100);
        if out.actions.contains(&Action::Forget("id1".into())) {
            asked = true;
        }
        if asked {
            rest = shot(&screen);
            for _ in 0..10 {
                screen.out(100);
            }
            // (the notice is gone by now, the list stays the same)
            let later = shot(&screen);
            assert_ne!(later, before);
            break;
        }
    }
    assert!(asked);
    let _ = rest;
}

/// Where the "Undo" button of the notice after forgetting a phone is (the notice is at the top, in the middle).
const UNDO_AT: (f32, f32) = (494.0, 89.0);

#[test]
fn closing_the_list_right_after_forgetting_still_forgets_when_the_time_to_undo_ends() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = vec![("id1".into(), "Galaxy".into())];
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    screen.click(forget_cross_at(1, 0));
    let mut out = screen.frame(Input { escape: true, mouse: (5.0, 300.0), ..Input::default() });
    assert!(!out.contains(&Action::Forget("id1".into())), "not yet: the notice still offers to undo");
    for _ in 0..500 {
        out.extend(screen.frame(Input { mouse: (5.0, 300.0), ..Input::default() }));
    }
    assert!(out.contains(&Action::Forget("id1".into())), "got {out:?}");
}

#[test]
fn a_phone_that_is_near_connects_with_a_click_on_its_row_and_one_that_is_away_does_not() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = vec![("id1".into(), "Galaxy".into()), ("id2".into(), "Pixel".into())];
    snap.nearby = vec!["id2".into()];
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    // The one that is near goes first, whatever the order they are kept in.
    let first = screen.click(phone_row_at(2, 0));
    assert_eq!(first, vec![Action::Connect("id2".into())]);
    let second = screen.click(phone_row_at(2, 1));
    assert!(second.is_empty(), "got {second:?}");
    save(&screen, "phones_near");
}

#[test]
fn the_list_shows_the_connected_phone_first_in_the_dark_theme() {
    let mut snap = demo_snapshot();
    let name = snap.phone_name.clone();
    snap.phones = vec![("id1".into(), "Galaxy".into()), ("id2".into(), name), ("id3".into(), "Pixel".into())];
    snap.nearby = vec!["id3".into()];
    let mut screen = Screen::sized(snap, DEFAULT_SIZE, true);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    save(&screen, "phones_connected_dark");
}

#[test]
fn the_list_of_phones_has_a_plus_to_pair_and_an_empty_state_with_one_too() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = vec![("id1".into(), "Galaxy".into())];
    let mut screen = Screen::new(snap.clone());
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    let plus = ((DEFAULT_SIZE.0 + 440.0) / 2.0 - 16.0 - 36.0 - 8.0 - 18.0, ((DEFAULT_SIZE.1 - 164.0) / 2.0).max(58.0) + 34.0);
    let actions = screen.click(plus);
    assert!(actions.contains(&Action::QrOpen), "got {actions:?}");

    snap.phones.clear();
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    save(&screen, "phones_empty");
    let top = ((DEFAULT_SIZE.1 - 300.0) / 2.0).max(58.0);
    let actions = screen.click((DEFAULT_SIZE.0 / 2.0, top + 246.0));
    assert!(actions.contains(&Action::QrOpen), "got {actions:?}");
}

#[test]
fn a_long_list_of_phones_scrolls() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = (0..8).map(|i| (format!("id{i}"), format!("Phone {i}"))).collect();
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    save(&screen, "phones_long");
    for _ in 0..8 {
        screen.frame(Input { mouse: phone_row_at(8, 1), wheel: -1.0, ..Input::default() });
    }
    settle(&mut screen);
    save(&screen, "phones_long_scrolled");
}

#[test]
fn the_dialogs_dim_the_whole_window_while_they_rise_instead_of_dragging_the_dimming_along() {
    // The dimming's top edge is 9 px lower in the middle of the 18 px rise, if it moves with the panel.
    let mut screen = Screen::sized(demo_snapshot(), DEFAULT_SIZE, true);
    settle(&mut screen);
    let px = |screen: &Screen| {
        let c = screen.cv.pixmap();
        let i = (c.width() as usize * 3 + 300) * 4;
        c.data()[i] as u32 + c.data()[i + 1] as u32 + c.data()[i + 2] as u32
    };
    let before = px(&screen);
    screen.ui.open_phones_for_tests();
    screen.out(60);
    let mid = px(&screen);
    assert!(mid < before, "the top rows are already dimmed in the middle of the animation: {mid} vs {before}");
    for dialog in 0..3 {
        let mut screen = Screen::sized(demo_snapshot(), DEFAULT_SIZE, dialog == 1);
        settle(&mut screen);
        match dialog {
            0 => screen.ui.open_phones_for_tests(),
            1 => screen.ui.open_qr_for_tests(),
            _ => {}
        }
        screen.out(70);
        save(&screen, &format!("dialog_rising_{dialog}"));
    }
}

#[test]
fn the_pairing_question_fades_out_when_answered_instead_of_vanishing() {
    let mut screen = Screen::new(demo_snapshot());
    screen.snap.pairing = Some(("Galaxy S20".into(), "123456".into()));
    settle(&mut screen);
    save(&screen, "pairing_dialog");
    let pixels = |screen: &Screen| screen.cv.pixmap().data().to_vec();
    let open = pixels(&screen);
    screen.snap.pairing = None;
    screen.out(60);
    let fading = pixels(&screen);
    assert_ne!(open, fading);
    // Still dimmed a moment after it was answered, and clean once it is gone.
    settle(&mut screen);
    let gone = pixels(&screen);
    assert_ne!(fading, gone);
}

#[test]
fn the_preferences_close_with_the_x_or_a_click_outside_and_not_with_a_click_inside() {
    let mut screen = Screen::new(demo_snapshot());
    let mute = (62.0, 106.0);
    let open = |screen: &mut Screen| {
        screen.click((562.0, 26.0));
        for _ in 0..3 {
            screen.frame(Input::default());
        }
    };
    let settle = |screen: &mut Screen| {
        for _ in 0..3 {
            screen.frame(Input::default());
        }
    };
    // A click on the panel itself (its title) leaves it open: the mute button behind stays covered.
    open(&mut screen);
    screen.click((330.0, 90.0));
    settle(&mut screen);
    assert!(screen.click(mute).is_empty(), "still open");
    // The X at the top right closes it.
    screen.click((626.0, 92.0));
    settle(&mut screen);
    assert_eq!(screen.click(mute), vec![Action::Mute(true)], "closed by the x");
    // So does a click outside the panel.
    open(&mut screen);
    screen.click((20.0, 300.0));
    settle(&mut screen);
    assert_eq!(screen.click(mute), vec![Action::Mute(true)], "closed by a click outside");
}

#[test]
fn a_dropdown_lists_the_microphones_and_picks_one() {
    let mut screen = Screen::new(demo_snapshot());
    // Open the microphone list (the field is near the bottom of the left card).
    assert!(screen.click((150.0, 326.0)).is_empty());
    // Items appear right below the field: Automatic, then the three demo microphones.
    let picked = screen.click((150.0, 424.0));
    assert_eq!(picked, vec![Action::Mic(Some(1))]);
}

#[test]
fn a_dropdown_fades_in_rising_and_its_arrow_turns() {
    let mut screen = Screen::new(demo_snapshot());
    screen.click((150.0, 326.0));
    screen.out(70);
    save(&screen, "dropdown_rising");
    settle(&mut screen);
    save(&screen, "dropdown_open");
    // Closed again: the menu fades out and the arrow turns back.
    screen.click((20.0, 300.0));
    screen.out(70);
    save(&screen, "dropdown_closing");
    settle(&mut screen);
    save(&screen, "dropdown_closed");
}

#[test]
fn escape_refuses_a_pairing() {
    let mut snap = demo_snapshot();
    snap.pairing = Some(("Galaxy".into(), "123456".into()));
    let mut screen = Screen::new(snap);
    assert_eq!(screen.frame(Input { escape: true, ..Input::default() }), vec![Action::Pair(false)]);
    assert_eq!(screen.click((DEFAULT_SIZE.0 / 2.0 + 70.0, DEFAULT_SIZE.1 / 2.0 + 70.0)), vec![Action::Pair(true)]);
}

fn out_of(screen: &mut Screen, input: Input) -> materialmic::ui::FrameOut {
    screen.now += 200;
    let input = Input { now_ms: screen.now, dt: 0.2, ..input };
    screen.ui.frame(&mut screen.cv, &screen.snap, &input)
}

#[test]
fn the_round_window_buttons_ask_the_window_and_the_title_bar_drags() {
    use materialmic::ui::WindowCmd;
    let mut screen = Screen::new(demo_snapshot());
    out_of(&mut screen, Input::default());
    assert!(screen.ui.caption_at(5.0, 5.0), "empty title bar drags");
    assert!(!screen.ui.caption_at(689.0, 26.0), "the close button does not");
    assert!(!screen.ui.caption_at(300.0, 100.0), "below the title bar is the window's content");
    for (x, want) in [(609.0, WindowCmd::Minimize), (649.0, WindowCmd::ToggleMaximize), (689.0, WindowCmd::Close)] {
        let at = (x, 26.0);
        out_of(&mut screen, Input { mouse: at, ..Input::default() });
        out_of(&mut screen, Input { mouse: at, down: true, pressed: true, ..Input::default() });
        let out = out_of(&mut screen, Input { mouse: at, released: true, ..Input::default() });
        assert_eq!(out.window, Some(want));
    }
}

#[test]
fn the_window_buttons_work_even_with_a_dialog_open() {
    use materialmic::ui::WindowCmd;
    let mut snap = demo_snapshot();
    snap.pairing = Some(("Galaxy".into(), "123456".into()));
    let mut screen = Screen::new(snap);
    let at = (689.0, 26.0);
    out_of(&mut screen, Input { mouse: at, ..Input::default() });
    out_of(&mut screen, Input { mouse: at, down: true, pressed: true, ..Input::default() });
    let out = out_of(&mut screen, Input { mouse: at, released: true, ..Input::default() });
    assert_eq!(out.window, Some(WindowCmd::Close));
}

#[test]
fn the_shortcut_is_captured_in_the_preferences() {
    let mut screen = Screen::new(demo_snapshot());
    assert!(screen.click((562.0, 26.0)).is_empty(), "the button opens the preferences");
    assert!(!screen.ui.capturing());
    assert!(screen.click((96.0, 230.0)).is_empty(), "the shortcuts page opens");
    assert!(screen.click((483.0, 140.0)).is_empty(), "the keys button starts listening");
    assert!(screen.ui.capturing());
    // A letter alone is not a shortcut.
    assert!(screen.frame(Input { key: Some((0, 0x4B)), ..Input::default() }).is_empty());
    assert!(screen.ui.capturing());
    // Ctrl + Alt + K is.
    let actions = screen.frame(Input { key: Some((3, 0x4B)), ..Input::default() });
    assert_eq!(actions, vec![Action::ShortcutKeys(0, 3, 0x4B)]);
    assert!(!screen.ui.capturing());
    // Escape while listening only stops listening.
    screen.click((483.0, 140.0));
    assert!(screen.ui.capturing());
    screen.frame(Input { escape: true, ..Input::default() });
    assert!(!screen.ui.capturing());
}

#[test]
fn shortcuts_are_written_for_people() {
    use materialmic::ui::hotkey_label;
    assert_eq!(hotkey_label(3, 0x4D), "Ctrl + Alt + M");
    assert_eq!(hotkey_label(2 | 4, 0x70), "Ctrl + Shift + F1");
    assert_eq!(hotkey_label(8, 0x20), "Win + Space");
}

#[test]
fn the_tray_menu_mutes_and_closes() {
    use materialmic::ui::{MenuCmd, MENU_H, MENU_SHADOW, MENU_W};
    let snap = demo_snapshot();
    let mut cv = Canvas::new((MENU_W + 2.0 * MENU_SHADOW) as u32, (MENU_H + 2.0 * MENU_SHADOW) as u32, 1.0).unwrap();
    let mut ui = Ui::new(palette(None, true), &PT);
    let mut run = |at: (f32, f32), down: bool, pressed: bool, released: bool| {
        let input = Input { mouse: at, down, pressed, released, now_ms: 9000, dt: 0.2, ..Input::default() };
        ui.menu_frame(&mut cv, &snap, &input)
    };
    // The big mute button.
    run((150.0, 116.0), false, false, false);
    run((150.0, 116.0), true, true, false);
    let out = run((150.0, 116.0), false, false, true);
    assert_eq!(out.actions, vec![Action::Mute(true)]);
    // A switch leaves the menu open.
    assert!(!out.close_menu);
    // The last row quits, and closes the menu.
    let quit = (150.0, MENU_SHADOW + MENU_H - 8.0 - 22.0);
    run(quit, false, false, false);
    run(quit, true, true, false);
    let out = run(quit, false, false, true);
    assert_eq!(out.menu, Some(MenuCmd::Quit));
    assert!(out.close_menu);
}

#[test]
fn an_icon_button_explains_itself_after_a_moment() {
    let mut screen = Screen::new(demo_snapshot());
    let at = (562.0, 26.0);
    let region = |screen: &Screen| -> Vec<u8> {
        let w = screen.cv.width() as usize;
        let px = screen.cv.pixmap().data();
        let mut out = Vec::new();
        for y in 48..80 {
            out.extend_from_slice(&px[(y * w + 500) * 4..(y * w + 620) * 4]);
        }
        out
    };
    screen.frame(Input { mouse: (-10.0, -10.0), ..Input::default() });
    let before = region(&screen);
    // Right away nothing is shown; after a while (and a few frames of fading) the tip is there.
    screen.frame(Input { mouse: at, ..Input::default() });
    assert_eq!(region(&screen), before);
    for _ in 0..8 {
        screen.frame(Input { mouse: at, ..Input::default() });
    }
    assert_ne!(region(&screen), before, "the tooltip shows under the button");
    // It goes away when the mouse leaves.
    for _ in 0..8 {
        screen.frame(Input { mouse: (-10.0, -10.0), ..Input::default() });
    }
    assert_eq!(region(&screen), before);
}

#[test]
fn the_logo_turns_while_live_and_rests_as_a_sun_when_muted_or_alone() {
    let mut snap = demo_snapshot();
    let mut screen = Screen::new(snap.clone());
    // Live: the cookie turns, and slow frames are asked for.
    let mut out = out_of(&mut screen, Input::default());
    for _ in 0..20 {
        out = out_of(&mut screen, Input::default());
    }
    assert!(out.slow_tick, "a live microphone turns the logo");
    let pose = screen.ui.logo_pose();
    let bar = |p: materialmic::logo::Pose| { let (a, b) = materialmic::logo::span(p.slash); b - a };
    assert!(pose.morph < 0.05 && bar(pose) < 0.01, "cookie, no bar: {pose:?}");
    assert!(pose.angle != 0.0, "it has turned");

    // Muted: it becomes the sun, the bar is drawn, and it stops asking for slow frames.
    snap.phone.as_mut().unwrap().muted = true;
    screen.snap = snap.clone();
    for _ in 0..40 {
        out = out_of(&mut screen, Input::default());
    }
    // (The small cookie on the phone chip keeps turning while a phone is connected.)
    assert!(!out.animating, "it has come to rest");
    let pose = screen.ui.logo_pose();
    assert!(pose.morph > 0.95 && bar(pose) > 0.95, "sun with the bar: {pose:?}");
    let rest = pose.angle / std::f32::consts::FRAC_PI_4;
    assert!((rest - rest.round()).abs() < 0.01, "it rests at a multiple of 45 degrees: {rest}");

    // No phone: still a sun, no bar.
    snap.phone = None;
    screen.snap = snap;
    for _ in 0..40 {
        out_of(&mut screen, Input::default());
    }
    let pose = screen.ui.logo_pose();
    assert!(pose.morph > 0.95 && bar(pose) < 0.01, "{pose:?}");
    // Unmuting went on in the direction muting took: the phase went past 1 instead of back to 0.
    assert!(pose.slash > 1.9, "{pose:?}");
}

#[test]
fn with_animations_off_the_logo_does_not_turn() {
    let mut screen = Screen::new(demo_snapshot());
    let mut out = out_of(&mut screen, Input { reduce_motion: true, ..Input::default() });
    for _ in 0..10 {
        out = out_of(&mut screen, Input { reduce_motion: true, ..Input::default() });
    }
    assert!(!out.slow_tick);
    assert_eq!(screen.ui.logo_pose().angle, 0.0);
}

/// The preferences open over the window, then sit still for a while; the picture after that.
fn still_preferences(clock_step_ms: u64) -> Vec<u8> {
    let (w, h) = DEFAULT_SIZE;
    let mut cv = Canvas::new(w as u32, h as u32, 1.0).unwrap();
    let mut ui = Ui::new(palette(Some([0x67, 0x50, 0xa4]), true), &PT);
    let snap = Snapshot::default();
    let mut now = 5000u64;
    let at = (562.0, 26.0);
    for (down, pressed, released) in [(false, false, false), (true, true, false), (false, false, true)] {
        now += 16;
        ui.frame(&mut cv, &snap, &Input { mouse: at, down, pressed, released, now_ms: now, dt: 1.0 / 60.0, ..Input::default() });
    }
    for _ in 0..60 {
        now += clock_step_ms;
        ui.frame(&mut cv, &snap, &Input { mouse: (300.0, 300.0), now_ms: now, dt: 1.0 / 60.0, ..Input::default() });
    }
    cv.pixels_mut().to_vec()
}

#[test]
fn the_kept_picture_under_the_preferences_looks_exactly_like_drawing_it_again() {
    // With the clock crawling the picture is never kept (it waits for time to pass); with the
    // normal clock it is kept after a short wait and pasted on the frames that follow.
    assert!(still_preferences(16) == still_preferences(1), "the pasted picture differs from the drawn one");
}

/// A dropdown opened over the window, then left still for a while; the picture after that.
fn still_dropdown(clock_step_ms: u64) -> Vec<u8> {
    let (w, h) = DEFAULT_SIZE;
    let mut cv = Canvas::new(w as u32, h as u32, 1.0).unwrap();
    let mut ui = Ui::new(palette(Some([0x67, 0x50, 0xa4]), true), &PT);
    let snap = demo_snapshot();
    let mut now = 5000u64;
    let at = (150.0, 326.0);
    for (down, pressed, released) in [(false, false, false), (true, true, false), (false, false, true)] {
        now += 16;
        ui.frame(&mut cv, &snap, &Input { mouse: at, down, pressed, released, now_ms: now, dt: 1.0 / 60.0, ..Input::default() });
    }
    for _ in 0..60 {
        now += clock_step_ms;
        ui.frame(&mut cv, &snap, &Input { mouse: (400.0, 200.0), now_ms: now, dt: 1.0 / 60.0, ..Input::default() });
    }
    cv.pixels_mut().to_vec()
}

#[test]
fn the_kept_picture_under_a_dropdown_looks_exactly_like_drawing_it_again() {
    assert!(still_dropdown(16) == still_dropdown(1), "the pasted picture differs from the drawn one");
}

#[test]
fn a_frame_that_only_draws_does_not_use_up_the_turn_of_a_slider() {
    let mut screen = Screen::new(demo_snapshot());
    let mut ask = |screen: &mut Screen, ms: u64, x: f32, painting: bool, pressed: bool| {
        let input = Input { mouse: (x, 186.0), down: true, pressed, now_ms: ms, dt: if painting { 0.016 } else { 0.0 }, painting, ..Input::default() };
        screen.ui.frame(&mut screen.cv, &screen.snap, &input).actions.len()
    };
    assert_eq!(ask(&mut screen, 10_000, 200.0, false, true), 1, "the press is sent");
    // A drawing frame right after, with the mouse somewhere else: nothing is sent (it would be lost).
    assert_eq!(ask(&mut screen, 10_030, 240.0, true, false), 0);
    // The next frame that looks at the mouse, once the time has passed, sends it.
    assert_eq!(ask(&mut screen, 10_070, 260.0, false, false), 1, "the turn was not used by the drawing frame");
}

#[test]
fn a_problem_shows_a_notice_that_floats_over_the_window_and_goes_away() {
    let mut screen = Screen::new(demo_snapshot());
    for _ in 0..3 {
        screen.frame(Input::default());
    }
    let band = |screen: &Screen| -> Vec<u8> {
        // Where the notice sits: just under the title bar, in the middle.
        let w = screen.cv.width() as usize;
        let data = screen.cv.pixmap().data();
        (60..110).flat_map(|y| data[(y * w + w / 2 - 100) * 4..(y * w + w / 2 + 100) * 4].to_vec()).collect()
    };
    let before = band(&screen);
    screen.snap.output.error = true;
    for _ in 0..6 {
        screen.frame(Input::default());
    }
    if let Ok(dir) = std::env::var("MM_PREVIEW") {
        screen.cv.pixmap().save_png(format!("{dir}/toast.png")).unwrap();
    }
    assert_ne!(band(&screen), before, "the notice is drawn");
    // After a few seconds it leaves by itself, and the same problem does not bring it back.
    for _ in 0..40 {
        screen.frame(Input::default());
    }
    assert_eq!(band(&screen), before, "the notice is gone");
}

#[test]
fn the_connected_window_shows_how_the_sound_is_sent() {
    let mut screen = Screen::new(demo_snapshot());
    for _ in 0..6 {
        screen.frame(Input::default());
    }
    if let Ok(dir) = std::env::var("MM_PREVIEW") {
        screen.cv.pixmap().save_png(format!("{dir}/info.png")).unwrap();
    }
    // Muted, and listening on the PC: the other look of the same window.
    let mut snap = demo_snapshot();
    snap.phone.as_mut().unwrap().muted = true;
    snap.monitor.enabled = true;
    let mut other = Screen::new(snap);
    for _ in 0..12 {
        other.frame(Input::default());
    }
    if let Ok(dir) = std::env::var("MM_PREVIEW") {
        other.cv.pixmap().save_png(format!("{dir}/muted.png")).unwrap();
    }
    // The four tiles exist where the layout puts them: something other than the card color is drawn.
    let w = screen.cv.width() as usize;
    let data = screen.cv.pixmap().data();
    let row = 277usize;
    let first = &data[(row * w + 70) * 4..(row * w + 71) * 4];
    let gap = &data[(row * w + 108) * 4..(row * w + 109) * 4];
    assert_ne!(first, gap, "the tiles are drawn");
}

#[test]
fn the_tray_menu_copies_its_kept_shadow_and_card_exactly() {
    use materialmic::ui::{MENU_H, MENU_SHADOW, MENU_W};
    let snap = demo_snapshot();
    let mut cv = Canvas::new((MENU_W + 2.0 * MENU_SHADOW) as u32, (MENU_H + 2.0 * MENU_SHADOW) as u32, 1.0).unwrap();
    let mut ui = Ui::new(palette(None, true), &PT);
    let input = Input { mouse: (-100.0, -100.0), now_ms: 9000, dt: 0.2, ..Input::default() };
    ui.menu_frame(&mut cv, &snap, &input);
    let first = cv.pixels_mut().to_vec();
    ui.menu_frame(&mut cv, &snap, &input);
    let second = cv.pixels_mut().to_vec();
    assert!(first.iter().any(|b| *b != 0), "the menu is drawn");
    assert!(first == second, "the copied picture is the drawn one");
}

fn fake_spectrum() -> Vec<u8> {
    use materialmic::spectrum::{bin_hz, db_to_byte, BINS};
    (0..BINS)
        .map(|i| {
            let hz = bin_hz(i);
            // A voice: strong around 200 Hz, falling toward the treble, with a bump at 3 kHz.
            let db = -28.0 - 14.0 * (hz / 200.0).log2().abs().min(6.0) - 6.0 * ((hz / 3000.0).log2().abs() < 0.6) as u8 as f32 * -1.0;
            db_to_byte(db - (i % 7) as f32)
        })
        .collect()
}

fn save(screen: &Screen, name: &str) {
    if let Ok(dir) = std::env::var("MM_PREVIEW") {
        screen.cv.pixmap().save_png(format!("{dir}/{name}.png")).unwrap();
    }
}

fn settle(screen: &mut Screen) {
    for _ in 0..12 {
        screen.frame(Input { mouse: (5.0, 300.0), ..Input::default() });
    }
}

#[test]
fn the_audio_page_opens_from_the_header_and_its_controls_ask_for_their_changes() {
    use materialmic::fx::FxSet;
    let mut screen = Screen::new(demo_snapshot());
    // The audio button is the one left of the preferences button.
    screen.ui.set_page_for_tests(1);
    settle(&mut screen);
    save(&screen, "audio");
    // With things on and moved: the other look of the page.
    let mut snap = demo_snapshot();
    snap.prefs.fx.eq_on = true;
    snap.prefs.fx.bands[0].gain = 5.0;
    snap.prefs.fx.bands[1].gain = -2.5;
    snap.prefs.fx.bands[3].gain = 3.5;
    snap.prefs.fx.bands[4].gain = 7.0;
    snap.prefs.fx.gate_on = true;
    snap.prefs.fx.gate_auto = false;
    snap.prefs.fx.gate_db = -42.0;
    snap.prefs.fx.high_pass = true;
    snap.prefs.fx.comp_on = true;
    snap.prefs.fx.strength = 0.7;
    let mut busy = Screen::new(snap.clone());
    busy.ui.set_page_for_tests(1);
    settle(&mut busy);
    save(&busy, "audio_on");
    // The advanced page, each tab.
    snap.prefs.fx.advanced = true;
    snap.spectrum = fake_spectrum();
    snap.gate_db = -48.0;
    for (tab, name) in ["audio_adv_eq", "audio_adv_gate", "audio_adv_comp", "audio_adv_supp"].iter().enumerate() {
        let mut adv = Screen::new(snap.clone());
        adv.ui.set_page_for_tests(1);
        adv.ui.set_audio_tab_for_tests(tab as u8);
        settle(&mut adv);
        save(&adv, name);
    }
    // The gate's tile is on the right of the simple page: turning it on asks for the gate.
    let found = (60..520).step_by(16).find_map(|y| {
        let mut probe = Screen::new(demo_snapshot());
        probe.ui.set_page_for_tests(1);
        probe.click((576.0, y as f32)).into_iter().find(|a| matches!(a, Action::Fx(FxSet::GateOn(true))))
    });
    assert!(found.is_some(), "the gate can be turned on from its tile");
    // Each effect's arrow (top right of its tile) opens its own page; "Cortar graves" has none.
    for (tab, at) in [(1u8, (675.0, 198.0)), (2, (513.0, 390.0)), (3, (675.0, 390.0))] {
        let mut probe = Screen::new(demo_snapshot());
        probe.ui.set_page_for_tests(1);
        assert_eq!(probe.ui.audio_detail_for_tests(), None);
        probe.click(at);
        settle(&mut probe);
        assert_eq!(probe.ui.audio_detail_for_tests(), Some(tab), "the arrow at {at:?}");
    }
    // A band's slider: pressing high up on the 1 kHz band lifts it.
    let mut probe = Screen::new(demo_snapshot());
    probe.ui.set_page_for_tests(1);
    probe.ui.set_eq_graph_view_for_tests(false);
    let actions = probe.click((184.0, 320.0));
    assert!(
        actions.iter().any(|a| matches!(a, Action::Fx(FxSet::Eq(2, v)) if *v > 3.0)),
        "the 1 kHz band went up: {actions:?}"
    );
    // The arrow beside "Equalizer" opens the page with the whole equalizer: a click on its graph adds a band.
    let mut probe = Screen::new(demo_snapshot());
    probe.ui.set_page_for_tests(1);
    probe.ui.set_eq_graph_view_for_tests(false);
    settle(&mut probe);
    probe.click(EQ_MORE);
    settle(&mut probe);
    let actions = probe.click((300.0, 250.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::AddBand(_)))), "{actions:?}");
    // The way back goes to the main screen of the treatment (the equalizer's sliders are there again).
    probe.click((36.0, 76.0));
    settle(&mut probe);
    save(&probe, "audio_after_back");
    let actions = probe.click((184.0, 320.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::Eq(2, _)))), "{actions:?}");
}

/// The name "Equalizer" (with its arrow) on the main screen of the audio treatment.
const EQ_MORE: (f32, f32) = (60.0, 193.0);

#[test]
fn dragging_a_point_of_the_equalizer_changes_its_band_and_the_buttons_ask_for_their_changes() {
    use materialmic::fx::FxSet;
    let mut snap = demo_snapshot();
    snap.spectrum = fake_spectrum();
    let mut screen = Screen::new(snap);
    screen.ui.set_page_for_tests(1);
    screen.ui.set_audio_tab_for_tests(0);
    settle(&mut screen);
    screen.frame(Input { mouse: (300.0, 250.0), ..Input::default() });
    save(&screen, "audio_adv_hover");
    // The 1 kHz point (the third) is on the 0 dB line: pull it up.
    let node = (412.0, 288.0);
    screen.frame(Input { mouse: node, ..Input::default() });
    screen.frame(Input { mouse: node, down: true, pressed: true, ..Input::default() });
    screen.frame(Input { mouse: (412.0, 250.0), down: true, ..Input::default() });
    let actions = screen.frame(Input { mouse: (412.0, 240.0), released: true, ..Input::default() });
    let lifted = actions.iter().any(|a| matches!(a, Action::Fx(FxSet::Band(2, b)) if b.gain > 3.0 && (b.hz / 1000.0 - 1.0).abs() < 0.1));
    assert!(lifted, "the third band went up: {actions:?}");
    save(&screen, "audio_adv_drag");
    // A ready-made setting and the voice match ask for theirs.
    let mut screen = Screen::new(demo_snapshot());
    screen.ui.set_page_for_tests(1);
    screen.ui.set_audio_tab_for_tests(0);
    // Clicking an empty place of the graph makes a band there (a bell at that pitch and level).
    let actions = screen.click((300.0, 250.0));
    let made = actions.iter().find_map(|a| match a {
        Action::Fx(FxSet::AddBand(b)) => Some(*b),
        _ => None,
    });
    let made = made.expect("a click on the graph adds a band");
    assert!(made.hz > 200.0 && made.hz < 700.0 && made.gain > 0.0, "{made:?}");
    let mut simple = Screen::new(demo_snapshot());
    simple.ui.set_page_for_tests(1);
    assert!(simple.click((80.0, 130.0)).iter().any(|a| matches!(a, Action::Fx(FxSet::Preset(0)))));
    let mut voice = Screen::new(demo_snapshot());
    voice.ui.set_page_for_tests(1);
    assert!(voice.click((640.0, 130.0)).iter().any(|a| matches!(a, Action::VoiceCalibrate)));
}

#[test]
fn the_audio_page_and_the_home_fit_in_every_window_size_and_theme() {
    use materialmic::ui::MIN_SIZE;
    let mut snap = demo_snapshot();
    snap.prefs.fx.advanced = true;
    snap.prefs.fx.enabled = true;
    snap.prefs.fx.eq_on = true;
    snap.prefs.fx.bands[0].gain = 4.0;
    snap.prefs.fx.bands[3].gain = 3.0;
    snap.prefs.fx.comp_on = true;
    snap.prefs.fx.gate_on = true;
    snap.prefs.fx.gate_auto = true;
    snap.spectrum = fake_spectrum();
    snap.gate_db = -48.0;
    for (size, label) in [(MIN_SIZE, "min"), (DEFAULT_SIZE, "def"), ((1000.0, 720.0), "big")] {
        for dark in [false, true] {
            let theme = if dark { "dark" } else { "light" };
            let mut home = Screen::sized(demo_snapshot(), size, dark);
            settle(&mut home);
            save(&home, &format!("home_{label}_{theme}"));
            let mut simple = snap.clone();
            simple.prefs.fx.advanced = false;
            let mut screen = Screen::sized(simple, size, dark);
            screen.ui.set_page_for_tests(1);
            settle(&mut screen);
            save(&screen, &format!("lay_simple_{label}_{theme}"));
            for tab in 0..4u8 {
                let mut screen = Screen::sized(snap.clone(), size, dark);
                screen.ui.set_page_for_tests(1);
                screen.ui.set_audio_tab_for_tests(tab);
                settle(&mut screen);
                save(&screen, &format!("lay_adv{tab}_{label}_{theme}"));
            }
        }
    }
}

#[test]
fn the_home_has_a_tile_for_the_audio_treatment_that_turns_it_on_and_opens_its_page() {
    use materialmic::fx::FxSet;
    let mut screen = Screen::new(demo_snapshot());
    settle(&mut screen);
    // The tile is the fourth of the sound card (below "Ganho"): its button asks to turn it on.
    let actions = screen.click((560.0, 196.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::Enabled(true)))), "{actions:?}");
    // Its arrow opens the audio page: the arrow beside "Equalizer" is there now.
    let mut screen = Screen::new(demo_snapshot());
    settle(&mut screen);
    screen.click((666.0, 196.0));
    settle(&mut screen);
    screen.click(EQ_MORE);
    settle(&mut screen);
    let actions = screen.click((300.0, 250.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::AddBand(_)))), "{actions:?}");
    // With it on and something set, the tile asks to turn it off.
    let mut snap = demo_snapshot();
    snap.prefs.fx.apply(FxSet::Preset(0));
    let mut screen = Screen::new(snap);
    settle(&mut screen);
    let actions = screen.click((560.0, 196.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::Enabled(false)))), "{actions:?}");
}

#[test]
fn a_chosen_ready_made_setting_is_taken_back_and_the_back_button_leaves_the_page() {
    use materialmic::fx::FxSet;
    let mut snap = demo_snapshot();
    snap.prefs.fx.apply(FxSet::Preset(0));
    let mut screen = Screen::new(snap);
    screen.ui.set_page_for_tests(1);
    settle(&mut screen);
    let actions = screen.click((80.0, 130.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::Clear))), "the chosen one is taken back: {actions:?}");
    // The back button (top left of the page) goes home: the home's audio tile is there again.
    screen.click((36.0, 76.0));
    settle(&mut screen);
    let actions = screen.click((560.0, 196.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(_))), "back home: {actions:?}");
}

#[test]
fn changing_screens_fades_the_old_picture_away_and_then_rests() {
    let mut screen = Screen::new(demo_snapshot());
    settle(&mut screen);
    assert!(!screen.out(200).animating, "the home rests");
    // Open the audio page with the tile's arrow: the next picture still shows the old screen fading.
    screen.click((666.0, 196.0));
    assert!(screen.out(16).animating, "the change is animated");
    save(&screen, "transition_start");
    screen.out(70);
    save(&screen, "transition_mid");
    assert!(screen.out(100).animating, "and still is a bit later");
    screen.out(400);
    assert!(!screen.out(16).animating, "and it ends");
}

#[test]
fn the_sound_pictures_glide_between_measurements_and_ask_for_frames_only_while_shown() {
    let mut snap = demo_snapshot();
    snap.prefs.fx.advanced = true;
    snap.spectrum = fake_spectrum();
    snap.input_peak = 0.001; // -60 dB
    let mut screen = Screen::new(snap);
    screen.ui.set_page_for_tests(1);
    screen.ui.set_audio_tab_for_tests(1); // the gate: its meter
    settle(&mut screen);
    assert!(screen.out(16).live, "the gate's meter follows the sound");
    assert!(screen.ui.wants_live() && !screen.ui.wants_spectrum(), "and only the equalizer needs the spectrum");
    let before = screen.ui.meter_db_for_tests();
    assert!((before + 60.0).abs() < 1.0, "it has reached the level: {before}");
    // A loud sound: the meter rises over a few frames, it does not jump to the new level at once.
    screen.snap.input_peak = 0.5; // -6 dB
    screen.out(16);
    let one = screen.ui.meter_db_for_tests();
    assert!(one > before + 3.0 && one < -6.0, "one frame moves it part of the way: {one}");
    for _ in 0..10 {
        screen.out(16);
    }
    assert!(screen.ui.meter_db_for_tests() > -8.0, "and it gets there");
    // Then silence: it falls slowly, like a meter.
    screen.snap.input_peak = 0.0;
    screen.out(16);
    let fall = screen.ui.meter_db_for_tests();
    assert!(fall > -20.0, "it does not drop at once: {fall}");
    // The equalizer wants the spectrum too; the cleaning tab and the simple page need no frames.
    screen.ui.set_audio_tab_for_tests(0);
    assert!(screen.out(16).live && screen.ui.wants_spectrum());
    screen.ui.set_audio_tab_for_tests(3);
    assert!(!screen.out(16).live, "the cleaning tab shows nothing that moves");
    screen.ui.set_page_for_tests(0);
    assert!(!screen.out(16).live, "nor does the home");
}

#[test]
fn presets_open_from_each_advanced_tab_and_apply_save_and_delete() {
    use materialmic::fx::{FxSet, Part};
    let mut snap = demo_snapshot();
    snap.prefs.fx.advanced = true;
    snap.prefs.fx.saved.gate.push(materialmic::fx::Named { name: "1".into(), set: snap.prefs.fx.gate_set() });
    let mut screen = Screen::new(snap);
    screen.ui.set_page_for_tests(1);
    for (tab, name) in [(0u8, "eq"), (1, "gate"), (2, "comp")] {
        screen.ui.set_audio_tab_for_tests(tab);
        settle(&mut screen);
        let at = screen.ui.preset_button_for_tests(match tab { 0 => Part::Eq, 1 => Part::Gate, _ => Part::Comp });
        assert!(at.0 > 0.0, "the button was drawn");
        assert!(screen.click(at).is_empty(), "opening the menu changes nothing");
        settle(&mut screen);
        save(&screen, &format!("presets_{name}_open"));
        // The first ready-made one is the first row of the menu.
        let first = (at.0, at.1 + 28.0 + 4.0 + 8.0 + 20.0);
        let want = match tab { 0 => FxSet::Ready(Part::Eq, 0), 1 => FxSet::Ready(Part::Gate, 0), _ => FxSet::Ready(Part::Comp, 0) };
        let got = screen.click(first);
        assert_eq!(got, vec![Action::Fx(want)], "tab {tab}");
        settle(&mut screen);
    }
}

#[test]
fn the_right_button_removes_a_band_and_ctrl_z_asks_to_take_a_change_back() {
    use materialmic::fx::FxSet;
    let mut snap = demo_snapshot();
    snap.prefs.fx.advanced = true;
    let mut screen = Screen::new(snap);
    screen.ui.set_page_for_tests(1);
    screen.ui.set_audio_tab_for_tests(0);
    settle(&mut screen);
    let at = screen.ui.eq_node_for_tests(2);
    assert!(at.0 > 0.0, "the point is drawn");
    out_of(&mut screen, Input { mouse: at, ..Input::default() });
    let out = out_of(&mut screen, Input { mouse: at, right_click: true, ..Input::default() });
    assert_eq!(out.actions, vec![Action::Fx(FxSet::RemoveBand(2))]);
    // Away from any point, the right button does nothing.
    let away = (at.0 + 5.0, at.1 + 120.0);
    out_of(&mut screen, Input { mouse: away, ..Input::default() });
    let out = out_of(&mut screen, Input { mouse: away, right_click: true, ..Input::default() });
    assert!(out.actions.is_empty());
    // Ctrl+Z and Ctrl+Shift+Z on the audio page.
    let out = out_of(&mut screen, Input { undo: true, ..Input::default() });
    assert_eq!(out.actions, vec![Action::FxUndo]);
    let out = out_of(&mut screen, Input { redo: true, ..Input::default() });
    assert_eq!(out.actions, vec![Action::FxRedo]);
    // On the main window they mean nothing.
    screen.ui.set_page_for_tests(0);
    let out = out_of(&mut screen, Input { undo: true, ..Input::default() });
    assert!(out.actions.is_empty());
}

#[test]
fn the_header_has_one_presets_menu_for_the_whole_treatment_in_both_modes() {
    use materialmic::fx::{FxSet, Part};
    for advanced in [false, true] {
        let mut snap = demo_snapshot();
        snap.prefs.fx.advanced = advanced;
        let mut screen = Screen::new(snap);
        screen.ui.set_page_for_tests(1);
        settle(&mut screen);
        let at = screen.ui.preset_button_for_tests(Part::All);
        assert!(at.0 > 0.0, "the button is in the header");
        assert!(screen.click(at).is_empty());
        settle(&mut screen);
        save(&screen, &format!("presets_all_{}", if advanced { "adv" } else { "simple" }));
        // The first row is the first ready-made setting; the last is "restore the default".
        let first = (at.0, at.1 + 14.0 + 4.0 + 8.0 + 20.0);
        assert_eq!(screen.click(first), vec![Action::Fx(FxSet::Ready(Part::All, 0))]);
        settle(&mut screen);
    }
}

#[test]
fn preview_the_gate_meter_at_low_and_high_levels_and_the_audio_tile_hover() {
    let mut snap = demo_snapshot();
    snap.prefs.fx.advanced = true;
    snap.prefs.fx.gate_on = true;
    for (name, peak) in [("low", 0.0001f32), ("mid", 0.01), ("high", 0.7)] {
        let mut s = snap.clone();
        s.input_peak = peak;
        let mut screen = Screen::new(s);
        screen.ui.set_page_for_tests(1);
        screen.ui.set_audio_tab_for_tests(1);
        settle(&mut screen);
        save(&screen, &format!("meter_{name}"));
    }
    let mut screen = Screen::new(snap);
    settle(&mut screen);
    let at = screen.ui.audio_arrow_for_tests();
    out_of(&mut screen, Input { mouse: at, ..Input::default() });
    for _ in 0..8 {
        out_of(&mut screen, Input { mouse: at, ..Input::default() });
    }
    save(&screen, "tile_hover_arrow");
}

/// Decodes the code drawn in the window, or panics.
fn read_code(screen: &Screen) -> String {
    let (w, h) = (screen.cv.width() as usize, screen.cv.height() as usize);
    let data = screen.cv.pixmap().data().to_vec();
    let mut img = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| {
        let i = (y * w + x) * 4;
        ((data[i] as u32 * 30 + data[i + 1] as u32 * 59 + data[i + 2] as u32 * 11) / 100) as u8
    });
    let grids = img.detect_grids();
    assert_eq!(grids.len(), 1, "one code found");
    grids[0].decode().expect("the code decodes").1
}

fn qr_snapshot() -> (materialmic::app::Snapshot, String) {
    use materialmic::app::QrView;
    use materialmic::qrpair::{modules, Offer, QrSession};
    let session = QrSession::new();
    let offer = Offer::new(&session, "00112233445566778899aabbccddeeff", "Meu PC", 51234, vec!["192.168.0.12".parse().unwrap(), "10.0.0.7".parse().unwrap()]);
    let link = offer.to_link();
    let (width, squares) = modules(&link).unwrap();
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.qr = Some(QrView { width, modules: std::sync::Arc::new(squares) });
    (snap, link)
}

#[test]
fn the_add_device_dialog_draws_a_code_a_camera_can_read_in_light_and_dark() {
    for dark in [false, true] {
        let (snap, link) = qr_snapshot();
        let mut screen = Screen::sized(snap, DEFAULT_SIZE, dark);
        screen.ui.open_qr_for_tests();
        settle(&mut screen);
        save(&screen, if dark { "qr_dark" } else { "qr_light" });
        assert_eq!(read_code(&screen), link, "it carries the link (dark = {dark})");
    }
}

#[test]
fn the_code_still_reads_after_its_shapes_have_turned() {
    let (snap, link) = qr_snapshot();
    let mut screen = Screen::new(snap);
    screen.ui.open_qr_for_tests();
    let frame = |screen: &mut Screen, reduce_motion: bool| {
        screen.frame(Input { dt: 0.25, mouse: (5.0, 300.0), reduce_motion, ..Input::default() });
    };
    // Twenty seconds in which shapes turn now and then (every turn is a quarter turn clockwise)...
    for _ in 0..80 {
        frame(&mut screen, false);
    }
    assert!(screen.ui.qr_turns_for_tests() >= 4, "turns: {}", screen.ui.qr_turns_for_tests());
    // ...and then they are all where they were headed.
    frame(&mut screen, true);
    frame(&mut screen, true);
    save(&screen, "qr_turned");
    assert_eq!(read_code(&screen), link);
}

#[test]
fn the_add_device_dialog_closes_with_escape_and_takes_the_code_away() {
    let mut snap = demo_snapshot();
    snap.qr = None;
    let mut screen = Screen::new(snap);
    screen.ui.open_qr_for_tests();
    settle(&mut screen);
    let actions = screen.frame(Input { escape: true, ..Input::default() });
    assert!(actions.contains(&Action::QrClose), "got {actions:?}");
}

#[test]
fn phones_found_on_the_network_are_listed_and_can_be_invited() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.pairable = vec![("p1".into(), "Galaxy S20 FE".into()), ("p2".into(), "Pixel".into())];
    let mut screen = Screen::new(snap);
    screen.ui.open_qr_for_tests();
    settle(&mut screen);
    save(&screen, "qr_phones");
    let actions = screen.click((638.0, 297.0));
    assert!(actions.contains(&Action::Invite("p1".into())), "got {actions:?}");

    // While one is being asked its button gives way to a note, and a refusal shows under it.
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.pairable = vec![("p1".into(), "Galaxy S20 FE".into()), ("p2".into(), "Pixel".into())];
    snap.inviting = Some("p1".into());
    snap.invite_result = Some(("p2".into(), true));
    let mut screen = Screen::new(snap);
    screen.ui.open_qr_for_tests();
    settle(&mut screen);
    save(&screen, "qr_phones_asking");
}

#[test]
fn tab_moves_a_focus_ring_and_enter_activates_what_has_it() {
    let mut screen = Screen::new(demo_snapshot());
    settle(&mut screen);
    let pixels = |screen: &Screen| screen.cv.pixmap().data().to_vec();
    let plain = pixels(&screen);
    let mut actions = Vec::new();
    // Tab through the first few things: every step draws a ring somewhere else.
    let mut seen = vec![plain.clone()];
    for _ in 0..4 {
        screen.frame(Input { tab: 1, mouse: (5.0, 300.0), ..Input::default() });
        settle(&mut screen);
        let now = pixels(&screen);
        assert!(!seen.contains(&now), "the focus ring did not move");
        seen.push(now);
    }
    save(&screen, "focus_ring");
    // Shift+Tab moves the ring back: not where it was.
    screen.frame(Input { tab: -1, mouse: (5.0, 300.0), ..Input::default() });
    settle(&mut screen);
    assert_ne!(pixels(&screen), seen[4]);
    // Enter does what a click on that widget does (something happens).
    let pixels_before = pixels(&screen);
    actions.extend(screen.frame(Input { activate: true, mouse: (5.0, 300.0), ..Input::default() }));
    settle(&mut screen);
    let after = pixels(&screen);
    assert!(!actions.is_empty() || after != pixels_before, "Enter did nothing");
    // A click of the mouse takes the ring away.
    screen.click((5.0, 300.0));
    settle(&mut screen);
}

#[test]
fn the_arrow_keys_move_the_focus_ring_toward_what_is_nearest() {
    let mut screen = Screen::new(demo_snapshot());
    settle(&mut screen);
    let pixels = |screen: &Screen| screen.cv.pixmap().data().to_vec();
    let plain = pixels(&screen);
    let mut arrow = |screen: &mut Screen, dir: (i8, i8)| {
        screen.frame(Input { arrow: dir, mouse: (5.0, 300.0), ..Input::default() });
        settle(screen);
        pixels(screen)
    };
    // The first arrow lands somewhere (the ring shows up).
    let first = arrow(&mut screen, (1, 0));
    assert!(first != plain, "no focus ring after the first arrow");
    // Down moves it somewhere else; Up moves it again; Left and Right too (the ring never stays still while
    // there is something in that direction, and never disappears).
    let down = arrow(&mut screen, (0, 1));
    assert!(down != first, "Down did not move the ring");
    save(&screen, "focus_arrows");
    let up = arrow(&mut screen, (0, -1));
    assert!(up != down, "Up did not move the ring");
    assert!(up != plain);
    let mut seen = vec![up.clone()];
    for dir in [(1, 0), (0, 1), (-1, 0), (0, 1), (0, 1)] {
        let now = arrow(&mut screen, dir);
        assert!(now != plain, "the ring went away");
        seen.push(now);
    }
    assert!(seen.windows(2).any(|w| w[0] != w[1]), "the ring never moved");
    // Enter on the one that has the focus does what a click does.
    let before = pixels(&screen);
    let actions = screen.frame(Input { activate: true, mouse: (5.0, 300.0), ..Input::default() });
    settle(&mut screen);
    assert!(!actions.is_empty() || pixels(&screen) != before, "Enter did nothing");
}

#[test]
fn nothing_behind_a_dialog_gets_the_keyboard_focus() {
    let mut snap = demo_snapshot();
    snap.phones = vec![("id1".into(), "Galaxy".into())];
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    // Many Tabs and an Enter: the mute button behind the dialog must not be pressed by it.
    let mut all = Vec::new();
    for _ in 0..3 {
        all.extend(screen.frame(Input { tab: 1, mouse: (5.0, 300.0), ..Input::default() }));
        all.extend(screen.frame(Input { activate: true, mouse: (5.0, 300.0), ..Input::default() }));
    }
    assert!(!all.iter().any(|a| matches!(a, Action::Mute(_))), "got {all:?}");
}

#[test]
fn the_connection_page_checks_what_a_phone_needs() {
    for (dark, name) in [(false, "connection_light"), (true, "connection_dark")] {
        let mut snap = demo_snapshot();
        snap.phone = None;
        snap.phones = vec![("id1".into(), "Galaxy".into())];
        snap.output.devices = vec!["Speakers".into()];
        snap.output.current = "Speakers (Realtek)".into();
        let mut screen = Screen::sized(snap, DEFAULT_SIZE, dark);
        screen.ui.open_prefs_page_for_tests(4);
        settle(&mut screen);
        save(&screen, name);
    }
}

/// Opens the whole treatment's presets menu and clicks the saved setting's row at `dx` from the button's center.
fn click_saved_row(screen: &mut Screen, dx: f32) -> Vec<Action> {
    use materialmic::fx::Part;
    let at = screen.ui.preset_button_for_tests(Part::All);
    assert!(screen.click(at).is_empty());
    settle(screen);
    save(screen, "presets_saved_row");
    let y = at.1 + 20.0 + 4.0 + 8.0 + 20.0 + 4.0 * 40.0;
    let got = screen.click((at.0 + dx, y));
    settle(screen);
    got
}

#[test]
fn a_saved_setting_is_renamed_with_the_pencil_in_its_row() {
    use materialmic::fx::{FxSet, Named, Part};
    let mut snap = demo_snapshot();
    snap.prefs.fx.saved.all.push(Named { name: "1".into(), set: snap.prefs.fx.all_set() });
    let mut screen = Screen::new(snap);
    screen.ui.set_page_for_tests(1);
    settle(&mut screen);
    // Find the pencil: clicking along the row, the only place that asks for a rename.
    let mut pencil = None;
    for dx in (-60..170).step_by(4) {
        let got = click_saved_row(&mut screen, dx as f32);
        if got.iter().any(|a| matches!(a, Action::FxRename(..))) {
            pencil = Some(dx as f32);
            break;
        }
        if got.iter().any(|a| matches!(a, Action::Fx(FxSet::Delete(..)))) {
            panic!("the cross was reached before the pencil at {dx}");
        }
    }
    let dx = pencil.expect("a pencil in the saved row");
    // The window to rename opens (it starts with the old name); Escape closes it with nothing changed.
    save(&screen, "rename_dialog");
    assert!(screen.frame(Input { escape: true, ..Input::default() }).is_empty());
    settle(&mut screen);
    // Again: type a name and press Enter.
    click_saved_row(&mut screen, dx);
    for _ in 0..20 {
        screen.frame(Input { key: Some((0, 0x08)), ..Input::default() });
    }
    screen.frame(Input { typed: "Live".into(), ..Input::default() });
    save(&screen, "rename_typed");
    let got = screen.frame(Input { key: Some((0, 0x0D)), ..Input::default() });
    assert_eq!(got, vec![Action::FxRename(Part::All, 0, "Live".into())]);
    // The window goes away; a second Enter does nothing.
    settle(&mut screen);
    assert!(screen.frame(Input { key: Some((0, 0x0D)), ..Input::default() }).is_empty());
    // Once more: Cancel and a click outside both close it without an action.
    click_saved_row(&mut screen, dx);
    assert!(screen.click((10.0, 300.0)).iter().all(|a| !matches!(a, Action::FxRename(..))));
    settle(&mut screen);
    let after = screen.frame(Input { key: Some((0, 0x0D)), ..Input::default() });
    assert!(after.is_empty(), "closed for good: {after:?}");
    settle(&mut screen);
    save(&screen, "rename_after_close");
}

#[cfg(feature = "deep")]
#[test]
fn strong_isolation_is_a_switch_on_the_advanced_cleaning_tab() {
    use materialmic::fx::FxSet;
    let mut snap = demo_snapshot();
    snap.prefs.fx.advanced = true;
    let mut off = Screen::new(snap.clone());
    off.ui.set_page_for_tests(1);
    off.ui.set_audio_tab_for_tests(3);
    settle(&mut off);
    save(&off, "cleaning_deep_off");
    let mut probe = Screen::new(snap.clone());
    probe.ui.set_page_for_tests(1);
    probe.ui.set_audio_tab_for_tests(3);
    settle(&mut probe);
    let got = probe.click((656.0, 352.0));
    let found = got.iter().any(|a| matches!(a, Action::Fx(FxSet::Deep(true)))).then_some(());
    assert!(found.is_some(), "the switch asks for the strong isolation");
    snap.prefs.fx.deep = true;
    let mut on = Screen::new(snap);
    on.ui.set_page_for_tests(1);
    on.ui.set_audio_tab_for_tests(3);
    settle(&mut on);
    save(&on, "cleaning_deep_on");
}

#[cfg(not(feature = "deep"))]
#[test]
fn the_usual_build_offers_to_get_the_strong_isolation() {
    use materialmic::fx::FxSet;
    use materialmic::update::StrongState;
    let mut snap = demo_snapshot();
    snap.prefs.fx.advanced = true;
    let mut screen = Screen::new(snap.clone());
    screen.ui.set_page_for_tests(1);
    screen.ui.set_audio_tab_for_tests(3);
    settle(&mut screen);
    save(&screen, "cleaning_get_deep");
    let got = screen.click((650.0, 352.0));
    assert!(got.iter().all(|a| !matches!(a, Action::Fx(FxSet::Deep(_)))), "there is no switch to flip");
    assert!(got.iter().any(|a| matches!(a, Action::InstallStrong)), "the button asks for it: {got:?}");

    // While it downloads the button waits and does not ask again.
    snap.strong = StrongState::Working;
    let mut busy = Screen::new(snap.clone());
    busy.ui.set_page_for_tests(1);
    busy.ui.set_audio_tab_for_tests(3);
    settle(&mut busy);
    save(&busy, "cleaning_getting_deep");
    let got = busy.click((650.0, 352.0));
    assert!(got.iter().all(|a| !matches!(a, Action::InstallStrong)), "no second request: {got:?}");

    // When it failed, a notice says so (and the button is back).
    snap.strong = StrongState::Failed;
    let mut failed = Screen::new(snap);
    failed.ui.set_page_for_tests(1);
    failed.ui.set_audio_tab_for_tests(3);
    for _ in 0..8 {
        failed.frame(Input { mouse: (5.0, 300.0), ..Input::default() });
    }
    save(&failed, "cleaning_get_deep_failed");
}

#[test]
fn the_english_home_and_audio_pages_draw() {
    use materialmic::strings::EN;
    let mut snap = demo_snapshot();
    snap.prefs.fx.enabled = true;
    snap.prefs.fx.advanced = true;
    snap.prefs.fx.eq_on = true;
    snap.prefs.fx.bands[0].gain = 4.0;
    snap.prefs.fx.bands[3].gain = 3.0;
    snap.prefs.fx.comp_on = true;
    snap.prefs.fx.gate_on = true;
    snap.prefs.fx.high_pass = true;
    snap.spectrum = fake_spectrum();
    snap.gate_db = -48.0;
    snap.pc_name = "Desktop".into();
    for dark in [false, true] {
        let theme = if dark { "dark" } else { "light" };
        let mut home_snap = demo_snapshot();
        home_snap.pc_name = "Desktop".into();
        let mut home = Screen::in_language(home_snap, DEFAULT_SIZE, dark, &EN);
        settle(&mut home);
        save(&home, &format!("en_home_{theme}"));
        let mut audio = Screen::in_language(snap.clone(), DEFAULT_SIZE, dark, &EN);
        audio.ui.set_page_for_tests(1);
        settle(&mut audio);
        save(&audio, &format!("en_audio_{theme}"));
    }
}

#[test]
fn the_about_page_shows_the_updates() {
    use materialmic::update::{Mode, Status};
    for (status, label) in [
        (Status::UpToDate, "uptodate"),
        (Status::Available("0.1.0".into()), "available"),
        (Status::Installing("0.1.0".into()), "installing"),
        (Status::Failed(Some("0.1.0".into())), "failed"),
    ] {
        for (dark, theme) in [(false, "light"), (true, "dark")] {
            let mut snap = demo_snapshot();
            snap.update = status.clone();
            snap.prefs.update_mode = Mode::Notify;
            let mut screen = Screen::in_language(snap, DEFAULT_SIZE, dark, &materialmic::strings::EN);
            screen.ui.open_prefs_page_for_tests(5);
            settle(&mut screen);
            save(&screen, &format!("about_{label}_{theme}"));
        }
        // The same in Portuguese, where the sentences are longer than the room beside the button.
        let mut snap = demo_snapshot();
        snap.update = status.clone();
        let mut pt = Screen::new(snap);
        pt.ui.open_prefs_page_for_tests(5);
        settle(&mut pt);
        save(&pt, &format!("about_pt_{label}"));
    }
}

#[test]
fn the_update_buttons_and_choice_send_their_actions() {
    use materialmic::update::{Mode, Status};
    let mut snap = demo_snapshot();
    snap.update = Status::Available("0.1.0".into());
    snap.prefs.update_mode = Mode::Notify;
    let mut screen = Screen::in_language(snap, DEFAULT_SIZE, false, &materialmic::strings::EN);
    screen.ui.open_prefs_page_for_tests(5);
    settle(&mut screen);
    let got = screen.click((546.0, 346.0));
    assert!(got.iter().any(|a| matches!(a, Action::UpdateInstall)), "the update button asks to install: {got:?}");
    let got = screen.click((572.0, 396.0));
    assert!(got.iter().any(|a| matches!(a, Action::UpdateMode(Mode::Auto))), "Automatic can be chosen: {got:?}");
    let got = screen.click((330.0, 396.0));
    assert!(got.iter().any(|a| matches!(a, Action::UpdateMode(Mode::Off))), "Do not check can be chosen: {got:?}");
    // With nothing new, the button looks for one.
    let mut screen = Screen::in_language(demo_snapshot(), DEFAULT_SIZE, false, &materialmic::strings::EN);
    screen.ui.open_prefs_page_for_tests(5);
    settle(&mut screen);
    let got = screen.click((546.0, 346.0));
    assert!(got.iter().any(|a| matches!(a, Action::UpdateCheck)), "the button looks for a new version: {got:?}");
}

/// A key with modifiers (2 Ctrl, 4 Shift) in the naming window's field.
fn key_in_field(screen: &mut Screen, mods: u32, vk: u32) -> materialmic::ui::FrameOut {
    screen.now += 200;
    let input = Input { mouse: (5.0, 300.0), key: Some((mods, vk)), now_ms: screen.now, dt: 0.2, ..Input::default() };
    screen.ui.frame(&mut screen.cv, &screen.snap, &input)
}

#[test]
fn text_fields_select_copy_cut_and_jump_by_words() {
    let mut screen = Screen::new(demo_snapshot());
    screen.ui.open_name_dialog_for_tests("one two three");
    settle(&mut screen);
    save(&screen, "field_start");
    // Ctrl+A then Ctrl+C: the whole text goes to the clipboard.
    key_in_field(&mut screen, 0b10, 0x41);
    save(&screen, "field_selected");
    let out = key_in_field(&mut screen, 0b10, 0x43);
    assert_eq!(out.copy.as_deref(), Some("one two three"));
    // Typing over a selection replaces it.
    screen.frame(Input { typed: "x".into(), ..Input::default() });
    let out = key_in_field(&mut screen, 0b10, 0x41);
    assert!(out.copy.is_none(), "Ctrl+A alone copies nothing");
    assert_eq!(key_in_field(&mut screen, 0b10, 0x43).copy.as_deref(), Some("x"));
    // Back to the three words: Ctrl+Backspace takes the last word, Shift+Left selects letters, Ctrl+X cuts them.
    key_in_field(&mut screen, 0, 0x08);
    screen.frame(Input { typed: "one two three".into(), ..Input::default() });
    key_in_field(&mut screen, 0b10, 0x08);
    key_in_field(&mut screen, 0b10, 0x41);
    assert_eq!(key_in_field(&mut screen, 0b10, 0x43).copy.as_deref(), Some("one two "));
    key_in_field(&mut screen, 0, 0x23); // End
    key_in_field(&mut screen, 0b100, 0x25); // Shift+Left
    key_in_field(&mut screen, 0b100, 0x25);
    let out = key_in_field(&mut screen, 0b10, 0x58);
    assert_eq!(out.copy.as_deref(), Some("o "));
    key_in_field(&mut screen, 0b10, 0x41);
    assert_eq!(key_in_field(&mut screen, 0b10, 0x43).copy.as_deref(), Some("one tw"));
    // Ctrl+Left jumps a word, Shift+Home selects to the start.
    key_in_field(&mut screen, 0, 0x23);
    key_in_field(&mut screen, 0b10, 0x25);
    key_in_field(&mut screen, 0b100, 0x24);
    assert_eq!(key_in_field(&mut screen, 0b10, 0x43).copy.as_deref(), Some("one "));
    save(&screen, "field_selection");
}

#[test]
fn a_click_in_a_text_field_puts_the_caret_there() {
    let mut screen = Screen::new(demo_snapshot());
    screen.ui.open_name_dialog_for_tests("abcdef");
    settle(&mut screen);
    // The field starts where the dialog does; a click at its far left puts the caret before the first letter.
    let at = (DEFAULT_SIZE.0 / 2.0 - 180.0 + 24.0 + 17.0, DEFAULT_SIZE.1 / 2.0 - 107.0 + 64.0 + 36.0);
    screen.click(at);
    screen.frame(Input { typed: "X".into(), ..Input::default() });
    key_in_field(&mut screen, 0b10, 0x41);
    assert_eq!(key_in_field(&mut screen, 0b10, 0x43).copy.as_deref(), Some("Xabcdef"));
}

#[test]
fn the_phones_list_says_when_each_phone_connected_last() {
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = vec![("id1".into(), "Galaxy".into()), ("id2".into(), "Pixel".into()), ("id3".into(), "Old tablet".into())];
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    snap.phone_stats = vec![("id1".into(), 12, now - 3 * 3600), ("id2".into(), 1, now - 5 * 86_400), ("id3".into(), 0, 0)];
    snap.nearby = vec!["id1".into()];
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    save(&screen, "phones_last_seen");
}

#[test]
fn the_simple_page_shows_the_equalizer_as_bars_or_as_a_graph() {
    for (dark, name) in [(false, "light"), (true, "dark")] {
        let mut snap = demo_snapshot();
        snap.prefs.fx.high_pass = true;
        let mut screen = Screen::sized(snap, DEFAULT_SIZE, dark);
        screen.ui.set_page_for_tests(1);
        settle(&mut screen);
        let bars = screen.cv.pixmap().data().to_vec();
        save(&screen, &format!("simple_eq_bars_{name}"));
        screen.ui.set_eq_graph_view_for_tests(true);
        settle(&mut screen);
        assert!(screen.cv.pixmap().data() != &bars[..], "the graph did not replace the bars");
        save(&screen, &format!("simple_eq_graph_{name}"));
    }
}

#[test]
fn an_effect_tile_turns_on_from_its_body_and_its_shape_answers_the_pointer() {
    use materialmic::fx::FxSet;
    let mut snap = demo_snapshot();
    snap.prefs.fx.enabled = true;
    snap.prefs.fx.comp_on = true;
    snap.prefs.fx.high_pass = true;
    // The gate tile's body (not its button, arrow or slider) asks for the gate.
    let mut screen = Screen::new(snap.clone());
    screen.ui.set_page_for_tests(1);
    settle(&mut screen);
    let actions = screen.click((620.0, 262.0));
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::GateOn(true)))), "{actions:?}");
    // Its slider moves the value without turning the effect on.
    let mut screen = Screen::new(snap.clone());
    screen.ui.set_page_for_tests(1);
    settle(&mut screen);
    let actions = screen.click((640.0, 318.0));
    assert!(!actions.iter().any(|a| matches!(a, Action::Fx(FxSet::GateOn(_)))), "{actions:?}");
    assert!(actions.iter().any(|a| matches!(a, Action::Fx(FxSet::GateDb(_) | FxSet::GateMargin(_)))), "{actions:?}");
    // The noise cleaning tile turns the phone's suppressor on or off, from its body as from its button.
    for at in [(620.0, 450.0), (596.0, 390.0)] {
        let mut screen = Screen::new(snap.clone());
        screen.ui.set_page_for_tests(1);
        settle(&mut screen);
        let actions = screen.click(at);
        assert!(actions.iter().any(|a| matches!(a, Action::Noise(_))), "{at:?} {actions:?}");
    }
    // The pointer over a tile moves its corners and pressing squeezes it: the pictures differ.
    let mut still = Screen::new(snap.clone());
    still.ui.set_page_for_tests(1);
    settle(&mut still);
    let corner = |s: &Screen| s.cv.pixmap().data().to_vec();
    let rest = corner(&still);
    let mut over = Screen::new(snap.clone());
    over.ui.set_page_for_tests(1);
    settle(&mut over);
    for _ in 0..8 {
        over.frame(Input { mouse: (620.0, 262.0), ..Input::default() });
    }
    save(&over, "tile_hover");
    assert_ne!(rest, corner(&over), "hovering changes the tile's shape");
    for _ in 0..8 {
        over.frame(Input { mouse: (620.0, 262.0), down: true, pressed: true, ..Input::default() });
    }
    save(&over, "tile_press");
    assert_ne!(corner(&over), rest);
    // The tiles' colors follow the accent the person chose (Material You), whatever it is.
    for (accent, dark, name) in [([0x10, 0x7c, 0x10], true, "tile_green_dark"), ([0xe8, 0x11, 0x23], false, "tile_red_light")] {
        let mut screen = Screen::sized(snap.clone(), DEFAULT_SIZE, dark);
        screen.ui = Ui::new(palette(Some(accent), dark), &PT);
        screen.ui.set_page_for_tests(1);
        settle(&mut screen);
        save(&screen, name);
    }
}

#[test]
fn the_mouse_side_buttons_go_back_and_forward_and_the_logo_goes_home() {
    let mut screen = Screen::new(demo_snapshot());
    screen.ui.set_page_for_tests(1);
    screen.ui.open_detail_for_tests(2);
    settle(&mut screen);
    assert_eq!(screen.ui.audio_detail_for_tests(), Some(2));
    // Back: from the detail page to the audio screen, then to the first screen.
    screen.frame(Input { nav: -1, ..Input::default() });
    settle(&mut screen);
    assert_eq!(screen.ui.audio_detail_for_tests(), None);
    assert_eq!(screen.ui.page_for_tests(), 1);
    screen.frame(Input { nav: -1, ..Input::default() });
    settle(&mut screen);
    assert_eq!(screen.ui.page_for_tests(), 0);
    // Forward goes down again, one screen at a time as back did it.
    screen.frame(Input { nav: 1, ..Input::default() });
    settle(&mut screen);
    assert_eq!(screen.ui.page_for_tests(), 1);
    assert_eq!(screen.ui.audio_detail_for_tests(), None);
    // Back with a dialog open only closes the dialog.
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    screen.frame(Input { nav: -1, ..Input::default() });
    settle(&mut screen);
    assert_eq!(screen.ui.page_for_tests(), 1);
    // The logo in the corner is the way home.
    screen.click((32.0, 26.0));
    settle(&mut screen);
    assert_eq!(screen.ui.page_for_tests(), 0);
}

#[test]
fn going_into_a_page_never_dips_to_the_empty_background_on_the_way() {
    // The old screen stays whole under the new one while it fades in, so at no moment is the content area empty.
    let ink = |s: &Screen| {
        let pm = s.cv.pixmap();
        let w = pm.width() as usize;
        let d = pm.data();
        let bg = [d[(300 * w + 2) * 4], d[(300 * w + 2) * 4 + 1], d[(300 * w + 2) * 4 + 2]];
        let mut n = 0usize;
        for y in 130..520usize {
            for x in 24..(w - 24) {
                let i = (y * w + x) * 4;
                if d[i] != bg[0] || d[i + 1] != bg[1] || d[i + 2] != bg[2] {
                    n += 1;
                }
            }
        }
        n
    };
    for dark in [false, true] {
        let mut screen = Screen::sized(demo_snapshot(), DEFAULT_SIZE, dark);
        screen.ui.set_page_for_tests(1);
        settle(&mut screen);
        let start = ink(&screen);
        screen.ui.open_detail_for_tests(2);
        let mut least = usize::MAX;
        for _ in 0..24 {
            screen.out(16);
            least = least.min(ink(&screen));
        }
        settle(&mut screen);
        let end = ink(&screen);
        assert!(least * 10 >= start.min(end) * 6, "dark={dark}: the content area was nearly empty ({least} of {start}/{end})");
    }
}

#[test]
fn every_style_of_color_paints_the_app_and_the_choice_is_asked_for() {
    for (scheme, dark) in [(0u8, false), (1, false), (2, false), (3, false), (4, false), (1, true), (2, true), (4, true)] {
        let mut snap = demo_snapshot();
        snap.prefs.scheme = scheme;
        let mut screen = Screen::sized(snap.clone(), DEFAULT_SIZE, dark);
        screen.ui = Ui::new(palette_styled(None, dark, false, scheme), &PT);
        screen.ui.set_page_for_tests(1);
        settle(&mut screen);
        save(&screen, &format!("scheme{scheme}_{}_audio", if dark { "dark" } else { "light" }));
        let mut prefs = Screen::sized(snap, DEFAULT_SIZE, dark);
        prefs.ui = Ui::new(palette_styled(None, dark, false, scheme), &PT);
        prefs.ui.open_prefs_page_for_tests(1);
        settle(&mut prefs);
        save(&prefs, &format!("scheme{scheme}_{}_prefs", if dark { "dark" } else { "light" }));
    }
    // Every kind of window in the expressive style.
    for dark in [false, true] {
        let mut snap = demo_snapshot();
        snap.prefs.scheme = 2;
        let mk = |snap: &Snapshot| {
            let mut s = Screen::sized(snap.clone(), DEFAULT_SIZE, dark);
            s.ui = Ui::new(palette_styled(None, dark, false, 2), &PT);
            s
        };
        let d = if dark { "dark" } else { "light" };
        let mut home = mk(&snap);
        settle(&mut home);
        save(&home, &format!("scheme2_{d}_home"));
        let mut eq = mk(&snap);
        eq.ui.set_page_for_tests(1);
        eq.ui.open_detail_for_tests(0);
        settle(&mut eq);
        save(&eq, &format!("scheme2_{d}_eq"));
        let mut gate = mk(&snap);
        gate.ui.set_page_for_tests(1);
        gate.ui.open_detail_for_tests(1);
        settle(&mut gate);
        save(&gate, &format!("scheme2_{d}_gate"));
        let mut phones = mk(&snap);
        phones.ui.open_phones_for_tests();
        settle(&mut phones);
        save(&phones, &format!("scheme2_{d}_phones"));
        for page in 0..4usize {
            let mut pr = mk(&snap);
            pr.ui.open_prefs_page_for_tests(page);
            settle(&mut pr);
            save(&pr, &format!("scheme2_{d}_prefs{page}"));
        }
    }
    // The expressive style on other accents too.
    for (name, accent) in [("green", [0x10, 0x7c, 0x10]), ("orange", [0xf7, 0x63, 0x0c]), ("blue", [0x00, 0x78, 0xd4])] {
        for dark in [false, true] {
            let mut snap = demo_snapshot();
            snap.prefs.scheme = 2;
            let mut screen = Screen::sized(snap, DEFAULT_SIZE, dark);
            screen.ui = Ui::new(palette_styled(Some(accent), dark, false, 2), &PT);
            screen.ui.set_page_for_tests(1);
            settle(&mut screen);
            save(&screen, &format!("scheme2_{name}_{}_audio", if dark { "dark" } else { "light" }));
        }
    }
}

#[test]
fn an_equalizer_node_does_not_jump_to_the_mouse_and_a_new_one_follows_it_at_once() {
    let mut screen = Screen::new(demo_snapshot());
    screen.ui.set_page_for_tests(1);
    screen.ui.open_detail_for_tests(0);
    settle(&mut screen);
    let nodes = screen.ui.eq_nodes_for_tests();
    assert!(nodes.len() >= 2, "{nodes:?}");
    // Press 9 px away from the node's center, move 30 px to the right: the node moves by 30, it does not jump.
    let (nx, ny) = nodes[1];
    let press = (nx + 7.0, ny + 5.0);
    screen.frame(Input { mouse: press, ..Input::default() });
    screen.frame(Input { mouse: press, down: true, pressed: true, ..Input::default() });
    let after_press = screen.ui.eq_nodes_for_tests()[1];
    assert!((after_press.0 - nx).abs() < 1.5 && (after_press.1 - ny).abs() < 1.5, "the node jumped: {after_press:?} from {:?}", (nx, ny));
    for k in 1..=6 {
        screen.frame(Input { mouse: (press.0 + 5.0 * k as f32, press.1), down: true, ..Input::default() });
    }
    screen.frame(Input { mouse: (press.0 + 30.0, press.1), down: true, ..Input::default() });
    let moved = screen.ui.eq_nodes_for_tests()[1];
    assert!((moved.0 - (nx + 30.0)).abs() < 2.5 && (moved.1 - ny).abs() < 2.5, "moved to {moved:?}, started at {:?}", (nx, ny));
    screen.frame(Input { mouse: (press.0 + 30.0, press.1), released: true, ..Input::default() });
    settle(&mut screen);

    // Pressing empty space makes a band that is under the mouse at once, and keeps following it, even before the
    // store has answered (the snapshot here never changes).
    let before = screen.ui.eq_nodes_for_tests().len();
    let at = (nodes[1].0 + 80.0, nodes[1].1 + 70.0);
    screen.frame(Input { mouse: at, ..Input::default() });
    let mut actions = screen.frame(Input { mouse: at, down: true, pressed: true, ..Input::default() });
    for k in 1..=5 {
        actions.extend(screen.frame(Input { mouse: (at.0 + 6.0 * k as f32, at.1 - 3.0 * k as f32), down: true, ..Input::default() }));
    }
    screen.frame(Input { mouse: (at.0 + 30.0, at.1 - 15.0), down: true, ..Input::default() });
    let now = screen.ui.eq_nodes_for_tests();
    assert_eq!(now.len(), before + 1, "the new band is drawn while it is dragged");
    let last = *now.last().unwrap();
    assert!((last.0 - (at.0 + 30.0)).abs() < 3.0 && (last.1 - (at.1 - 15.0)).abs() < 3.0, "the new node is at {last:?}, the mouse at {:?}", (at.0 + 30.0, at.1 - 15.0));
}

#[test]
fn a_frame_that_only_draws_does_not_swallow_the_order_to_forget_a_phone() {
    // In the window the pictures are drawn by frames whose orders are thrown away; the phone must still be
    // forgotten for real when its time to undo ends (it stayed in the list on the first screen before).
    let mut snap = demo_snapshot();
    snap.phone = None;
    snap.phones = vec![("id1".into(), "Galaxy".into()), ("id2".into(), "Galaxy".into())];
    let mut screen = Screen::new(snap);
    screen.ui.open_phones_for_tests();
    settle(&mut screen);
    screen.click(forget_cross_at(2, 0));
    let mut lost = Vec::new();
    for _ in 0..40 {
        lost.extend(screen.frame(Input { mouse: (5.0, 300.0), painting: true, ..Input::default() }));
    }
    assert!(!lost.iter().any(|a| matches!(a, Action::Forget(_))), "a drawing frame must not send it: {lost:?}");
    assert!(screen.ui.forget_due(screen.now), "the window is told that a frame that is looked at is due");
    let out = screen.frame(Input { mouse: (5.0, 300.0), ..Input::default() });
    assert!(out.iter().any(|a| matches!(a, Action::Forget(_))), "got {out:?}");
}
