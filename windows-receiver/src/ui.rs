//! The window's content: one screen made for the PC, drawn and hit-tested by the same code.
//!
//! This is an "immediate mode" interface: each frame runs `Ui::frame`, which lays the controls
//! out, draws them (unless the canvas is dry) and reports what the person asked for. Nothing here
//! knows about Windows, so it also runs in tests and can write PNG pictures.

use crate::app::{Action, Snapshot};
use crate::gfx::{with_alpha, Align, Canvas, Color, Rect, Weight};
use crate::strings::Strings;
use crate::theme::Palette;
use std::collections::HashMap;

mod audio;
mod prefs;
mod qr;

/// The smallest size (logical pixels) at which everything still fits, and the usual size.
pub const MIN_SIZE: (f32, f32) = (640.0, 548.0);
pub const DEFAULT_SIZE: (f32, f32) = (720.0, 568.0);
/// Height of the title bar that the window draws itself.
pub const TITLE_H: f32 = 52.0;
/// A row of the list of phones, how many show before it scrolls, and how long a forgotten phone can be brought back.
const PHONE_ROW_H: f32 = 72.0;
const PHONE_ROWS_MAX: usize = 5;
const FORGET_UNDO_MS: u64 = 3500;
/// The arrows of dropdowns turn with a spring: (stiffness, damping ratio); a little overshoot.
const CHEVRON: (f32, f32) = (320.0, 0.62);

const PAD: f32 = 16.0;
const GAP: f32 = 12.0;
const FOOTER: f32 = 26.0;
/// How long a move between screens takes.
const TRANSITION_MS: f32 = 300.0;
const POPUP_ITEM_H: f32 = 40.0;
const BOTTOM_H: f32 = 156.0;
const ROW_H: f32 = 38.0;
const CARD_RADIUS: f32 = 28.0;

/// The tray menu: size of the card and of the soft shadow around it (logical pixels).
pub const MENU_W: f32 = 284.0;
pub const MENU_H: f32 = 372.0;
pub const MENU_SHADOW: f32 = 12.0;
/// A changed setting keeps its new value this long, until the phone has confirmed it.
const HOLD_MS: u64 = 1500;

/// What the mouse and keyboard did since the last frame. `mouse` and `down` are always current;
/// the rest are events that last for one frame.
#[derive(Clone, Debug, Default)]
pub struct Input {
    pub mouse: (f32, f32),
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    /// The right button was clicked this frame.
    pub right_click: bool,
    /// Ctrl+Z (undo) and Ctrl+Shift+Z or Ctrl+Y (redo) were pressed this frame.
    pub undo: bool,
    pub redo: bool,
    /// Wheel notches; positive is up.
    pub wheel: f32,
    pub escape: bool,
    /// Tab (1) or Shift+Tab (-1) was pressed this frame: the keyboard focus moves.
    pub tab: i8,
    /// An arrow key was pressed this frame, as (right, down) with -1, 0 or 1: the keyboard focus moves to the
    /// nearest thing in that direction.
    pub arrow: (i8, i8),
    /// The mouse's back (-1) or forward (1) side button was pressed this frame.
    pub nav: i8,
    /// Enter or Space was pressed this frame: the widget with the keyboard focus is activated.
    pub activate: bool,
    pub now_ms: u64,
    /// Seconds since the previous frame.
    pub dt: f32,
    /// The window is maximized.
    pub maximized: bool,
    /// The window is not the one the person is using.
    pub unfocused: bool,
    /// A key was pressed: (modifiers, key code), modifiers as for `RegisterHotKey`.
    pub key: Option<(u32, u32)>,
    /// Characters typed (for text fields).
    pub typed: String,
    /// The person turned animations off: things jump to their final state.
    pub reduce_motion: bool,
    /// The window has rounded corners of its own: keep things away from them.
    pub rounded: bool,
    /// This frame only draws; what it asks for (actions) is thrown away, so it must not use up
    /// the turn of anything that is sent now and then (a slider, the color picker).
    pub painting: bool,
}

/// The saved setting being renamed: which one, and the name as it is typed.
#[derive(Clone, Debug)]
struct Renaming {
    part: crate::fx::Part,
    index: usize,
    text: String,
    /// Asked right after saving (a title that says so), not a rename of an old one.
    fresh: bool,
}

/// What the title bar's round buttons ask the window to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowCmd {
    Minimize,
    ToggleMaximize,
    Close,
}

/// What the tray menu's last rows ask for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuCmd {
    Open,
    Preferences,
    Quit,
}

#[derive(Default)]
pub struct FrameOut {
    pub actions: Vec<Action>,
    /// The mouse is over something clickable.
    pub hand: bool,
    /// An id for what is under the mouse, to know when to repaint.
    pub hot: u32,
    /// Something is still moving, so another frame is needed soon.
    pub animating: bool,
    /// Only something light moves (the level meter): about 30 frames a second are enough.
    pub light: bool,
    /// Something follows the sound and is worth about 60 frames a second.
    pub live: bool,
    /// Something turns slowly (the logo): about 30 frames a second are enough.
    pub slow_tick: bool,
    /// A control is being dragged or a list is open: every mouse move needs a repaint.
    pub busy: bool,
    pub window: Option<WindowCmd>,
    pub menu: Option<MenuCmd>,
    /// The tray menu has done its job and should go away.
    pub close_menu: bool,
    /// Text the person copied or cut in a field: it goes to the clipboard.
    pub copy: Option<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum PopKind {
    Mic,
    Output,
    MonitorDevice,
    Codec,
    Bitrate,
    Channels,
    /// The action of one row of the shortcuts list.
    ShortcutAction(usize),
    /// The ready-made and saved settings of a part of the audio treatment.
    FxPreset(crate::fx::Part),
}

/// The picture on a toggle tile.
#[derive(Clone, Copy)]
enum TileIcon {
    Echo,
    Sparkle,
    Gain,
    Stereo,
    Headphones,
    HighPass,
    Gate,
    Compress,
    Equalizer,
    Mic,
    Magic,
}

#[derive(Clone)]
struct Popup {
    kind: PopKind,
    anchor: Rect,
    /// (text, value)
    items: Vec<(String, String)>,
    selected: Option<usize>,
    /// Where the list is scrolled to, in pixels, and where it is drawn now (it glides there).
    scroll: f32,
    shown: f32,
    fresh: bool,
}

/// The pictures in the color picker: the square of colors and the strip of grays, with the size
/// (in pixels) they were made for.
/// The picture under the preferences (the window, its dimming and the dialog's shadow), kept
/// while it cannot change: drawing it again on every frame was most of the cost of the dialog.
/// A picture of the screen as it was, taken when the content changes.
struct Trans {
    img: tiny_skia::Pixmap,
    rect: Rect,
    start: u64,
    /// 1 when the new screen is "ahead" of the old one (the old one leaves to the left).
    dir: f32,
}

struct Frozen {
    /// 1: under the preferences, 2: the window under an open menu (a dropdown).
    kind: u8,
    size: (u32, u32),
    edge: (bool, bool),
    pal: Palette,
    snap: Snapshot,
    img: tiny_skia::Pixmap,
}

struct PickerImg {
    key: (u32, u32, u32, u32, i32),
    square: tiny_skia::Pixmap,
    strip: tiny_skia::Pixmap,
}

pub struct Ui {
    /// The colors drawn now: on their way from `pal_from` to `pal_to` after a change of theme.
    pal: Palette,
    pal_from: Palette,
    pal_to: Palette,
    /// 0 to 1: how far the colors have come.
    pal_t: f32,
    s: &'static Strings,
    active: Option<u32>,
    tip_id: u32,
    tip_since: u64,
    /// The tooltip last shown (it fades out after the mouse leaves).
    tip_last: Option<(Rect, String)>,
    popup: Option<Popup>,
    /// A menu that was just closed, fading out: (menu, where it was).
    popup_out: Option<(Popup, Rect)>,
    phones_open: bool,
    /// A saved setting being renamed (its small window is open).
    renaming: Option<Renaming>,
    last_rename: Option<Renaming>,
    rename_started: bool,
    /// This computer's private addresses (for the checks of the connection page) and when they were read.
    diag_ips: Vec<String>,
    diag_at: Option<u64>,
    /// The widget with the keyboard focus, and whether its ring shows (only after the keyboard was used).
    focus: Option<u32>,
    focus_ring: bool,
    /// The last pairing question shown (kept while its dialog fades away), and the phone being
    /// forgotten (with when it was asked): it is really forgotten a few seconds later, unless undone.
    last_pairing: Option<(String, String)>,
    /// Where the list of phones is scrolled to (in pixels).
    phones_scroll_to: f32,
    forgetting: Option<(String, u64)>,
    /// Phones asked to be forgotten for real that the list the window got last still shows (it is
    /// a moment behind), so they do not come back for a frame.
    forgotten: Vec<String>,
    /// Where the mouse's forward button goes: the screen the back button just left, and the one it went to.
    forward: Option<((u8, bool, u8), (u8, bool, u8))>,
    /// The "add device" dialog (with the QR code) is open.
    qr_open: bool,
    /// A pairing was waiting while that dialog was open: when it ends, the dialog goes away.
    qr_pairing: bool,
    /// How many phones were paired when that dialog opened: one more means the new device is in,
    /// and the dialog goes away (a phone the person picked here never asks anything on the PC).
    qr_known: Option<usize>,
    /// The shapes of the code that have turned, and how many quarter turns each has made (every
    /// turn is clockwise, with a spring). The clock and the next turn's time are in seconds.
    qr_turns: HashMap<u32, u32>,
    qr_clock: f32,
    qr_next: f32,
    qr_rng: u64,
    /// 0 is the main window, 1 the audio treatment.
    page: u8,
    /// In the advanced audio page: which tab (0 equalizer, 1 gate, 2 compressor, 3 suppressor), and the equalizer band being edited.
    audio_tab: u8,
    eq_sel: usize,
    /// What the content area showed last: the page, the advanced mode and the tab.
    drawn_key: Option<(u8, bool, u8)>,
    /// The old picture fading away over the new one while the screen changes.
    trans: Option<Trans>,
    /// Whether the audio page is in its advanced mode (changes when the switch is clicked).
    adv_shown: bool,
    /// The audio page shows the equalizer as a curve (true, the way it opens) or as five sliders.
    eq_graph_view: bool,
    /// A band was just added and has not reached the settings yet: until then it is not missing.
    eq_wait_until: u64,
    /// A band just made by pressing the graph, until the store has it too (so it is drawn and dragged at once).
    eq_pending: Option<(usize, crate::fx::Band)>,
    /// Where a node or a dot sat under the mouse when it was pressed (so it does not jump to the mouse).
    eq_grab: (f32, f32),
    pick_grab: (f32, f32),
    /// The page is showing the spectrum (so the window should ask for it).
    spectrum_wanted: bool,
    /// An audio picture that follows the sound is on screen (it asks for frames at 60 a second).
    live_wanted: bool,
    /// Where the "Presets" buttons were drawn (the center), for the tests.
    preset_at: [(f32, f32); 4],
    /// Where the equalizer's points were drawn, for the tests.
    node_at: Vec<(f32, f32)>,
    audio_arrow_at: (f32, f32),
    /// What the spectrum shows now, in dB per bar (it glides toward the latest analysis).
    spec_shown: Vec<f32>,
    /// What the volume meter shows now, in dB.
    lvl_shown: f32,
    prefs_open: bool,
    /// Waiting for the person to press the new shortcut.
    capturing: Option<usize>,
    /// The page of the preferences that is showing, and how far the shortcut list is scrolled.
    prefs_page: usize,
    list_scroll: f32,
    /// Text being typed in a field.
    editing: Option<prefs::Edit>,
    /// Parts of the title bar that are buttons (the rest drags the window).
    nodrag: Vec<Rect>,
    anim: HashMap<u32, f32>,
    /// How joined the phone and its stand are: 1 while a phone is connected, 0 when not. In
    /// between, the phone travels between its place in the list of paired phones and the stand.
    join: f32,
    /// The same, swinging past 1 (or 0) and back: the motion of the phone and of the cards.
    coil: f32,
    /// The phone is joining or leaving its stand right now.
    joining: bool,
    /// Name of the phone that is (or was last) connected: the picture it flies to or from.
    joined_name: String,
    /// When the call to a phone started (None when no phone is being called).
    trying_since: Option<u64>,
    /// When "Connect" was just pressed and the call has not shown up yet: the phone stays
    /// squeezed meanwhile.
    pressed_connect: Option<u64>,
    pressed_row: usize,
    /// The phone is connected, or on its way (called).
    want: bool,
    /// The accent color picker: whether it is open, the hue and intensity last chosen in it, and
    /// where the swatch that opens it is.
    picker_open: bool,
    /// The tray menu's list of phones is open (and where its button is).
    tray_list: bool,
    tray_side: Rect,
    pick: (f32, f32, f32),
    /// The gray last chosen in the picker (0 black to 1 white), when it was a gray.
    /// Being dragged in the picker now; the color to save when the drag ends.
    picker_drag: bool,
    picker_dirty: Option<[u8; 3]>,
    /// The pictures of colors in the picker, made once for a given size.
    picker_img: Option<PickerImg>,
    frozen: Option<Frozen>,
    /// The picture on the button of the color picker (made once for a size).
    wheel_img: Option<tiny_skia::Pixmap>,
    /// Since when the dialog has been open and still (the picture is kept after a short wait).
    frozen_since: Option<u64>,
    /// The colors are changing because of a drag: they follow quickly.
    pal_quick: bool,
    picker_swatch: Rect,
    /// The last state the connected phone reported (to draw the microphone card while it leaves).
    last_phone: Option<crate::app::PhoneState>,
    /// Where the mute button was last drawn: its square, colors and corner radius.
    mic_btn: Option<(Rect, Color, Color, f32)>,
    /// Where the first paired phone's picture was last drawn, and the color of its phone.
    avatar: Option<(Rect, Color)>,
    /// For each mute bar: the last mute state seen and how many changes it has counted.
    phases: HashMap<u32, (bool, f32)>,
    /// The notice floating at the top: its text and when it appeared. Nothing under it moves.
    toast: Option<(&'static str, u64)>,
    /// What was last seen, so a notice comes once per problem and not on every frame.
    seen_output_error: bool,
    seen_failed: bool,
    /// The newer version that was already announced.
    seen_update: Option<String>,
    seen_strong_failed: bool,
    /// How the last voice measuring had ended when the window last looked (none before the first look).
    seen_calib: Option<u8>,
    /// The notice is good news (it is not drawn as a problem).
    toast_ok: bool,
    /// How fast each animated value is moving (they are springs).
    anim_speed: HashMap<u32, f32>,
    tip_shown: u32,
    /// The menu's shadow and card, drawn once (picture, size, colors).
    menu_bg: Option<(tiny_skia::Pixmap, (u32, u32), Palette)>,
    /// How far the cookie on the phone chip has turned.
    chip_turn: f32,
    holds: HashMap<u32, (f32, u64)>,
    last_send: HashMap<u32, u64>,
    /// The logo: how far its shape has turned and how it looks now.
    logo: LogoState,
}

struct LogoState {
    spin: crate::logo::Spin,
    /// The logo on the About page always turns, whatever the microphone does.
    about: crate::logo::Spin,
    pose: crate::logo::Pose,
    look: crate::logo::Look,
    /// The last picture drew it turning, with nothing else moving.
    turning: bool,
    /// The About page drew its own logo in the last picture.
    about_shown: bool,
    /// What was behind the title bar logo in the last picture, so that it alone can be redrawn.
    patch: Option<LogoPatch>,
}

struct LogoPatch {
    x: i32,
    y: i32,
    under: tiny_skia::Pixmap,
}

/// The height of the microphone icon in the mute button, and in the tray menu's.
const MIC_ICON: f32 = 44.0;
const TRAY_MIC_ICON: f32 = 34.0;

fn id(name: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in name.bytes() {
        h = (h ^ b as u32).wrapping_mul(0x0100_0193);
    }
    h
}

/// "Ctrl + Alt + M" for a shortcut given as (modifiers, key code).
pub fn hotkey_label(mods: u32, vk: u32) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (bit, name) in [(2, "Ctrl"), (1, "Alt"), (4, "Shift"), (8, "Win")] {
        if mods & bit != 0 {
            parts.push(name.into());
        }
    }
    parts.push(match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).unwrap_or('?').to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x04 => "Mouse middle".into(),
        0x05 => "Mouse 4".into(),
        0x06 => "Mouse 5".into(),
        0x20 => "Space".into(),
        0x13 => "Pause".into(),
        0xAD => "Mute".into(),
        0xB3 => "Play/Pause".into(),
        _ => format!("0x{vk:02X}"),
    });
    parts.join(" + ")
}

fn lerp(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
}

impl Ui {
    pub fn new(pal: Palette, s: &'static Strings) -> Self {
        Self {
            pal,
            pal_from: pal,
            pal_to: pal,
            pal_t: 1.0,
            s,
            active: None,
            tip_id: 0,
            tip_since: 0,
            tip_last: None,
            popup: None,
            popup_out: None,
            phones_open: false,
            renaming: None,
            last_rename: None,
            rename_started: false,
            diag_ips: Vec::new(),
            diag_at: None,
            focus: None,
            focus_ring: false,
            last_pairing: None,
            phones_scroll_to: 0.0,
            forgetting: None,
            forgotten: Vec::new(),
            forward: None,
            qr_open: false,
            qr_pairing: false,
            qr_known: None,
            qr_turns: HashMap::new(),
            qr_clock: 0.0,
            qr_next: 0.0,
            qr_rng: 0x9E37_79B9_7F4A_7C15,
            prefs_open: false,
            capturing: None,
            prefs_page: 0,
            list_scroll: 0.0,
            editing: None,
            nodrag: Vec::new(),
            anim: HashMap::new(),
            anim_speed: HashMap::new(),
            tip_shown: 0,
            page: 0,
            audio_tab: 0,
            eq_sel: 0,
            drawn_key: None,
            trans: None,
            adv_shown: false,
            eq_graph_view: true,
            eq_wait_until: 0,
            eq_pending: None,
            eq_grab: (0.0, 0.0),
            pick_grab: (0.0, 0.0),
            spectrum_wanted: false,
            live_wanted: false,
            preset_at: [(0.0, 0.0); 4],
            node_at: Vec::new(),
            audio_arrow_at: (0.0, 0.0),
            spec_shown: Vec::new(),
            lvl_shown: -90.0,
            menu_bg: None,
            chip_turn: 0.0,
            phases: HashMap::new(),
            toast: None,
            seen_output_error: false,
            seen_failed: false,
            seen_update: None,
            seen_strong_failed: false,
            seen_calib: None,
            toast_ok: false,
            join: 1.0,
            coil: 1.0,
            joining: false,
            joined_name: String::new(),
            trying_since: None,
            pressed_connect: None,
            pressed_row: 0,
            want: false,
            picker_open: false,
            tray_list: false,
            tray_side: Rect::new(0.0, 0.0, 0.0, 0.0),
            pick: (270.0, 0.5, 0.8),
            picker_drag: false,
            picker_dirty: None,
            picker_img: None,
            frozen: None,
            wheel_img: None,
            frozen_since: None,
            pal_quick: false,
            picker_swatch: Rect::new(0.0, 0.0, 0.0, 0.0),
            last_phone: None,
            mic_btn: None,
            avatar: None,
            holds: HashMap::new(),
            last_send: HashMap::new(),
            logo: LogoState {
                spin: crate::logo::Spin::default(),
                about: crate::logo::Spin::default(),
                pose: crate::logo::Pose { morph: 1.0, angle: 0.0, slash: 0.0 },
                look: crate::logo::look(&pal, 0.0),
                turning: false,
                about_shown: false,
                patch: None,
            },
        }
    }

    /// How the logo looks right now (for tests).
    pub fn logo_pose(&self) -> crate::logo::Pose {
        self.logo.pose
    }

    /// If the logo is the only thing that changed since the last picture: the part of the window it
    /// is in, as (x, y, side, pixels as blue, green, red, alpha), after `dt` more seconds of turning.
    /// Drawing the whole window thirty times a second for a 32 pixel logo would be a waste.
    pub fn logo_patch(&mut self, dt: f32) -> Option<(i32, i32, u32, Vec<u8>)> {
        let st = &mut self.logo;
        let patch = st.patch.as_ref()?;
        if !st.turning || st.about_shown {
            return None;
        }
        st.spin.step(dt, true, false);
        st.pose.angle = st.spin.angle;
        let pixels = crate::logo::patch(&patch.under, &st.look, st.pose)?;
        Some((patch.x, patch.y, patch.under.width(), pixels))
    }

    /// New colors: the window changes to them gradually.
    /// A color is being dragged in the picker now.
    pub fn picker_dragging(&self) -> bool {
        self.picker_drag
    }

    pub fn set_theme(&mut self, pal: Palette) {
        self.pal_from = self.pal;
        self.pal_to = pal;
        self.pal_t = 0.0;
        self.pal_quick = self.picker_drag;
    }

    pub fn palette(&self) -> &Palette {
        &self.pal
    }

    /// True for points of the title bar where dragging moves the window.
    pub fn caption_at(&self, x: f32, y: f32) -> bool {
        (0.0..TITLE_H).contains(&y) && !self.nodrag.iter().any(|r| r.contains(x, y))
    }

    /// The window wants the next key press for the new shortcut.
    pub fn capturing(&self) -> bool {
        self.capturing.is_some()
    }

    /// The preferences dialog is open.
    pub fn preferences_open(&self) -> bool {
        self.prefs_open
    }

    /// A text field is being edited.
    pub fn editing(&self) -> bool {
        self.editing.is_some()
    }

    pub fn open_preferences(&mut self) {
        self.prefs_open = true;
        self.phones_open = false;
    }

    /// Runs one frame: lays out, draws on `cv` and returns what the person asked for.
    pub fn frame(&mut self, cv: &mut Canvas, snap: &Snapshot, input: &Input) -> FrameOut {
        self.run_frame(cv, snap, input, false)
    }

    /// The page is showing the spectrum of the sound.
    pub fn wants_spectrum(&self) -> bool {
        self.page == 1 && self.spectrum_wanted
    }

    /// Whether the window shows something that follows the sound (the graph, a meter).
    pub fn wants_live(&self) -> bool {
        self.page == 1 && self.live_wanted
    }

    /// Where the "Presets" button of a part is (its center), as it was last drawn: for the tests.
    pub fn preset_button_for_tests(&self, part: crate::fx::Part) -> (f32, f32) {
        self.preset_at[part as usize]
    }

    /// Where the arrow of the Home's Audio tile is (its center), for the tests.
    pub fn audio_arrow_for_tests(&self) -> (f32, f32) {
        self.audio_arrow_at
    }

    /// Where point `i` of the equalizer's graph is (as last drawn), for the tests.
    pub fn eq_node_for_tests(&self, i: usize) -> (f32, f32) {
        self.node_at.get(i).copied().unwrap_or((0.0, 0.0))
    }

    /// The volume the meter shows now (dB), for the tests.
    pub fn meter_db_for_tests(&self) -> f32 {
        self.lvl_shown
    }

    /// Shows a page without a click (for the picture tests).
    /// How many quarter turns the code's shapes have made so far.
    pub fn qr_turns_for_tests(&self) -> u32 {
        self.qr_turns.values().sum()
    }

    /// Opens the preferences on a page (0 system ... 4 connection), for the tests.
    pub fn open_prefs_page_for_tests(&mut self, page: usize) {
        self.prefs_open = true;
        self.prefs_page = page;
    }

    pub fn open_phones_for_tests(&mut self) {
        self.phones_open = true;
    }

    /// Opens the window that names a saved setting (with `text` in the field), for the tests.
    pub fn open_name_dialog_for_tests(&mut self, text: &str) {
        self.renaming = Some(Renaming { part: crate::fx::Part::All, index: 0, text: text.to_string(), fresh: true });
    }

    pub fn open_qr_for_tests(&mut self) {
        self.qr_open = true;
    }

    pub fn set_page_for_tests(&mut self, page: u8) {
        self.page = page;
    }

    pub fn set_eq_graph_view_for_tests(&mut self, graph: bool) {
        self.eq_graph_view = graph;
    }

    /// The time to undo forgetting a phone is over: the window has to run a frame that can send the order.
    pub fn forget_due(&self, now_ms: u64) -> bool {
        self.forgetting.as_ref().is_some_and(|(_, since)| now_ms.saturating_sub(*since) >= FORGET_UNDO_MS)
    }

    /// The detail page that is open on the audio screen: its tab, or `None` for the main screen.
    pub fn audio_detail_for_tests(&self) -> Option<u8> {
        self.adv_shown.then_some(self.audio_tab)
    }

    /// The screen shown: 0 the first one, 1 the audio treatment.
    pub fn page_for_tests(&self) -> u8 {
        self.page
    }

    pub fn open_detail_for_tests(&mut self, tab: u8) {
        self.adv_shown = true;
        self.audio_tab = tab;
    }

    /// Where the equalizer's nodes were drawn in the last picture.
    pub fn eq_nodes_for_tests(&self) -> Vec<(f32, f32)> {
        self.node_at.clone()
    }

    pub fn set_audio_tab_for_tests(&mut self, tab: u8) {
        self.audio_tab = tab;
        self.adv_shown = true;
    }

    /// The same, for the tray menu's window.
    pub fn menu_frame(&mut self, cv: &mut Canvas, snap: &Snapshot, input: &Input) -> FrameOut {
        self.run_frame(cv, snap, input, true)
    }

    fn run_frame(&mut self, cv: &mut Canvas, snap: &Snapshot, input: &Input, menu: bool) -> FrameOut {
        if !cv.is_dry() {
            // Set again by whatever draws a logo in this picture.
            self.logo.patch = None;
            self.logo.about_shown = false;
        }
        let mut changing = false;
        if self.pal_t < 1.0 {
            // The colors glide to the new theme (the dark and light window do not flash).
            self.pal_t = if input.reduce_motion { 1.0 } else { if self.pal_quick { 1.0 } else { (self.pal_t + input.dt / 0.3).min(1.0) } };
            let e = 1.0 - (1.0 - self.pal_t).powi(3);
            self.pal = if self.pal_t >= 1.0 { self.pal_to } else { self.pal_from.blend(&self.pal_to, e) };
            changing = self.pal_t < 1.0;
        }
        let size = (cv.width() as f32 / cv.scale, cv.height() as f32 / cv.scale);
        let mut f = Frame {
            pal: self.pal,
            s: self.s,
            active_start: self.active,
            modal: self.popup.is_some() || self.phones_open || self.prefs_open || self.qr_open || self.renaming.is_some() || snap.pairing.is_some(),
            ui: self,
            cv,
            input,
            snap,
            tip: None,
            out: FrameOut::default(),
            size,
            pasted: false,
            focusables: Vec::new(),
        };
        if menu {
            f.menu_run();
        } else {
            f.run();
        }
        let mut out = f.out;
        out.animating |= changing;
        out.busy = self.active.is_some() || self.popup.is_some();
        if input.released {
            self.active = None;
        }
        out
    }
}

struct Frame<'a> {
    ui: &'a mut Ui,
    cv: &'a mut Canvas,
    input: &'a Input,
    snap: &'a Snapshot,
    pal: Palette,
    s: &'static Strings,
    active_start: Option<u32>,
    modal: bool,
    /// The tooltip wanted by the button under the mouse: (id, button, text).
    tip: Option<(u32, Rect, String)>,
    out: FrameOut,
    size: (f32, f32),
    /// The picture under the dialog came from `Ui::frozen` (so it is not drawn again).
    pasted: bool,
    /// What the keyboard can reach this frame, in the order it is drawn.
    focusables: Vec<(u32, Rect)>,
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

impl Frame<'_> {
    // ----- small helpers ---------------------------------------------------------------

    fn hover(&self, r: Rect) -> bool {
        !self.modal && r.contains(self.input.mouse.0, self.input.mouse.1)
    }

    /// Asks for a tooltip under `r` while the mouse is on it.
    fn tip(&mut self, wid: u32, r: Rect, text: &str) {
        if self.tip.is_none() && self.hover(r) {
            self.tip = Some((wid, r, text.to_string()));
        }
    }

    /// The tooltip: after a short wait it fades in below the button, centered (above it when
    /// there is no room), and fades out when the mouse leaves.
    fn tooltip_layer(&mut self) {
        let wid = id("tooltip");
        let now = self.input.now_ms;
        let mut want = false;
        match self.tip.take() {
            Some((tid, r, text)) if self.ui.active.is_none() => {
                if self.ui.tip_id != tid {
                    self.ui.tip_id = tid;
                    self.ui.tip_since = now;
                }
                // The old one fades out where it was; the new one only starts once it is gone.
                let gone = self.ui.anim.get(&wid).copied().unwrap_or(0.0) < 0.03;
                if self.ui.tip_shown == tid || gone {
                    self.ui.tip_shown = tid;
                    self.ui.tip_last = Some((r, text));
                }
                want = self.ui.tip_shown == tid && now.saturating_sub(self.ui.tip_since) >= 500;
                if !want {
                    self.out.animating = true; // Time has to keep passing.
                }
            }
            _ => self.ui.tip_id = 0,
        }
        let t = self.anim(wid, want as u8 as f32);
        if (t - want as u8 as f32).abs() > 0.01 {
            self.out.animating = true;
        }
        if t < 0.02 {
            return;
        }
        let Some((r, text)) = self.ui.tip_last.clone() else { return };
        let p = self.pal;
        let (sw, sh) = self.size;
        let tw = self.cv.text_width(&text, 12.5, Weight::Regular);
        let (w, h) = (tw + 24.0, 28.0);
        let x = (r.cx() - w / 2.0).clamp(6.0, (sw - w - 6.0).max(6.0));
        let below = r.bottom() + 8.0;
        let y = if below + h <= sh - 6.0 { below } else { r.y - 8.0 - h };
        let y = y + (1.0 - t) * if below + h <= sh - 6.0 { -4.0 } else { 4.0 };
        let a = (t * 255.0) as u8;
        let box_ = Rect::new(x, y, w, h);
        self.cv.fill_rrect(box_, 14.0, with_alpha(p.on_surface, a));
        self.text(&text, box_.cx(), box_.cy(), 12.5, Weight::Regular, with_alpha(p.surface, a), Align::Center);
    }

    /// Problems come as a card that drops in from the top with a little bounce and leaves up after a
    /// few seconds (or when clicked). It floats over everything, so it never moves what is under it.
    fn toast_layer(&mut self) {
        let now = self.input.now_ms;
        // One notice per problem: when it starts, not on every frame it lasts.
        let out_error = self.snap.output.error;
        if out_error && !self.ui.seen_output_error {
            self.ui.toast = Some((self.s.output_error, now));
            self.ui.toast_ok = false;
        }
        self.ui.seen_output_error = out_error;
        let failed = self.snap.failed.is_some();
        if failed && !self.ui.seen_failed {
            self.ui.toast = Some((self.s.failed_hint, now));
            self.ui.toast_ok = false;
        }
        self.ui.seen_failed = failed;
        // A newer version was found and the person did not ask for it to be installed by itself.
        if let crate::update::Status::Available(v) = &self.snap.update {
            if self.ui.seen_update.as_ref() != Some(v) {
                self.ui.seen_update = Some(v.clone());
                if self.snap.prefs.update_mode != crate::update::Mode::Auto && !self.ui.prefs_open {
                    self.ui.toast = Some((self.s.update_toast, now));
                    self.ui.toast_ok = true;
                }
            }
        }
        // The stronger noise removal could not be had: the receiver stays as it was.
        let strong_failed = self.snap.strong == crate::update::StrongState::Failed;
        if strong_failed && !self.ui.seen_strong_failed {
            self.ui.toast = Some((self.s.deep_failed, now));
            self.ui.toast_ok = false;
        }
        self.ui.seen_strong_failed = strong_failed;
        // The voice measuring ended: say how (the equalizer was set, or no voice was heard).
        let calib = self.snap.stats.calib_result;
        if let Some(seen) = self.ui.seen_calib {
            if calib != 0 && calib != seen {
                self.ui.toast = Some((if calib == 1 { self.s.voice_done } else { self.s.voice_none }, now));
                self.ui.toast_ok = calib == 1;
            }
        }
        self.ui.seen_calib = Some(calib);

        let wid = id("toast");
        let (text, since) = match self.ui.toast {
            Some(t) => t,
            None => return,
        };
        let want = now.saturating_sub(since) < 6000;
        let t = self.anim_with(wid, want as u8 as f32, 260.0);
        if want {
            self.out.animating = true; // Time has to keep passing.
        }
        if !want && t.abs() < 0.01 {
            self.ui.toast = None;
            self.ui.anim.remove(&wid);
            self.ui.anim_speed.remove(&wid);
            return;
        }
        let p = self.pal;
        let (sw, _) = self.size;
        let w = (sw - 2.0 * PAD - 24.0).min(460.0);
        let lines = self.cv.wrap(text, w - 28.0 - 36.0 - 14.0, 13.0, Weight::Regular);
        let h = (lines.len() as f32 * 17.0 + 26.0).max(52.0);
        let rest_y = TITLE_H + 8.0;
        // Fades in and settles 8 px down into place (up when it leaves), like the other pop-ups.
        let y = rest_y - (1.0 - t) * 8.0;
        let alpha = t.clamp(0.0, 1.0);
        let a = (alpha * 255.0) as u8;
        let box_ = Rect::new((sw - w) / 2.0, y, w, h);
        let (hover, clicked) = self.click_area(wid ^ 0x51, box_, want);
        let press = self.anim(wid ^ 0x52, (hover && self.pressed(wid ^ 0x51)) as u8 as f32);
        let grow = 1.0 - 0.02 * press;
        let box_ = Rect::new(box_.cx() - box_.w * grow / 2.0, box_.cy() - box_.h * grow / 2.0, box_.w * grow, box_.h * grow);
        // A soft shadow so it is clearly above the window.
        self.cv.fill_rrect(Rect::new(box_.x - 1.0, box_.y + 3.0, box_.w + 2.0, box_.h + 2.0), 22.0, with_alpha(p.scrim, (alpha * 70.0) as u8));
        let ok = self.ui.toast_ok;
        let (bg, fg, mark) = if ok { (p.primary_container, p.on_primary_container, p.primary) } else { (p.error_container, p.on_error_container, p.error) };
        self.cv.fill_rrect(box_, 22.0, with_alpha(bg, a));
        if hover {
            self.cv.fill_rrect(box_, 22.0, with_alpha(fg, (alpha * 18.0) as u8));
        }
        let icon = (box_.x + 14.0 + 12.0, box_.cy());
        self.cv.fill_circle(icon.0, icon.1, 12.0, with_alpha(mark, a));
        if ok {
            self.cv.icon_check(icon.0, icon.1, 14.0, with_alpha(bg, a));
        } else {
            self.text("!", icon.0, icon.1, 15.0, Weight::Semi, with_alpha(bg, a), Align::Center);
        }
        let top = box_.cy() - (lines.len() as f32 - 1.0) * 8.5;
        for (k, line) in lines.iter().enumerate() {
            self.text(line, box_.x + 14.0 + 24.0 + 14.0, top + k as f32 * 17.0, 13.0, Weight::Regular, with_alpha(fg, a), Align::Left);
        }
        if clicked {
            self.ui.toast = Some((text, now.saturating_sub(6000)));
        }
    }

    /// Hover, press and click of a clickable area.
    fn click_area(&mut self, wid: u32, r: Rect, enabled: bool) -> (bool, bool) {
        let hover = enabled && self.hover(r);
        if hover {
            self.out.hand = true;
            self.out.hot = wid;
            if self.input.pressed {
                self.ui.active = Some(wid);
            }
        }
        let mut clicked = hover && self.input.released && self.active_start == Some(wid);
        // The keyboard: what can be reached with Tab, and Enter or Space on the one that has the focus.
        let mut focused = false;
        if enabled && !self.modal {
            self.focusables.push((wid, r));
            if self.ui.focus == Some(wid) {
                focused = self.ui.focus_ring;
                clicked |= self.input.activate;
            }
        }
        (hover || focused, clicked)
    }

    /// Tab and Shift+Tab (or the arrow keys, toward what is nearest in that direction) move the keyboard focus through what was drawn; the focused widget gets a ring.
    fn keyboard_focus(&mut self) {
        if self.input.pressed {
            // The mouse takes over again.
            self.ui.focus = None;
            self.ui.focus_ring = false;
        }
        let list = std::mem::take(&mut self.focusables);
        if self.input.tab != 0 && !list.is_empty() {
            let at = self.ui.focus.and_then(|f| list.iter().position(|(id, _)| *id == f));
            let n = list.len();
            let next = match (at, self.input.tab > 0) {
                (Some(i), true) => (i + 1) % n,
                (Some(i), false) => (i + n - 1) % n,
                (None, true) => 0,
                (None, false) => n - 1,
            };
            self.ui.focus = Some(list[next].0);
            self.ui.focus_ring = true;
            self.out.animating = true;
        }
        if self.input.arrow != (0, 0) && !list.is_empty() {
            let (ax, ay) = (self.input.arrow.0 as f32, self.input.arrow.1 as f32);
            let current = self.ui.focus.and_then(|f| list.iter().find(|(id, _)| *id == f)).map(|(_, r)| *r);
            let target = match current {
                // Nothing has the focus yet: the first thing drawn gets it.
                None => Some(list[0].0),
                Some(cur) => {
                    let (cx, cy) = (cur.cx(), cur.cy());
                    list.iter()
                        .filter(|(id, _)| Some(*id) != self.ui.focus)
                        .filter_map(|(id, r)| {
                            // How far it is along the arrow, and how far to the side of it.
                            let (dx, dy) = (r.cx() - cx, r.cy() - cy);
                            let along = dx * ax + dy * ay;
                            let aside = (dx * ay).abs() + (dy * ax).abs();
                            (along > 2.0).then_some((*id, along + 2.5 * aside))
                        })
                        .min_by(|a, b| a.1.total_cmp(&b.1))
                        .map(|(id, _)| id)
                }
            };
            if let Some(t) = target {
                self.ui.focus = Some(t);
            }
            self.ui.focus_ring = true;
            self.out.animating = true;
        }
        if !self.ui.focus_ring {
            return;
        }
        let Some((_, r)) = list.iter().find(|(id, _)| Some(*id) == self.ui.focus) else { return };
        let r = Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0);
        let radius = (r.w.min(r.h) / 2.0).min(26.0);
        self.cv.stroke_rrect(r, radius, 2.5, self.pal.primary);
    }

    fn anim(&mut self, wid: u32, target: f32) -> f32 {
        self.anim_with(wid, target, 800.0)
    }

    /// A critically damped spring: it starts gently, speeds up and settles without bouncing,
    /// instead of jumping most of the way in the first frame. Lower stiffness is slower.
    fn anim_with(&mut self, wid: u32, target: f32, stiffness: f32) -> f32 {
        self.spring_with(wid, target, stiffness, 1.0)
    }

    /// A spring like `anim_with`, but `ratio` below 1 lets it overshoot and swing back (a coil).
    /// An angle that only ever grows: each time `state` changes the target turns `step` more, so a
    /// shape that morphs back and forth always turns the same way (clockwise) and never swings back.
    fn turning(&mut self, wid: u32, state: u32, step: f32) -> f32 {
        let (last_id, target_id) = (wid ^ 0x51, wid ^ 0x52);
        let last = self.ui.anim.get(&last_id).copied();
        let mut target = self.ui.anim.get(&target_id).copied().unwrap_or(0.0);
        if last.is_some_and(|l| l != state as f32) {
            target += step;
        }
        self.ui.anim.insert(last_id, state as f32);
        self.ui.anim.insert(target_id, target);
        self.spring_with(wid, target, 110.0, 0.55)
    }

    fn spring_with(&mut self, wid: u32, target: f32, stiffness: f32, ratio: f32) -> f32 {
        let damping = 2.0 * ratio * stiffness.sqrt();
        if self.input.reduce_motion {
            self.ui.anim.insert(wid, target);
            self.ui.anim_speed.insert(wid, 0.0);
            return target;
        }
        let mut x = *self.ui.anim.entry(wid).or_insert(target);
        let mut speed = self.ui.anim_speed.get(&wid).copied().unwrap_or(0.0);
        if (target - x).abs() < 0.002 && speed.abs() < 0.02 {
            x = target;
            speed = 0.0;
        } else {
            // A frame that took very long (a busy computer) counts as at most 100 ms: with bigger steps the
            // spring overshoots more and more instead of settling, and what it draws goes wild.
            let dt = self.input.dt.min(0.1);
            let steps = (dt * 240.0).ceil().clamp(0.0, 24.0) as u32;
            let h = if steps > 0 { dt / steps as f32 } else { 0.0 };
            for _ in 0..steps {
                speed += (stiffness * (target - x) - damping * speed) * h;
                x += speed * h;
            }
            self.out.animating = true;
        }
        self.ui.anim.insert(wid, x);
        self.ui.anim_speed.insert(wid, speed);
        x
    }

    /// The phase of a mute bar (see `logo::span`): it counts every change, so that unmuting goes
    /// on in the direction muting took instead of going back.
    fn slash_phase(&mut self, name: &str, muted: bool, stiffness: f32) -> f32 {
        self.slash_and_tilt(name, muted, stiffness).0
    }

    /// The same, and how much the icon is tilted: every change shakes it, leaning to the side the
    /// bar is going (to the right), and it swings back and forth until it settles.
    fn slash_and_tilt(&mut self, name: &str, muted: bool, stiffness: f32) -> (f32, f32) {
        let key = id(name);
        let entry = self.ui.phases.entry(key).or_insert((muted, if muted { 1.0 } else { 0.0 }));
        let changed = entry.0 != muted;
        if changed {
            entry.0 = muted;
            entry.1 += 1.0;
        }
        let target = entry.1;
        let tilt_key = key ^ 0x5a5a;
        if changed && !self.input.reduce_motion {
            *self.ui.anim_speed.entry(tilt_key).or_insert(0.0) += 4.5;
            self.ui.anim.entry(tilt_key).or_insert(0.0);
        }
        let tilt = self.spring_with(tilt_key, 0.0, 420.0, 0.22);
        (self.anim_with(key, target, stiffness), tilt)
    }

    fn held(&self, wid: u32, real: f32) -> f32 {
        match self.ui.holds.get(&wid) {
            Some((v, at)) if self.input.now_ms.saturating_sub(*at) < HOLD_MS => *v,
            _ => real,
        }
    }

    fn hold(&mut self, wid: u32, v: f32) {
        self.ui.holds.insert(wid, (v, self.input.now_ms));
    }

    fn dim(&self, enabled: bool) -> u8 {
        if enabled {
            255
        } else {
            90
        }
    }

    fn text(&mut self, s: &str, x: f32, cy: f32, size: f32, w: Weight, c: Color, a: Align) {
        self.cv.text(s, x, cy, size, w, c, a);
    }

    fn card(&mut self, r: Rect) {
        let c = self.pal.card;
        self.cv.fill_rrect(r, CARD_RADIUS, c);
    }

    /// The light of a hover on one end of a tile made of two buttons (`zone` wide at the right end
    /// is the second one). Each end is lit as a shape that reaches the tile's edges, with the tile's
    /// own rounded corners on the outside. Where the two buttons meet, the left one ends rounded and
    /// the right one is its complement, with reversed corners that flare out. `right` says which.
    fn overlay_end(&mut self, tile: Rect, zone: f32, right: bool, radius: f32, alpha: u8) {
        if alpha == 0 {
            return;
        }
        let c = with_alpha(self.pal.on_surface, alpha);
        if right {
            let part = Rect::new(tile.right() - zone, tile.y, zone, tile.h);
            // The complement of the other part's hover: the same rounding in reverse where they meet.
            let lim = tile.h / 2.0;
            self.cv.fill_flared_end(part, radius.min(lim), radius.min(lim), c);
        } else {
            let part = Rect::new(tile.x, tile.y, tile.w - zone, tile.h);
            self.cv.fill_rrect(part, radius, c);
        }
    }

    fn overlay(&mut self, r: Rect, radius: f32, alpha: u8) {
        let c = with_alpha(self.pal.on_surface, alpha);
        self.cv.fill_rrect(r, radius, c);
    }

    fn pressed(&self, wid: u32) -> bool {
        self.ui.active == Some(wid) && self.input.down
    }

    // ----- widgets ---------------------------------------------------------------------

    /// A pill button. It gets squarer while pressed. Returns true when clicked.
    fn button(&mut self, name: &str, r: Rect, label: &str, filled: bool) -> bool {
        let wid = id(name);
        let (hover, clicked) = self.click_area(wid, r, true);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let glow = self.anim(wid ^ 2, hover as u8 as f32);
        let (bg, fg) = if filled {
            (self.pal.primary, self.pal.on_primary)
        } else {
            (self.pal.secondary_container, self.pal.on_secondary_container)
        };
        // Pressing squeezes the button a little and makes its corners squarer.
        let r = Rect::new(r.x + 1.5 * press, r.y + 1.0 * press, r.w - 3.0 * press, r.h - 2.0 * press);
        let radius = r.h / 2.0 - (r.h / 2.0 - 12.0) * press;
        self.cv.fill_rrect(r, radius, bg);
        self.cv.fill_rrect(r, radius, with_alpha(fg, (22.0 * glow) as u8));
        self.text(label, r.cx(), r.cy(), 13.5, Weight::Semi, fg, Align::Center);
        clicked
    }

    fn text_button(&mut self, name: &str, r: Rect, label: &str) -> bool {
        let wid = id(name);
        let (hover, clicked) = self.click_area(wid, r, true);
        let glow = self.anim(wid ^ 2, hover as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        self.cv.fill_rrect(r, r.h / 2.0, with_alpha(self.pal.primary, (30.0 * glow + 20.0 * press) as u8));
        let c = self.pal.primary;
        self.text(label, r.cx(), r.cy(), 13.5, Weight::Semi, c, Align::Center);
        clicked
    }

    /// A round button with an icon drawn by `icon(canvas, cx, cy, color)`.
    fn icon_button(&mut self, name: &str, r: Rect, icon: fn(&mut Canvas, f32, f32, f32, Color)) -> bool {
        self.icon_button_with(name, r, icon, false)
    }

    /// An icon button; `filled` makes it the strong color (for the one thing worth noticing).
    fn icon_button_with(&mut self, name: &str, r: Rect, icon: fn(&mut Canvas, f32, f32, f32, Color), filled: bool) -> bool {
        let wid = id(name);
        let (hover, clicked) = self.click_area(wid, r, true);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let glow = self.anim(wid ^ 2, hover as u8 as f32);
        let p = self.pal;
        let radius = r.h / 2.0 - (r.h / 2.0 - 12.0) * press;
        let (bg, fg) = if filled { (p.primary, p.on_primary) } else { (p.secondary_container, p.on_secondary_container) };
        self.cv.fill_rrect(r, radius, bg);
        self.cv.fill_rrect(r, radius, with_alpha(fg, (22.0 * glow) as u8));
        // The icon sinks a little when pressed and grows a little when the mouse is near.
        icon(self.cv, r.cx(), r.cy(), r.h * 0.56 * (1.0 + 0.08 * glow - 0.14 * press), fg);
        clicked
    }

    /// A row with a label and a switch. Returns the new value when clicked.
    fn switch_row(&mut self, name: &str, row: Rect, label: &str, on: bool, enabled: bool) -> Option<bool> {
        let wid = id(name);
        let on = self.held(wid, on as u8 as f32) > 0.5;
        let (hover, clicked) = self.click_area(wid, row, enabled);
        let t = self.anim(wid, on as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let a = self.dim(enabled);
        let p = self.pal;
        let track = Rect::new(row.right() - 52.0, row.cy() - 16.0, 52.0, 32.0);
        self.cv.fill_rrect(track, 16.0, with_alpha(lerp(p.card_high, p.primary, t), a));
        if t < 0.99 {
            self.cv.stroke_rrect(track, 16.0, 2.0, with_alpha(with_alpha(p.outline, ((1.0 - t) * 255.0) as u8), a));
        }
        // The handle grows when on, and a little more while pressed or hovered.
        let radius = 8.0 + 4.0 * t + if press > 0.0 { 2.0 * press } else if hover { 1.0 } else { 0.0 };
        let cx = track.x + 16.0 + 20.0 * t;
        self.cv.fill_circle(cx, track.cy(), radius, with_alpha(lerp(p.outline, p.on_primary, t), a));
        if t > 0.5 {
            self.cv.icon_check(cx, track.cy(), 14.0, with_alpha(p.primary, (((t - 0.5) * 2.0) * a as f32) as u8));
        }
        self.text(label, row.x, row.cy(), 14.0, Weight::Regular, with_alpha(p.on_surface, a), Align::Left);
        if clicked {
            self.hold(wid, (!on) as u8 as f32);
            return Some(!on);
        }
        None
    }

    /// A toggle as a tile with a picture and a short name: a round pill when off, and when on it
    /// squares up with a little bounce and takes the accent color. Returns the new value when clicked.
    fn toggle_tile(&mut self, name: &str, r: Rect, label: &str, icon: TileIcon, on: bool, enabled: bool) -> Option<bool> {
        let wid = id(name);
        let on = self.held(wid, on as u8 as f32) > 0.5;
        let (hover, clicked) = self.click_area(wid, r, enabled);
        let shape = self.spring_with(wid ^ 3, on as u8 as f32, 330.0, 0.6);
        let color = self.anim(wid ^ 4, on as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let a = self.dim(enabled);
        let p = self.pal;
        let k = 1.0 - 0.05 * press;
        let rr = Rect::new(r.cx() - r.w * k / 2.0, r.cy() - r.h * k / 2.0, r.w * k, r.h * k);
        let radius = (rr.h / 2.0 + (18.0 - rr.h / 2.0) * shape).max(6.0);
        let bg = lerp(p.card_high, p.primary_container, color);
        let fg = lerp(p.on_surface_variant, p.on_primary_container, color);
        self.cv.fill_rrect(rr, radius, with_alpha(bg, a));
        if hover {
            self.overlay(rr, radius, 14);
        }
        // The icon pops with the shape spring, grows a little under the mouse and shrinks when pressed.
        let hov = self.anim(wid ^ 5, hover as u8 as f32);
        let isz = 24.0 * (0.9 + 0.1 * shape) * (1.0 + 0.1 * hov) * (1.0 - 0.12 * press);
        let (ix, iy) = (rr.x + 28.0, rr.cy() - 1.5 * hov);
        let fg = with_alpha(fg, a);
        self.tile_icon(icon, ix, iy, isz, fg, color);
        let text = self.cv.fit(label, rr.w - 56.0, 13.0, Weight::Semi);
        self.text(&text, rr.x + 50.0, rr.cy(), 13.0, Weight::Semi, fg, Align::Left);
        if clicked {
            self.hold(wid, (!on) as u8 as f32);
            return Some(!on);
        }
        None
    }

    /// The audio treatment on the home screen: a toggle tile whose right end is an arrow that opens
    /// the audio page. Off with nothing set, turning it on picks the first ready-made setting.
    fn audio_tile(&mut self, r: Rect) {
        let t = self.s;
        let p = self.pal;
        let wid = id("audio-tile");
        let real = self.snap.prefs.fx.active();
        let on = self.held(wid, real as u8 as f32) > 0.5;
        let zone = 44.0;
        let main = Rect::new(r.x, r.y, r.w - zone, r.h);
        let arrow = Rect::new(r.right() - zone, r.y, zone, r.h);
        let (hover, clicked) = self.click_area(wid, main, true);
        let (arrow_hover, arrow_clicked) = self.click_area(wid ^ 7, arrow, true);
        self.ui.audio_arrow_at = (arrow.cx(), arrow.cy());
        let shape = self.spring_with(wid ^ 3, on as u8 as f32, 330.0, 0.6);
        let color = self.anim(wid ^ 4, on as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let k = 1.0 - 0.05 * press;
        let rr = Rect::new(r.cx() - r.w * k / 2.0, r.cy() - r.h * k / 2.0, r.w * k, r.h * k);
        let radius = (rr.h / 2.0 + (18.0 - rr.h / 2.0) * shape).max(6.0);
        self.cv.fill_rrect(rr, radius, lerp(p.card_high, p.primary_container, color));
        if hover {
            self.overlay_end(rr, zone, false, radius, 14);
        }
        let fg = lerp(p.on_surface_variant, p.on_primary_container, color);
        let hov = self.anim(wid ^ 5, hover as u8 as f32);
        let isz = 24.0 * (0.9 + 0.1 * shape) * (1.0 + 0.1 * hov) * (1.0 - 0.12 * press);
        self.tile_icon(TileIcon::Equalizer, rr.x + 28.0, rr.cy() - 1.5 * hov, isz, fg, color);
        let text = self.cv.fit(t.tile_audio, main.w - 54.0, 13.0, Weight::Semi);
        self.text(&text, rr.x + 50.0, rr.cy(), 13.0, Weight::Semi, fg, Align::Left);
        // The arrow: its whole area (the right end of the tile) lights up, not just the arrow.
        let glow = self.anim(wid ^ 8, arrow_hover as u8 as f32);
        let apress = self.anim(wid ^ 9, (arrow_hover && self.pressed(wid ^ 7)) as u8 as f32);
        self.overlay_end(rr, zone, true, radius, (16.0 * glow + 12.0 * apress) as u8);
        self.cv.icon_chevron(arrow.cx() - 2.0 + 1.5 * glow, arrow.cy(), 20.0, fg);
        self.tip(wid, main, t.tip_tile_audio);
        self.tip(wid ^ 7, arrow, t.tip_open_audio);
        if clicked {
            self.hold(wid, (!on) as u8 as f32);
            self.out.actions.push(Action::Fx(crate::fx::FxSet::Enabled(!on)));
        }
        if arrow_clicked {
            self.ui.page = 1;
        }
    }

    /// A slider from 0 to `max`. Returns the new value while it is dragged (not too often).
    fn slider(&mut self, name: &str, r: Rect, value: f32, max: f32, enabled: bool) -> Option<f32> {
        let wid = id(name);
        let hover = enabled && self.hover(r);
        let dragging = enabled && self.active_start == Some(wid) && self.input.down;
        let from_mouse = |x: f32| ((x - r.x) / r.w).clamp(0.0, 1.0) * max;
        let mut new = None;
        if hover {
            self.out.hand = true;
            self.out.hot = wid;
            if self.input.pressed {
                self.ui.active = Some(wid);
                new = Some(from_mouse(self.input.mouse.0));
            }
            if self.input.wheel != 0.0 {
                let cur = self.held(wid, value);
                new = Some((cur + self.input.wheel * 0.05 * max).clamp(0.0, max));
            }
        }
        if dragging {
            new = Some(from_mouse(self.input.mouse.0));
        }
        let released_drag = enabled && self.active_start == Some(wid) && self.input.released;
        if released_drag {
            new = Some(from_mouse(self.input.mouse.0));
        }
        let mut emit = None;
        if let Some(v) = new {
            self.hold(wid, v);
            let last = self.ui.last_send.get(&wid).copied().unwrap_or(0);
            if released_drag || (!self.input.painting && self.input.now_ms.saturating_sub(last) >= 60) {
                self.ui.last_send.insert(wid, self.input.now_ms);
                emit = Some(v);
            }
        }
        let shown = self.held(wid, value);
        let a = self.dim(enabled);
        let p = self.pal;
        let press = self.anim(wid ^ 1, dragging as u8 as f32);
        let x = r.x + (shown / max).clamp(0.0, 1.0) * r.w;
        // Expressive slider: a thick track in two parts, with a tall bar between them.
        let track_h = 16.0;
        let ty = r.cy() - track_h / 2.0;
        let handle_w = 4.0 - 2.0 * press;
        let gap = 6.0 - 1.0 * press;
        let left_w = (x - gap - handle_w / 2.0 - r.x).max(0.0);
        let right_x = (x + gap + handle_w / 2.0).min(r.right());
        if left_w > 0.5 {
            self.cv.fill_rrect4(Rect::new(r.x, ty, left_w, track_h), [8.0, 3.0, 3.0, 8.0], with_alpha(p.primary, a));
        }
        if r.right() - right_x > 0.5 {
            self.cv.fill_rrect4(
                Rect::new(right_x, ty, r.right() - right_x, track_h),
                [3.0, 8.0, 8.0, 3.0],
                with_alpha(p.secondary_container, a),
            );
        }
        let handle_h = if hover || dragging { 40.0 } else { 36.0 };
        self.cv.fill_rrect(
            Rect::new(x - handle_w / 2.0, r.cy() - handle_h / 2.0, handle_w, handle_h),
            handle_w / 2.0,
            with_alpha(p.primary, a),
        );
        emit
    }


    /// A vertical slider from `min` to `max`; with a negative `min` the bar grows from the middle.
    /// Returns the new value while it is dragged (not too often).
    fn vslider(&mut self, name: &str, r: Rect, value: f32, min: f32, max: f32) -> Option<f32> {
        let wid = id(name);
        let hit = Rect::new(r.x - 10.0, r.y - 8.0, r.w + 20.0, r.h + 16.0);
        let hover = self.hover(hit);
        let dragging = self.active_start == Some(wid) && self.input.down;
        let from_mouse = |y: f32| {
            let t = 1.0 - ((y - r.y) / r.h).clamp(0.0, 1.0);
            let v = ((min + t * (max - min)) * 2.0).round() / 2.0;
            if min < 0.0 && v.abs() < 0.75 { 0.0 } else { v }
        };
        let mut new = None;
        if hover {
            self.out.hand = true;
            self.out.hot = wid;
            if self.input.pressed {
                self.ui.active = Some(wid);
                new = Some(from_mouse(self.input.mouse.1));
            }
            if self.input.wheel != 0.0 {
                let cur = self.held(wid, value);
                new = Some((cur + self.input.wheel * 0.05 * (max - min)).clamp(min, max));
            }
        }
        if dragging {
            new = Some(from_mouse(self.input.mouse.1));
        }
        let released_drag = self.active_start == Some(wid) && self.input.released;
        if released_drag {
            new = Some(from_mouse(self.input.mouse.1));
        }
        let mut emit = None;
        if let Some(v) = new {
            self.hold(wid, v);
            let last = self.ui.last_send.get(&wid).copied().unwrap_or(0);
            if released_drag || (!self.input.painting && self.input.now_ms.saturating_sub(last) >= 60) {
                self.ui.last_send.insert(wid, self.input.now_ms);
                emit = Some(v);
            }
        }
        let shown = self.held(wid, value);
        let p = self.pal;
        let press = self.anim(wid ^ 1, dragging as u8 as f32);
        let t = ((shown - min) / (max - min)).clamp(0.0, 1.0);
        let y = r.bottom() - t * r.h;
        let zero_y = if min < 0.0 { r.bottom() - (-min / (max - min)) * r.h } else { r.bottom() };
        // A thick rounded track; the part between the middle and the handle has the accent color.
        let tw = 18.0;
        let track = Rect::new(r.cx() - tw / 2.0, r.y, tw, r.h);
        self.cv.fill_rrect(track, tw / 2.0, p.secondary_container);
        let (top, bottom) = if y < zero_y { (y, zero_y) } else { (zero_y, y) };
        if bottom - top > 0.5 {
            self.cv.fill_rrect(Rect::new(track.x, top, tw, bottom - top), tw / 2.0 - 2.0, p.primary);
        }
        if min < 0.0 {
            self.cv.fill_rrect(Rect::new(track.x - 3.0, zero_y - 1.0, tw + 6.0, 2.0), 1.0, with_alpha(p.on_surface_variant, 120));
        }
        let hw = if hover || dragging { 36.0 } else { 32.0 };
        let hh = 6.0 - 1.0 * press;
        self.cv.fill_rrect(Rect::new(r.cx() - hw / 2.0, y - hh / 2.0, hw, hh), hh / 2.0, p.primary);
        emit
    }

    fn tile_icon(&mut self, icon: TileIcon, x: f32, y: f32, size: f32, c: Color, fill: f32) {
        match icon {
            TileIcon::Echo => self.cv.icon_echo(x, y, size, c, fill),
            TileIcon::Sparkle => self.cv.icon_noise(x, y, size, c, fill),
            TileIcon::Gain => self.cv.icon_volume(x, y, size, c, fill),
            TileIcon::Stereo => self.cv.icon_stereo(x, y, size, c, fill),
            TileIcon::Headphones => self.cv.icon_headphones(x, y, size, c, fill),
            TileIcon::HighPass => self.cv.icon_highpass(x, y, size, c, fill),
            TileIcon::Gate => self.cv.icon_gate(x, y, size, c, fill),
            TileIcon::Compress => self.cv.icon_compress(x, y, size, c, fill),
            TileIcon::Equalizer => self.cv.icon_eq(x, y, size, c, fill),
            TileIcon::Mic => self.cv.icon_mic_tile(x, y, size, c, fill),
            TileIcon::Magic => self.cv.icon_magic(x, y, size, c, fill),
        }
    }

    /// A field that opens a list of devices: a cookie with a picture on the left, the name of the
    /// field small above the chosen item. The shape is a sun that turns when the mouse is on it
    /// and becomes a cookie while the list is open. True when clicked.
    fn device_tile(&mut self, name: &str, r: Rect, label: &str, text: &str, icon: TileIcon, enabled: bool, open: bool) -> bool {
        let wid = id(name);
        let (hover, clicked) = self.click_area(wid, r, enabled);
        let a = self.dim(enabled);
        let p = self.pal;
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let hov = self.anim(wid ^ 5, hover as u8 as f32);
        let o = self.spring_with(wid ^ 6, open as u8 as f32, 300.0, 0.6);
        let k = 1.0 - 0.03 * press;
        let rr = Rect::new(r.cx() - r.w * k / 2.0, r.cy() - r.h * k / 2.0, r.w * k, r.h * k);
        let radius = 22.0 - 6.0 * o;
        self.cv.fill_rrect(rr, radius, with_alpha(p.card_high, a));
        if hover {
            self.overlay(rr, radius, 14);
        }
        if open {
            self.cv.stroke_rrect(rr, radius, 2.0, p.primary);
        }
        // The cookie.
        let c = self.anim(wid ^ 7, open as u8 as f32);
        let (cx, cy) = (rr.x + 14.0 + 21.0, rr.cy());
        let bg = lerp(p.secondary_container, p.primary_container, c);
        let fg = lerp(p.on_secondary_container, p.on_primary_container, c);
        // Resting it is the sun; open, the cookie. It always turns clockwise, when the mouse comes
        // and goes and when it opens and closes.
        let turn = self.turning(wid ^ 8, open as u32, 1.3) + self.turning(wid ^ 10, hover as u32, 0.5);
        let half = 21.0 * (1.0 + 0.06 * hov) * (1.0 - 0.1 * press);
        self.cv.fill_cookie(cx, cy, half, 1.0 - o.clamp(0.0, 1.0), turn, with_alpha(bg, a));
        self.tile_icon(icon, cx, cy, 22.0 * (1.0 + 0.1 * hov), with_alpha(fg, a), c);
        let tx = rr.x + 14.0 + 42.0 + 12.0;
        let label_color = if open { p.primary } else { p.on_surface_variant };
        self.text(label, tx, rr.cy() - 10.0, 11.5, Weight::Regular, with_alpha(label_color, a), Align::Left);
        let shown = self.cv.fit(text, rr.right() - 44.0 - tx, 14.0, Weight::Regular);
        self.text(&shown, tx, rr.cy() + 9.0, 14.0, Weight::Regular, with_alpha(p.on_surface, a), Align::Left);
        let t = self.spring_with(wid ^ 2, open as u8 as f32, CHEVRON.0, CHEVRON.1);
        self.cv.icon_chevron_turn(rr.right() - 24.0, rr.cy(), 16.0, with_alpha(p.on_surface_variant, a), t);
        clicked
    }

    /// A filled field with its label inside, showing the chosen item. True when clicked.
    fn dropdown(&mut self, name: &str, r: Rect, label: &str, text: &str, enabled: bool, open: bool) -> bool {
        let (hover, clicked) = self.click_area(id(name), r, enabled);
        let a = self.dim(enabled);
        let p = self.pal;
        self.cv.fill_rrect(r, 16.0, with_alpha(p.card_high, a));
        if hover {
            self.overlay(r, 16.0, 14);
        }
        if open {
            self.cv.stroke_rrect(r, 16.0, 2.0, p.primary);
        }
        let label_color = if open { p.primary } else { p.on_surface_variant };
        self.text(label, r.x + 16.0, r.y + 15.0, 11.5, Weight::Regular, with_alpha(label_color, a), Align::Left);
        let shown = self.cv.fit(text, r.w - 56.0, 14.0, Weight::Regular);
        self.text(&shown, r.x + 16.0, r.y + 34.0, 14.0, Weight::Regular, with_alpha(p.on_surface, a), Align::Left);
        let t = self.spring_with(id(name) ^ 2, open as u8 as f32, CHEVRON.0, CHEVRON.1);
        self.cv.icon_chevron_turn(r.right() - 26.0, r.cy(), 16.0, with_alpha(p.on_surface_variant, a), t);
        clicked
    }

    /// A connected button group of two: the chosen one is a full pill, the other has squarer
    /// inner corners. Returns the new index when the other one is clicked.
    fn segmented(&mut self, name: &str, r: Rect, labels: [&str; 2], selected: usize, enabled: bool) -> Option<usize> {
        let wid = id(name);
        let selected = self.held(wid, selected as f32) as usize;
        let a = self.dim(enabled);
        let p = self.pal;
        let half = (r.w - 4.0) / 2.0;
        let full = r.h / 2.0;
        let mut result = None;
        for i in 0..2 {
            let cell = Rect::new(r.x + i as f32 * (half + 4.0), r.y, half, r.h);
            let cid = id(&format!("{name}{i}"));
            let (hover, clicked) = self.click_area(cid, cell, enabled);
            let t = self.anim(cid, (selected == i) as u8 as f32);
            let press = self.anim(cid ^ 1, (hover && self.pressed(cid)) as u8 as f32);
            let inner = (8.0 + (full - 8.0) * t) * (1.0 - 0.5 * press);
            let radii = if i == 0 { [full, inner, inner, full] } else { [inner, full, full, inner] };
            let bg = lerp(p.secondary_container, p.primary, t);
            let fg = lerp(p.on_secondary_container, p.on_primary, t);
            self.cv.fill_rrect4(cell, radii, with_alpha(bg, a));
            if hover {
                self.cv.fill_rrect4(cell, radii, with_alpha(fg, 20));
            }
            self.text(labels[i], cell.cx(), cell.cy(), 13.5, Weight::Semi, with_alpha(fg, a), Align::Center);
            if clicked && i != selected {
                self.hold(wid, i as f32);
                result = Some(i);
            }
        }
        result
    }

    /// Moves `key`'s value toward `target`: quickly up, slowly down, like a real level meter.
    fn smooth_level(&mut self, key: &str, target: f32) -> f32 {
        let wid = id(key);
        let v = self.ui.anim.get(&wid).copied().unwrap_or(target);
        let rate = if target > v { 60.0 } else { 9.0 };
        let next = if (target - v).abs() < 0.2 { target } else { v + (target - v) * (self.input.dt * rate).clamp(0.0, 1.0) };
        if next != target {
            self.out.light = true;
        }
        self.ui.anim.insert(wid, next);
        next
    }

    fn meter(&mut self, key: &str, r: Rect, level: u8, enabled: bool) {
        let level = self.smooth_level(key, level as f32);
        let a = self.dim(enabled);
        let p = self.pal;
        self.cv.fill_rrect(r, r.h / 2.0, with_alpha(p.secondary_container, a));
        // A square root makes quiet voices visible.
        let frac = (level / 64.0).sqrt();
        let w = (r.w * frac).max(if level > 0.5 { r.h } else { 0.0 });
        if w > 0.5 {
            self.cv.fill_rrect(Rect::new(r.x, r.y, w.min(r.w), r.h), r.h / 2.0, with_alpha(p.primary, a));
        }
    }

    // ----- the screen ------------------------------------------------------------------

    /// The content area is a different screen than in the last picture (another page, the advanced
    /// mode, another tab): keep the last picture, which is still on the canvas, to fade it out.
    fn begin_transition(&mut self) {
        if self.cv.is_dry() {
            return;
        }
        let audio = self.ui.page == 1;
        let key = (self.ui.page, audio && self.ui.adv_shown, if audio && self.ui.adv_shown { self.ui.audio_tab } else { 0 });
        let Some(old) = self.ui.drawn_key.replace(key) else { return };
        if old == key || self.input.reduce_motion {
            return;
        }
        let order = |k: (u8, bool, u8)| if k.0 == 0 { 0 } else if !k.1 { 1 } else { 2 + k.2 as i32 };
        let dir = if order(key) > order(old) { 1.0 } else { -1.0 };
        let top = TITLE_H + 4.0;
        let rect = Rect::new(0.0, top, self.size.0, (self.size.1 - FOOTER - top).max(0.0));
        if let Some(img) = self.cv.copy_rect(rect) {
            self.ui.trans = Some(Trans { img, rect, start: self.input.now_ms, dir });
        }
    }

    /// Going into a screen (or back out of it): the old picture fades out and slides away, then the new one
    /// fades in sliding from the other side (a shared axis, the way Material moves between related screens).
    fn transition_layer(&mut self) {
        if self.cv.is_dry() {
            return;
        }
        let Some(tr) = self.ui.trans.as_ref() else { return };
        let t = (self.input.now_ms.saturating_sub(tr.start) as f32 / TRANSITION_MS).clamp(0.0, 1.0);
        let scale = self.cv.scale;
        if t >= 1.0 || tr.img.width() as f32 != (tr.rect.w * scale).round() {
            self.ui.trans = None;
            return;
        }
        let (img, rect, dir) = (&tr.img, tr.rect, tr.dir);
        let ease = |x: f32| 1.0 - (1.0 - x.clamp(0.0, 1.0)).powi(3);
        // Both slide the same way while the new one fades in over the old one, which stays whole under it:
        // the two are never both half there, so nothing dips to the bare background in between.
        let arrive = ease(t);
        let fresh = self.cv.copy_rect(rect);
        self.cv.set_clip(Some(rect));
        self.cv.fill_rrect(rect, 0.0, self.pal.surface);
        self.cv.composite(img, ((rect.x - dir * 28.0 * arrive) * scale).round() as i32, (rect.y * scale).round() as i32);
        if let Some(fresh) = fresh {
            self.cv.set_alpha(arrive);
            self.cv.composite(&fresh, ((rect.x + dir * 28.0 * (1.0 - arrive)) * scale).round() as i32, (rect.y * scale).round() as i32);
        }
        self.cv.set_alpha(1.0);
        self.cv.set_clip(None);
        self.out.animating = true;
    }

    fn run(&mut self) {
        let p = self.pal;
        self.begin_transition();
        self.cv.clear(p.surface);
        let (w, h) = self.size;

        let modal = self.modal;
        self.ui.nodrag.clear();
        self.title_bar();
        self.pasted = self.paste_frozen();
        let content = Rect::new(PAD, TITLE_H + 4.0, w - 2.0 * PAD, (h - TITLE_H - 4.0 - FOOTER - 6.0).max(0.0));
        let col_w = (content.w - GAP) / 2.0;
        let top_h = (content.h - GAP - BOTTOM_H).clamp(280.0, 340.0);
        let a = Rect::new(content.x, content.y, col_w, top_h);
        let c = Rect::new(content.x + col_w + GAP, content.y, col_w, top_h);
        let bottom = Rect::new(content.x, content.y + top_h + GAP, content.w, (content.h - top_h - GAP).max(BOTTOM_H));
        if !self.pasted && self.ui.page == 1 {
            self.audio_page(content);
            self.footer(Rect::new(0.0, h - FOOTER, w, FOOTER));
        } else if !self.pasted {
            self.card(a);
            self.left_card(a);
            self.card(c);
            self.sound_card(c);
            self.card(bottom);
            self.bottom_card(bottom);
            self.footer(Rect::new(0.0, h - FOOTER, w, FOOTER));
        }

        self.transition_layer();

        if self.ui.qr_open && self.snap.pairing.is_some() {
            self.ui.qr_pairing = true;
        } else if self.ui.qr_pairing && self.snap.pairing.is_none() {
            self.ui.qr_pairing = false;
            self.ui.qr_open = false;
            self.out.actions.push(Action::QrClose);
        }

        if self.ui.qr_open {
            let count = self.snap.phones.len();
            match self.ui.qr_known {
                None => self.ui.qr_known = Some(count),
                Some(known) if count > known => {
                    self.ui.qr_known = None;
                    self.ui.qr_open = false;
                    self.out.actions.push(Action::QrClose);
                }
                _ => {}
            }
        } else {
            self.ui.qr_known = None;
        }

        // Dialogs are not clickable while a menu is open over them; the menu is drawn on top.
        self.modal = self.ui.popup.is_some();
        self.phones_dialog();
        self.prefs_dialog();
        self.qr_dialog();
        self.modal = false;
        self.popup_layer();
        self.rename_dialog();
        self.pairing_dialog();
        // The round window buttons stay usable (and on top) even with a dialog open.
        let _ = modal;
        self.window_controls();
        self.tooltip_layer();
        self.toast_layer();
        self.undo_toast();
        self.keyboard_focus();

        if self.input.nav != 0 && self.snap.pairing.is_none() {
            self.navigate(self.input.nav);
        }
        if self.input.escape {
            if self.snap.pairing.is_some() {
                self.out.actions.push(Action::Pair(false));
            } else if self.ui.renaming.is_some() {
                self.ui.renaming = None;
                self.ui.editing = None;
            } else if self.ui.qr_open {
                self.ui.qr_open = false;
                self.out.actions.push(Action::QrClose);
            } else if self.ui.popup.is_some() {
                self.ui.popup = None;
            } else if self.ui.capturing.is_some() {
                self.ui.capturing = None;
            } else if self.ui.editing.is_some() {
                self.ui.editing = None;
            } else if self.ui.prefs_open {
                self.ui.prefs_open = false;
            } else if self.ui.phones_open {
                self.ui.phones_open = false;
            } else if self.ui.page == 1 && self.ui.adv_shown {
                self.ui.adv_shown = false;
            }
        }
    }

    /// The screen in the content area as (page, a detail page of the audio is open, its tab).
    fn screen_key(&self) -> (u8, bool, u8) {
        (self.ui.page, self.ui.page == 1 && self.ui.adv_shown, if self.ui.page == 1 && self.ui.adv_shown { self.ui.audio_tab } else { 0 })
    }

    /// The mouse's side buttons: back closes what is open over the window, or goes up one screen
    /// (a detail page to the audio screen, that to the first one); forward goes down again.
    fn navigate(&mut self, dir: i8) {
        self.out.animating = true;
        if dir < 0 {
            if self.ui.renaming.is_some() {
                self.ui.renaming = None;
                self.ui.editing = None;
            } else if self.ui.qr_open {
                self.ui.qr_open = false;
                self.out.actions.push(Action::QrClose);
            } else if self.ui.popup.is_some() {
                self.ui.popup = None;
            } else if self.ui.capturing.is_some() {
                self.ui.capturing = None;
            } else if self.ui.prefs_open {
                self.ui.prefs_open = false;
            } else if self.ui.phones_open {
                self.ui.phones_open = false;
            } else if self.ui.page == 1 {
                let from = self.screen_key();
                if self.ui.adv_shown {
                    self.ui.adv_shown = false;
                } else {
                    self.ui.page = 0;
                }
                self.ui.forward = Some((from, self.screen_key()));
            }
        } else if let Some((to, from)) = self.ui.forward {
            // Only while still on the screen the back button went to.
            if self.screen_key() == from && self.snap.pairing.is_none() {
                self.ui.page = to.0;
                self.ui.adv_shown = to.1;
                if to.1 {
                    self.ui.audio_tab = to.2;
                }
                self.ui.forward = None;
            }
        }
    }

    /// How far to keep the top corners' things from the edge: more with rounded window corners.
    fn edge(&self) -> f32 {
        if self.input.rounded && !self.input.maximized { 6.0 } else { 0.0 }
    }

    /// Moves the logo one step: it turns while the microphone is live, and when it stops it
    /// glides to rest as a sun; muting draws the bar across it.
    fn logo_tick(&mut self) {
        let phone = self.snap.phone.as_ref();
        let live = phone.is_some_and(|p| !p.muted);
        let muted = phone.is_some_and(|p| p.muted);
        let morph = self.anim_with(id("logo-morph"), if live { 0.0 } else { 1.0 }, 60.0);
        let slash = self.slash_phase("logo-slash", muted, 170.0);
        let mute = self.anim_with(id("logo-mute"), if muted { 1.0 } else { 0.0 }, 120.0);
        let dt = self.input.dt;
        let reduce = self.input.reduce_motion;
        let slash_target = self.ui.phases.get(&id("logo-slash")).map(|p| p.1).unwrap_or(0.0);
        let (live_morph, mute_target) = (if live { 0.0 } else { 1.0 }, if muted { 1.0 } else { 0.0 });
        let settled = (morph - live_morph).abs() < 0.003 && (slash - slash_target).abs() < 0.003 && (mute - mute_target).abs() < 0.003;
        let st = &mut self.ui.logo;
        let (slow, moving) = if self.cv.is_dry() { (st.turning, false) } else { st.spin.step(dt, live, reduce) };
        st.turning = slow && settled;
        st.pose = crate::logo::Pose { morph, angle: st.spin.angle, slash };
        st.look = crate::logo::look(&self.pal, mute);
        if slow {
            self.out.slow_tick = true;
        }
        if moving {
            self.out.animating = true;
        }
    }

    /// The logo of the About page: always the official one, turning, in the colors of the theme.
    fn draw_about_logo(&mut self, r: Rect) {
        let (dt, reduce) = (self.input.dt, self.input.reduce_motion);
        let (slow, _) = if self.cv.is_dry() { (false, false) } else { self.ui.logo.about.step(dt, true, reduce) };
        self.ui.logo.about_shown = true;
        if slow {
            self.out.slow_tick = true;
        }
        let pose = crate::logo::Pose { morph: 0.0, angle: self.ui.logo.about.angle, slash: 0.0 };
        let look = crate::logo::look(&self.pal, 0.0);
        crate::logo::draw(self.cv, r, true, &look, pose);
    }

    /// Draws the logo (as `logo_tick` left it) in `r`.
    fn draw_logo(&mut self, r: Rect) {
        let (look, pose) = (self.ui.logo.look, self.ui.logo.pose);
        if !self.cv.is_dry() && !self.modal {
            let s = self.cv.scale;
            let (x, y, side) = ((r.x * s).round() as i32, (r.y * s).round() as i32, (r.w * s).round() as u32);
            self.ui.logo.patch = self.cv.copy_region(x, y, side).map(|under| LogoPatch { x, y, under });
        }
        crate::logo::draw(self.cv, r, false, &look, pose);
    }

    /// The title bar the window draws itself: logo and name, who is connected, paired phones,
    /// preferences, and (in `window_controls`) the round minimize, maximize and close buttons.
    fn title_bar(&mut self) {
        let p = self.pal;
        let w = self.size.0;
        let dim = if self.input.unfocused { 150 } else { 255 };
        // With rounded corners everything near the top corners moves in and down a little.
        let edge = self.edge();
        // Rounded: the same gap from the side as from the top, so the corner looks even.
        let (left, right) = if edge > 0.0 { (13.0, 13.0) } else { (16.0, 14.0) };
        let logo = Rect::new(left, 10.0 + edge / 2.0, 32.0, 32.0);
        self.logo_tick();
        // The logo is also the way home: from any screen of the app back to the first one.
        self.ui.nodrag.push(logo);
        let lid = id("logo-home");
        let (lover, lclicked) = self.click_area(lid, logo, self.ui.page != 0 && !self.modal);
        let lglow = self.anim(lid ^ 2, (lover && self.ui.page != 0) as u8 as f32);
        if lglow > 0.01 {
            self.cv.fill_rrect(logo, 12.0, with_alpha(p.on_surface, (22.0 * lglow) as u8));
        }
        self.draw_logo(logo);
        if self.ui.page != 0 {
            self.tip(lid, logo, self.s.tip_home);
        }
        if lclicked {
            self.ui.adv_shown = false;
            self.ui.page = 0;
        }
        let tx = left + 44.0;
        self.text(self.s.app, tx, 19.0 + edge / 2.0, 15.0, Weight::Semi, with_alpha(p.on_surface, dim), Align::Left);
        let pc = self.cv.fit(&self.snap.pc_name, 130.0, 11.5, Weight::Regular);
        self.text(&pc, tx, 36.0 + edge / 2.0, 11.5, Weight::Regular, p.on_surface_variant, Align::Left);
        let title_right = tx + self.cv.text_width(self.s.app, 15.0, Weight::Semi).max(self.cv.text_width(&pc, 11.5, Weight::Regular)) + 16.0;

        // From the right: window buttons, preferences, phones, status chip.
        let controls_left = w - right - 3.0 * WIN_BTN - 2.0 * WIN_GAP;
        let prefs = Rect::new(controls_left - 12.0 - 36.0, 8.0 + edge / 2.0, 36.0, 36.0);
        self.ui.nodrag.push(prefs);
        if self.icon_button("prefs", prefs, Canvas::icon_tune) {
            self.ui.prefs_open = true;
        }
        self.tip(id("prefs"), prefs, self.s.tip_prefs);
        // One chip for the phone: who is connected, and a click opens the list of paired phones.
        let connected = self.snap.phone.is_some();
        let text = if connected { self.snap.phone_name.clone() } else { self.s.waiting.to_string() };
        // A newer version was found and is waiting for the person: a button for it sits beside the chip.
        let update_w = 36.0;
        let update_ready = matches!(self.snap.update, crate::update::Status::Available(_));
        let update_room = if update_ready { update_w + 8.0 } else { 0.0 };
        let max = (prefs.x - 8.0 - title_right - 74.0 - update_room).max(60.0);
        let text = self.cv.fit(&text, max, 13.5, Weight::Semi);
        let cw = self.cv.text_width(&text, 13.5, Weight::Semi) + 70.0;
        let chip = Rect::new(prefs.x - 8.0 - cw, prefs.y, cw, 36.0);
        self.ui.nodrag.push(chip);
        let cid = id("phone-chip");
        let (hover, clicked) = self.click_area(cid, chip, true);
        let press = self.anim(cid ^ 1, (hover && self.pressed(cid)) as u8 as f32);
        let hov = self.anim(cid ^ 5, hover as u8 as f32);
        let k = 1.0 - 0.04 * press;
        let shown = Rect::new(chip.cx() - chip.w * k / 2.0, chip.cy() - chip.h * k / 2.0, chip.w * k, chip.h * k);
        let bt = self.anim(cid ^ 2, connected as u8 as f32);
        let bg = lerp(p.card_high, p.primary_container, bt);
        let fg = lerp(p.on_surface_variant, p.on_primary_container, bt);
        let radius = 18.0 - 6.0 * press;
        self.cv.fill_rrect(shown, radius, bg);
        if hover {
            self.overlay(shown, radius, 14);
        }
        // A 7-lobed cookie that keeps turning while a phone is connected, a plain dot when it waits.
        let cc = self.spring_with(id("chip-cookie"), connected as u8 as f32, 200.0, 0.5);
        let dot = lerp(p.outline, p.primary, bt);
        if cc > 0.02 {
            // About 30 frames a second are enough for something this small (see `slow_tick`).
            if connected && !self.input.reduce_motion {
                if !self.cv.is_dry() {
                    self.ui.chip_turn = (self.ui.chip_turn + self.input.dt * 0.9) % std::f32::consts::TAU;
                }
                self.out.slow_tick = true;
            }
            let turn = self.ui.chip_turn;
            self.cv.fill_flower(shown.x + 19.0, shown.cy(), 3.5 + 3.5 * cc.clamp(0.0, 1.3), 7, 0.2, turn, dot);
        } else {
            self.cv.fill_circle(shown.x + 19.0, shown.cy(), 3.5, dot);
        }
        self.text(&text, shown.x + 33.0, shown.cy(), 13.5, Weight::Semi, fg, Align::Left);
        // The arrow says there is a list behind it, and nudges down under the mouse.
        let open_t = self.spring_with(id("chip-arrow"), self.ui.phones_open as u8 as f32, CHEVRON.0, CHEVRON.1);
        let nudge = 1.5 * hov * (1.0 - open_t.clamp(0.0, 1.0));
        self.cv.icon_chevron_turn(shown.right() - 20.0, shown.cy() + nudge, 14.0, fg, open_t);
        self.tip(cid, chip, self.s.phones);
        if clicked {
            self.ui.phones_open = true;
        }
        if update_ready {
            let r = Rect::new(chip.x - 8.0 - update_w, chip.y, update_w, 36.0);
            self.ui.nodrag.push(r);
            if self.icon_button_with("update-top", r, Canvas::icon_download, true) {
                self.out.actions.push(Action::UpdateInstall);
            }
            self.tip(id("update-top"), r, self.s.update_now);
        }
    }

    /// Minimize, maximize and close: round, with a color and size change on hover and a close
    /// cross that turns a quarter turn.
    fn window_controls(&mut self) {
        let p = self.pal;
        let w = self.size.0;
        let saved = self.modal;
        self.modal = false;
        let edge = self.edge();
        let right = if edge > 0.0 { 13.0 } else { 14.0 };
        let x0 = w - right - 3.0 * WIN_BTN - 2.0 * WIN_GAP;
        let y = (TITLE_H - WIN_BTN) / 2.0 + edge / 2.0;
        let on_error = if p.dark { p.surface } else { [255, 255, 255, 255] };
        for (i, cmd) in [WindowCmd::Minimize, WindowCmd::ToggleMaximize, WindowCmd::Close].into_iter().enumerate() {
            let r = Rect::new(x0 + i as f32 * (WIN_BTN + WIN_GAP), y, WIN_BTN, WIN_BTN);
            self.ui.nodrag.push(r);
            let wid = id(&format!("win{i}"));
            let (hover, clicked) = self.click_area(wid, r, true);
            let t = self.anim(wid, hover as u8 as f32);
            let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
            let size = WIN_BTN / 2.0 * (1.0 + 0.12 * t - 0.14 * press);
            let (bg, fg) = if cmd == WindowCmd::Close {
                (lerp(p.card_high, p.error, t), lerp(p.on_surface_variant, on_error, t))
            } else {
                (lerp(p.card_high, p.primary_container, t), lerp(p.on_surface_variant, p.on_primary_container, t))
            };
            self.cv.fill_circle(r.cx(), r.cy(), size, bg);
            let s = 18.0 + 1.5 * t;
            match cmd {
                WindowCmd::Minimize => self.cv.icon_window_min(r.cx(), r.cy(), s, fg),
                WindowCmd::ToggleMaximize => self.cv.icon_window_max(r.cx(), r.cy(), s, fg, self.input.maximized),
                WindowCmd::Close => self.cv.icon_window_close(r.cx(), r.cy(), s, fg, t * std::f32::consts::FRAC_PI_2),
            }
            if clicked {
                self.out.window = Some(cmd);
            }
            let label = match cmd {
                WindowCmd::Minimize => self.s.tip_minimize,
                WindowCmd::ToggleMaximize if self.input.maximized => self.s.tip_restore,
                WindowCmd::ToggleMaximize => self.s.tip_maximize,
                WindowCmd::Close => self.s.close,
            };
            self.tip(wid, r, label);
        }
        self.modal = saved;
    }

    fn footer(&mut self, r: Rect) {
        let p = self.pal;
        let st = &self.snap.stats;
        let line = format!(
            "{} {} ms  ·  {} {}  ·  Jitter {:.1} ms",
            self.s.delay, st.delay_ms, self.s.lost, st.lost, st.jitter_ms
        );
        let edge = if self.input.rounded && !self.input.maximized { 8.0 } else { 0.0 };
        self.text(&line, PAD + 4.0 + edge, r.cy(), 12.0, Weight::Regular, p.on_surface_variant, Align::Left);
        let v = format!("v{}", self.snap.version);
        self.text(&v, r.right() - PAD - 4.0 - edge, r.cy(), 12.0, Weight::Regular, p.on_surface_variant, Align::Right);
    }

    // ----- left column: the phone's microphone and listening ---------------------------

    fn empty_card(&mut self, r: Rect) {
        let p = self.pal;
        if !self.snap.phones.is_empty() {
            self.paired_card(r);
            return;
        }
        self.cv.icon_phone(r.cx(), r.y + 52.0, 64.0, p.primary);
        self.text(self.s.connect_title, r.cx(), r.y + 104.0, 17.0, Weight::Semi, p.on_surface, Align::Center);
        let width = r.w - 56.0;
        let mut y = r.y + 134.0;
        for (i, step) in self.s.steps_first.iter().enumerate() {
            let lines = self.cv.wrap(step, width - 34.0, 13.0, Weight::Regular);
            let badge = Rect::new(r.x + 28.0, y - 9.0, 22.0, 22.0);
            self.cv.fill_circle(badge.cx(), badge.cy(), 11.0, p.primary_container);
            self.text(&(i + 1).to_string(), badge.cx(), badge.cy(), 12.0, Weight::Semi, p.on_primary_container, Align::Center);
            for (k, line) in lines.iter().enumerate() {
                self.text(line, r.x + 62.0, y + k as f32 * 17.0, 13.0, Weight::Regular, p.on_surface_variant, Align::Left);
            }
            y += lines.len() as f32 * 17.0 + 9.0;
        }
        let add = Rect::new(r.cx() - 110.0, y + 8.0, 220.0, 40.0);
        if self.button("add-device", add, self.s.add_device, false) {
            self.ui.qr_open = true;
            self.out.actions.push(Action::QrOpen);
        }
    }

    /// Nobody is connected, but phones are paired: they are listed (most used first) and can be
    /// called from here when they are ready.
    /// The left card: the paired phones while none is connected, the microphone while one is. When
    /// that changes the old one slides down and away, the new one springs up into place and the
    /// phone flies between the two, overshooting a little and settling like a coil.
    fn left_card(&mut self, a: Rect) {
        let connected = self.snap.phone.is_some();
        let want = connected;
        self.ui.want = want;
        // How long the call has lasted (a loading ring only shows when it takes a while).
        if self.snap.trying.is_some() {
            self.ui.trying_since.get_or_insert(self.input.now_ms);
        } else {
            self.ui.trying_since = None;
        }
        let target = want as u8 as f32;
        // `join` goes smoothly from 0 to 1 and decides what is shown; `coil` goes the same way but
        // swings past and back, and gives the motion.
        let join = self.anim_with(id("join"), target, 420.0);
        let coil = self.spring_with(id("coil"), target, 300.0, 0.5);
        self.ui.join = join;
        self.ui.coil = coil;
        if let Some(phone) = &self.snap.phone {
            self.ui.last_phone = Some(phone.clone());
            if !self.snap.phone_name.is_empty() {
                self.ui.joined_name = self.snap.phone_name.clone();
            }
        }
        let coil_moving = {
            let key = id("coil");
            let (x, v) = (self.ui.anim.get(&key).copied().unwrap_or(target), self.ui.anim_speed.get(&key).copied().unwrap_or(0.0));
            (x - target).abs() > 0.003 || v.abs() > 0.05
        };
        self.ui.joining = (join > 0.004 && join < 0.996) || (coil_moving && !self.input.reduce_motion);
        if !self.ui.joining {
            match self.snap.phone.clone() {
                Some(phone) => self.microphone_card(a, phone),
                None => self.empty_card(a),
            }
            return;
        }
        // The same curves whichever way it goes, so leaving is the reverse of arriving.
        let step = |lo: f32, hi: f32| {
            let t = ((join - lo) / (hi - lo)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        let (list, mic) = (1.0 - step(0.0, 0.4), step(0.3, 0.7));
        let was_modal = self.modal;
        // The one that is leaving cannot be clicked.
        self.modal = was_modal || want;
        self.cv.set_alpha(list);
        self.cv.set_offset(0.0, coil * 20.0);
        self.empty_card(a);
        self.modal = was_modal || !want;
        self.cv.set_alpha(mic);
        self.cv.set_offset(0.0, (1.0 - coil) * 20.0);
        let shown = self.snap.phone.clone().or_else(|| self.ui.last_phone.clone());
        if let Some(phone) = shown {
            self.microphone_card(a, phone);
        }
        self.modal = was_modal;
        self.cv.set_alpha(1.0);
        self.cv.set_offset(0.0, 0.0);
        self.join_overlay();
    }

    /// The stand of the microphone icon, fading in (and rising a little) as the phone joins it.
    fn mic_stand(&mut self, btn: Rect, fg: Color, join: f32) {
        let a = (join.clamp(0.0, 1.0) * 255.0) as u8;
        let dy = (1.0 - join.clamp(0.0, 1.0)) * 10.0;
        crate::logo::draw_mic_part(self.cv, btn.cx(), btn.cy() + dy, MIC_ICON, with_alpha(fg, a), 0.0, crate::logo::MicPart::Handler);
    }

    /// While a phone connects or goes: it travels between its picture in the list of paired phones
    /// and the microphone button, where it sits in its stand; the stand comes and goes with it.
    fn join_overlay(&mut self) {
        let (join, coil) = (self.ui.join, self.ui.coil);
        if !self.ui.joining {
            return;
        }
        let Some((btn, _bg, fg, _radius)) = self.ui.mic_btn else { return };
        // From the picture of the phone in the list (or from below the button if there is none).
        let (from, from_color) = match self.ui.avatar {
            Some((r, c)) => ((r.cx(), r.cy()), c),
            None => ((btn.cx(), btn.cy() + 70.0), fg),
        };
        let end = (btn.cx(), btn.cy() - crate::logo::phone_rise(MIC_ICON));
        let e = coil;
        let lift = -4.0 * join * (1.0 - join) * 16.0;
        let at = (from.0 + (end.0 - from.0) * e, from.1 + (end.1 - from.1) * e + lift);
        // Its size goes from that of the little phone in the list to that in the icon, and its
        // shape from the plain rectangle of the list to the phone with speaker and camera.
        let size = 29.2 + (MIC_ICON - 29.2) * e;
        let flat = 1.0 - smooth(((e - 0.05) / 0.5).clamp(0.0, 1.0));
        crate::logo::draw_phone_at(self.cv, at.0, at.1, size, lerp(from_color, fg, e), flat);
        // Landing: a ring spreads from the button.
        if self.ui.want {
            let t = ((join - 0.55) / 0.45).clamp(0.0, 1.0);
            if t > 0.0 && t < 1.0 {
                let rr = 32.0 + 22.0 * smooth(t);
                let ring = Rect::new(btn.cx() - rr, btn.cy() - rr, 2.0 * rr, 2.0 * rr);
                self.cv.stroke_rrect(ring, rr * 0.6, 2.5 * (1.0 - t) + 0.5, with_alpha(self.pal.primary, ((1.0 - t) * 150.0) as u8));
            }
        }
    }

    fn paired_card(&mut self, r: Rect) {
        let p = self.pal;
        self.text(self.s.connect_title, r.x + 28.0, r.y + 34.0, 17.0, Weight::Semi, p.on_surface, Align::Left);
        let add = Rect::new(r.right() - 20.0 - 36.0, r.y + 16.0, 36.0, 36.0);
        if self.icon_button("add-device", add, Canvas::icon_plus) {
            self.ui.qr_open = true;
            self.out.actions.push(Action::QrOpen);
        }
        self.tip(id("add-device"), add, self.s.add_device);
        let phones = self.snap.phones.clone();
        // The row of the phone that connected (or is leaving): its picture is what flies.
        let flying = phones.iter().take(3).position(|(_, n)| *n == self.ui.joined_name).unwrap_or(0);
        // The row of the phone being called.
        let flying_call = self.snap.trying.as_ref().and_then(|t| phones.iter().take(3).position(|(pid, _)| pid == t)).unwrap_or(usize::MAX);
        let mut y = r.y + 62.0;
        for (i, (pid, name)) in phones.iter().take(3).enumerate() {
            let row = Rect::new(r.x + 12.0, y, r.w - 24.0, 56.0);
            let trying = self.snap.trying.as_deref() == Some(pid.as_str());
            let failed = self.snap.failed.as_deref() == Some(pid.as_str());
            let nearby = self.snap.nearby.contains(pid);
            self.cv.fill_rrect(row, 20.0, p.card_high);
            let button = Rect::new(row.right() - 8.0 - 92.0, row.cy() - 18.0, 92.0, 36.0);
            let btn_id = id(&format!("connect{i}"));
            // Anticipation: the phone crouches a little when the mouse is on "Connect", and more
            // while it is pressed, as if to jump to its stand.
            let (over, down) = (nearby && !trying && self.hover(button), self.pressed(btn_id));
            let calling_row = (trying && i == flying_call) || (!trying && self.just_pressed_connect() && self.ui.pressed_row == i);
            let target = if calling_row { self.call_charge() } else if over && down { 1.0 } else if over { 0.45 } else { 0.0 };
            let crouch = self.spring_with(btn_id ^ 0x77, target, 420.0, 0.45);
            let avatar = Rect::new(row.x + 8.0, row.y + 8.0, 40.0, 40.0);
            self.cv.fill_rrect(avatar, 20.0, if nearby { p.primary } else { p.secondary_container });
            let glyph = if nearby { p.on_primary } else { p.on_secondary_container };
            let glyph_at = (avatar.cx(), avatar.cy() + 3.2 * crouch);
            if i == flying {
                self.ui.avatar = Some((Rect::new(avatar.x, avatar.y + 3.2 * crouch, avatar.w, avatar.h), glyph));
            }
            // The first phone's picture is empty while that phone is away at its stand.
            if !(i == flying && self.ui.joining) {
                let s = 26.0;
                let (w, h) = (0.4 * s * (1.0 + 0.10 * crouch), 0.76 * s * (1.0 - 0.14 * crouch));
                self.cv.fill_rrect(Rect::new(glyph_at.0 - w / 2.0, glyph_at.1 - h / 2.0, w, h), 0.08 * s, glyph);
            }
            // Calling: if it takes a while, a ring grows around the picture and goes around. A quick
            // connection never shows it.
            let slow = trying && i == flying_call && self.call_is_slow();
            let ring = self.anim_with(id(&format!("calling{i}")), slow as u8 as f32, 500.0);
            if ring > 0.01 {
                let turn = (self.input.now_ms % 1100) as f32 / 1100.0;
                self.cv.icon_spinner(avatar.cx(), avatar.cy(), 16.0 + 6.5 * ring, turn, 2.6 * ring, with_alpha(p.primary, (ring * 255.0) as u8));
                self.out.animating = true;
            }
            let shown = self.cv.fit(name, row.w - 8.0 - 40.0 - 12.0 - 100.0 - 12.0, 14.0, Weight::Semi);
            self.text(&shown, row.x + 60.0, row.cy() - 9.0, 14.0, Weight::Semi, p.on_surface, Align::Left);
            let (sub, color) = if trying {
                (self.s.calling, p.primary)
            } else if failed {
                (self.s.no_answer, p.error)
            } else if nearby {
                (self.s.ready, p.primary)
            } else {
                (self.s.paired, p.on_surface_variant)
            };
            self.text(sub, row.x + 60.0, row.cy() + 10.0, 12.0, Weight::Regular, color, Align::Left);
            if self.button(&format!("connect{i}"), button, self.s.connect_button, nearby && !trying) && !trying {
                self.out.actions.push(Action::Connect(pid.clone()));
                self.ui.pressed_connect = Some(self.input.now_ms);
                self.ui.pressed_row = i;
            }
            y += 62.0;
        }
        if phones.len() > 3 {
            // Its text starts where the lines under it do (the button is a little wider than the text).
            let all_w = self.cv.text_width(self.s.all_phones, 13.5, Weight::Semi) + 24.0;
            let all = Rect::new(r.x + 28.0 - 12.0, y - 2.0, all_w, 32.0);
            if self.text_button("all-phones", all, self.s.all_phones) {
                self.ui.phones_open = true;
            }
            y += 34.0;
        }
        // "Did not answer" comes as a notice (see `toast_layer`); this line stays the same.
        for (k, line) in self.cv.wrap(self.s.steps_again, r.w - 56.0, 12.5, Weight::Regular).iter().enumerate() {
            self.text(line, r.x + 28.0, y + 12.0 + k as f32 * 16.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);
        }
    }

    fn microphone_card(&mut self, r: Rect, phone: crate::app::PhoneState) {
        let p = self.pal;
        let x = r.x + PAD + 2.0;
        let inner = r.w - 2.0 * PAD - 4.0;

        // Mute button and what it says. It morphs from a rounded square to a rounder shape.
        let mute_id = id("mute");
        let muted = self.held(mute_id, phone.muted as u8 as f32) > 0.5;
        // A phone that was already muted when it connected lands muted: the color and the bar are
        // part of how it arrives, not something that happens after.
        let shown_muted = muted;
        let btn = Rect::new(x, r.y + PAD + 4.0, 60.0, 60.0);
        let (hover, clicked) = self.click_area(mute_id, btn, true);
        let t = self.anim(id("mute-shape"), (shown_muted || hover) as u8 as f32);
        let press = self.anim(id("mute-press"), (hover && self.pressed(mute_id)) as u8 as f32);
        let tm = self.anim_with(id("mute-color"), shown_muted as u8 as f32, 220.0);
        let (bg, fg) = (lerp(p.primary, p.error_container, tm), lerp(p.on_primary, p.on_error_container, tm));
        let radius = (18.0 + 12.0 * t) * (1.0 - 0.35 * press);
        // Landing: the button swells a little while the phone settles into the stand.
        let swell = if self.ui.joining && self.ui.want { (self.ui.coil - 1.0).max(0.0) * 18.0 } else { 0.0 };
        // Muted, the squircle turns into the sun (always turning clockwise as it does).
        let shape = self.spring_with(id("mute-cookie"), shown_muted as u8 as f32, 260.0, 0.55);
        let spin = self.turning(id("mute-spin"), shown_muted as u32, 1.4);
        self.cv.fill_squircookie(Rect::new(btn.x - swell, btn.y - swell, btn.w + 2.0 * swell, btn.h + 2.0 * swell), radius + swell, shape.clamp(0.0, 1.0), 1.0, spin, bg);
        self.ui.mic_btn = Some((btn, bg, fg, radius));
        let (slash, tilt) = self.slash_and_tilt("mute-slash", shown_muted, 170.0);
        let join = self.ui.join;
        // Pressing squeezes the icon, and it springs back a little past its size on release. The
        // disconnect button, on the other side, loosens the phone from its stand.
        let squeeze = self.spring_with(id("mute-squeeze"), 1.0 - 0.16 * press, 520.0, 0.4);
        let bye_rect = Rect::new(x + inner - 40.0, btn.y + 10.0, 40.0, 40.0);
        let (bye_over, bye_down) = (self.hover(bye_rect), self.pressed(id("disconnect")));
        let loosen = self.spring_with(id("loosen"), if bye_over && bye_down { 1.0 } else if bye_over { 0.45 } else { 0.0 }, 380.0, 0.4);
        if !self.ui.joining {
            let pose = crate::logo::MicPose { tilt, scale: squeeze, loosen, flat: 0.0 };
            crate::logo::draw_mic_posed(self.cv, btn.cx(), btn.cy(), MIC_ICON, fg, slash, pose);
        } else {
            // The stand is there; the phone is still on its way (see `join_overlay`).
            self.mic_stand(btn, fg, join);
        }
        if clicked {
            self.hold(mute_id, (!muted) as u8 as f32);
            self.out.actions.push(Action::Mute(!muted));
        }
        let title = if shown_muted { self.s.mic_muted } else { self.s.mic_on };
        let hint = if shown_muted { self.s.tap_unmute } else { self.s.tap_mute };
        self.text(title, x + 76.0, btn.y + 21.0, 16.0, Weight::Semi, p.on_surface, Align::Left);
        self.text(hint, x + 76.0, btn.y + 42.0, 12.5, Weight::Regular, p.on_surface_variant, Align::Left);

        // Disconnect: a round power button in the corner. It turns red when the mouse is on it.
        let bye = Rect::new(x + inner - 40.0, btn.y + 10.0, 40.0, 40.0);
        let bye_id = id("disconnect");
        let (bye_hover, bye_clicked) = self.click_area(bye_id, bye, true);
        let bt = self.anim(bye_id, bye_hover as u8 as f32);
        let bpress = self.anim(bye_id ^ 1, (bye_hover && self.pressed(bye_id)) as u8 as f32);
        let bradius = (20.0 - 8.0 * bpress) * (1.0 + 0.0 * bt);
        self.cv.fill_rrect(bye, bradius, lerp(p.secondary_container, p.error_container, bt));
        self.cv.icon_power(bye.cx(), bye.cy(), 22.0, lerp(p.on_secondary_container, p.on_error_container, bt));
        if bye_clicked {
            self.out.actions.push(Action::Disconnect);
        }
        self.tip(bye_id, bye, self.s.disconnect);

        // Volume.
        let vy = r.y + 94.0;
        let vol_id = id("volume");
        let shown = self.held(vol_id, phone.volume);
        self.text(self.s.volume, x, vy + 8.0, 13.0, Weight::Regular, p.on_surface, Align::Left);
        self.text(&format!("{}%", (shown * 100.0).round()), x + inner, vy + 8.0, 13.0, Weight::Semi, p.primary, Align::Right);
        if let Some(v) = self.slider("volume", Rect::new(x, vy + 22.0, inner, 28.0), phone.volume, 3.0, true) {
            self.out.actions.push(Action::Volume(v));
        }

        // Level meters: one bar, or one per side in stereo; the peak in dB at the end of the first.
        let my = vy + 64.0;
        let peak = self.snap.levels[0].max(self.snap.levels[1]);
        // The levels are the square root of the amplitude: dB = 40 * log10(level).
        let level = peak as f32 / 64.0;
        let target_db = if level < 0.0316 { -60.0 } else { 40.0 * level.log10() };
        // The number glides in dB (up fast, down slowly), so it does not flicker.
        let db_id = id("db-value");
        let before = self.ui.anim.get(&db_id).copied().unwrap_or(target_db);
        let rate = if target_db > before { 14.0 } else { 3.0 };
        let shown_db = if (target_db - before).abs() < 0.3 { target_db } else { before + (target_db - before) * (self.input.dt * rate).clamp(0.0, 1.0) };
        if shown_db != target_db {
            self.out.light = true;
        }
        self.ui.anim.insert(db_id, shown_db);
        let silent = phone.muted || shown_db <= -59.5;
        let db_text = if silent { "— dB".to_string() } else { format!("{} dB", shown_db.round() as i32) };
        let hot = !silent && shown_db >= -6.0;
        self.text(&db_text, x + inner, my + 4.0, 11.5, Weight::Semi, if hot { p.error } else { p.on_surface_variant }, Align::Right);
        let bar_w = inner - 52.0;
        if phone.stereo {
            for (i, label) in ["L", "R"].iter().enumerate() {
                let y = my + i as f32 * 14.0;
                self.text(label, x, y + 4.0, 10.5, Weight::Semi, p.on_surface_variant, Align::Left);
                let key = if i == 0 { "meter-l" } else { "meter-r" };
                self.meter(key, Rect::new(x + 16.0, y, bar_w - 16.0, 8.0), self.snap.levels[i], true);
            }
        } else {
            self.meter("meter", Rect::new(x, my, bar_w, 8.0), peak, true);
        }

        // How the sound is sent: codec, bitrate, frequency and channels. Tap one to change it.
        let chips_y = my + if phone.stereo { 34.0 } else { 22.0 };
        self.info_chips(Rect::new(x, chips_y, inner, 44.0), &phone);

        // Microphone choice.
        let dy = r.bottom() - PAD - 52.0;
        let mic_id = id("mic");
        let mic = self.held(mic_id, phone.mic.map(|m| m as f32).unwrap_or(-1.0));
        let current = phone
            .mics
            .iter()
            .find(|(i, _)| *i as f32 == mic)
            .map(|(_, l)| l.clone())
            .unwrap_or_else(|| self.s.automatic.to_string());
        let field = Rect::new(x, dy, inner, 52.0);
        let open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::Mic);
        if self.dropdown("mic-field", field, self.s.microphone, &current, !phone.mics.is_empty(), open) {
            let mut items = vec![(self.s.automatic.to_string(), String::new())];
            items.extend(phone.mics.iter().map(|(i, l)| (l.clone(), i.to_string())));
            let selected = items.iter().position(|(_, v)| *v == if mic < 0.0 { String::new() } else { (mic as i64).to_string() });
            self.open_popup(PopKind::Mic, field, items, selected);
        }
    }

    /// Four small tiles under the level: codec, bitrate, frequency and channels, with what is really
    /// being received. The first, second and fourth open a menu to change it.
    fn info_chips(&mut self, r: Rect, phone: &crate::app::PhoneState) {
        let p = self.pal;
        let t = self.s;
        let st = self.snap.stats.clone();
        let pcm = match st.codec {
            1 => false,
            2 => true,
            _ => phone.low_latency,
        };
        let channels = if st.channels != 0 { st.channels as u32 } else if phone.stereo { 2 } else { 1 };
        let rate = if pcm { 48 * 16 * channels } else if phone.bitrate > 0 { phone.bitrate } else { 32 * channels };
        let gap = 6.0;
        let w = (r.w - 3.0 * gap) / 4.0;
        let cells: [(&str, &str, String, bool, PopKind); 4] = [
            ("chip-codec", t.info_codec, if pcm { "PCM".to_string() } else { "Opus".to_string() }, true, PopKind::Codec),
            ("chip-rate", t.info_bitrate, format!("{rate} kbps"), !pcm, PopKind::Bitrate),
            ("chip-hz", t.info_rate, "48 kHz".to_string(), false, PopKind::Codec),
            ("chip-ch", t.info_channels, (if channels == 2 { t.info_stereo } else { t.info_mono }).to_string(), phone.can_stereo, PopKind::Channels),
        ];
        for (i, (name, label, value, clickable, kind)) in cells.into_iter().enumerate() {
            let cell = Rect::new(r.x + i as f32 * (w + gap), r.y, w, r.h);
            let open = clickable && matches!(&self.ui.popup, Some(pop) if pop.kind == kind);
            let (hover, clicked) = self.click_area(id(name), cell, clickable);
            let press = self.anim(id(name) ^ 1, (hover && self.pressed(id(name))) as u8 as f32);
            let shrink = 1.0 - 0.03 * press;
            let c = Rect::new(cell.cx() - cell.w * shrink / 2.0, cell.cy() - cell.h * shrink / 2.0, cell.w * shrink, cell.h * shrink);
            self.cv.fill_rrect(c, 14.0, p.card_high);
            if hover {
                self.overlay(c, 14.0, 14);
            }
            if open {
                self.cv.stroke_rrect(c, 14.0, 2.0, p.primary);
            }
            let label_color = if open { p.primary } else { p.on_surface_variant };
            self.text(&self.cv.fit(label, c.w - 16.0, 10.5, Weight::Regular), c.x + 9.0, c.y + 14.0, 10.5, Weight::Regular, label_color, Align::Left);
            self.text(&self.cv.fit(&value, c.w - 14.0, 12.5, Weight::Semi), c.x + 9.0, c.y + 31.0, 12.5, Weight::Semi, p.on_surface, Align::Left);
            if clicked {
                let (items, selected): (Vec<(String, String)>, Option<usize>) = match kind {
                    PopKind::Codec => (
                        vec![(t.info_opus.to_string(), "opus".to_string()), (t.info_pcm.to_string(), "pcm".to_string())],
                        Some(pcm as usize),
                    ),
                    PopKind::Bitrate => {
                        let options = [0u32, 16, 24, 32, 48, 64, 96, 128, 192, 256];
                        let items = options
                            .iter()
                            .map(|k| (if *k == 0 { format!("{} ({} kbps)", t.info_auto, 32 * channels) } else { format!("{k} kbps") }, k.to_string()))
                            .collect();
                        (items, options.iter().position(|k| *k == phone.bitrate))
                    }
                    _ => (
                        vec![(t.info_mono.to_string(), "1".to_string()), (t.info_stereo.to_string(), "2".to_string())],
                        Some((channels == 2) as usize),
                    ),
                };
                self.open_popup(kind, cell, items, selected);
            }
        }
    }

    fn sound_card(&mut self, r: Rect) {
        // With no phone, the switches still work: they show what the phone last had (or what was
        // changed here) and the change is sent when a phone connects.
        let ph = self.snap.phone.clone();
        let enabled = true;
        let saved = self.snap.prefs.send.clone();
        let (can_echo, can_gain, can_stereo) = match &ph {
            Some(ph) => (ph.can_echo, ph.can_gain, ph.can_stereo),
            // No phone: what the last one could do (a phone never seen can do what is usual).
            None => (
                saved.get("can_echo").copied().unwrap_or(true),
                saved.get("can_gain").copied().unwrap_or(true),
                saved.get("can_stereo").copied().unwrap_or(false),
            ),
        };
        let flag = |key: &str| saved.get(key).copied().unwrap_or(false);
        let ph = ph.unwrap_or_else(|| crate::app::PhoneState {
            echo: flag("echo"),
            noise: flag("noise"),
            gain: flag("gain"),
            stereo: flag("stereo"),
            low_latency: flag("low_latency"),
            ..Default::default()
        });
        let p = self.pal;
        let a = self.dim(enabled);
        let t = self.s;
        let x = r.x + PAD + 6.0;
        let inner = r.w - 2.0 * PAD - 8.0;
        self.text(t.sound, x, r.y + 26.0, 13.0, Weight::Semi, with_alpha(p.primary, a), Align::Left);
        // The effects are toggle tiles: round when off, a squarer shape when on, each with its own
        // picture. The full name is in the tooltip.
        let mut tiles: Vec<(&str, &str, &str, TileIcon, bool, fn(bool) -> Action)> = Vec::new();
        if can_echo {
            tiles.push(("echo", t.tile_echo, t.echo, TileIcon::Echo, ph.echo, Action::Echo));
        }
        tiles.push(("noise", t.tile_noise, t.noise, TileIcon::Sparkle, ph.noise, Action::Noise));
        if can_gain {
            tiles.push(("gain", t.tile_gain, t.gain, TileIcon::Gain, ph.gain, Action::Gain));
        } else {
            // This phone's microphone has no automatic gain: the PC does it.
            tiles.push(("gain-pc", t.tile_gain, t.gain_pc, TileIcon::Gain, self.snap.prefs.pc_gain, Action::PcGain));
        }
        // (The channels, mono or stereo, are chosen from the info chip.)
        let _ = can_stereo;
        let gap = 10.0;
        let tw = (inner - gap) / 2.0;
        let th = 60.0;
        let top = r.y + 40.0;
        for (i, (name, label, tip, icon, value, make)) in tiles.iter().enumerate() {
            let rect = Rect::new(x + (i % 2) as f32 * (tw + gap), top + (i / 2) as f32 * (th + gap), tw, th);
            if let Some(v) = self.toggle_tile(name, rect, label, *icon, *value, enabled) {
                self.out.actions.push(make(v));
            }
            self.tip(id(name), rect, tip);
        }
        // The audio treatment: the next tile. Its button turns it on or off, and the arrow opens its page.
        let n = tiles.len();
        let rect = Rect::new(x + (n % 2) as f32 * (tw + gap), top + (n / 2) as f32 * (th + gap), tw, th);
        self.audio_tile(rect);
        let rows = (n + 2) / 2;
        let mut y = top + rows as f32 * (th + gap) - gap;
        y += 8.0;
        self.text(t.sending, x, y + 6.0, 12.5, Weight::Regular, with_alpha(p.on_surface_variant, a), Align::Left);
        let seg = Rect::new(x, y + 18.0, inner, 40.0);
        let selected = ph.low_latency as usize;
        if let Some(i) = self.segmented("send-mode", seg, [t.compact, t.low_latency], selected, enabled) {
            self.out.actions.push(Action::LowLatency(i == 1));
        }
        let shown = self.held(id("send-mode"), selected as f32) as usize;
        let hint = if shown == 1 { t.hint_low } else { t.hint_compact };
        self.text(hint, x + 2.0, seg.bottom() + 14.0, 12.0, Weight::Regular, with_alpha(p.on_surface_variant, a), Align::Left);
    }

    /// The PC side: where the sound goes (left half) and listening on the PC (right half).
    fn bottom_card(&mut self, r: Rect) {
        let p = self.pal;
        let half = (r.w - 3.0 * PAD) / 2.0;
        let left = Rect::new(r.x + PAD + 6.0, r.y, half - 6.0, r.h);
        let right = Rect::new(r.x + 2.0 * PAD + half + 6.0, r.y, half - 6.0, r.h);

        // Output for the apps.
        let out = self.snap.output.clone();
        let current = out
            .devices
            .iter()
            .find(|d| **d == out.wanted)
            .or_else(|| out.devices.iter().find(|d| !out.wanted.is_empty() && d.to_lowercase().contains(&out.wanted.to_lowercase())))
            .cloned()
            .or_else(|| (!out.current.is_empty()).then(|| out.current.clone()))
            .unwrap_or_else(|| self.s.no_output.to_string());
        let field = Rect::new(left.x, r.y + 18.0, left.w, 60.0);
        let open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::Output);
        if self.device_tile("output-field", field, self.s.output, &current, TileIcon::Gain, !out.devices.is_empty(), open) {
            let items: Vec<(String, String)> = out.devices.iter().map(|d| (d.clone(), d.clone())).collect();
            let selected = items.iter().position(|(_, v)| *v == current);
            self.open_popup(PopKind::Output, field, items, selected);
        }
        let y = field.bottom() + 10.0;
        // "CABLE-A Input" and "CABLE-B Input" are other products of VB-Audio; only this one is the cable.
        if !out.devices.iter().any(|d| d.to_lowercase().contains("cable input")) {
            let cable = crate::cable::state();
            let message = match cable {
                crate::cable::DOWNLOADING => self.s.cable_downloading,
                crate::cable::RESTART => self.s.cable_installer,
                _ => self.s.cable_missing,
            };
            let lines = self.cv.wrap(message, left.w - 112.0, 12.0, Weight::Regular);
            let box_ = Rect::new(left.x, y, left.w, (lines.len() as f32 * 15.0 + 18.0).max(48.0));
            self.cv.fill_rrect(box_, 18.0, p.primary_container);
            let top = box_.cy() - (lines.len() as f32 - 1.0) * 7.5;
            for (k, line) in lines.iter().enumerate() {
                self.text(line, box_.x + 14.0, top + k as f32 * 15.0, 12.0, Weight::Regular, p.on_primary_container, Align::Left);
            }
            let btn = Rect::new(box_.right() - 86.0, box_.cy() - 16.0, 76.0, 32.0);
            if cable == crate::cable::IDLE && self.button("cable", btn, self.s.cable_download, true) {
                self.out.actions.push(Action::GetVbCable);
            }
        } else {
            // A device that is not found comes as a notice (see `toast_layer`); the hint stays the same.
            for (k, line) in self.cv.wrap(self.s.output_hint, left.w, 12.0, Weight::Regular).iter().enumerate() {
                self.text(line, left.x + 2.0, y + 8.0 + k as f32 * 15.0, 12.0, Weight::Regular, p.on_surface_variant, Align::Left);
            }
        }

        // Listening on the PC.
        let m = self.snap.monitor.clone();
        let row = Rect::new(right.x, r.y + 18.0, right.w, 60.0);
        self.tip(id("listen-tip"), row, self.s.listen_hint);
        if let Some(v) = self.toggle_tile("listen", row, self.s.listen, TileIcon::Headphones, m.enabled, true) {
            self.out.actions.push(Action::Monitor(v));
        }
        let on = self.held(id("listen"), m.enabled as u8 as f32) > 0.5;
        if on {
            let field = Rect::new(right.x, row.bottom() + 10.0, right.w * 0.62, 56.0);
            let current = if m.device.is_empty() { self.s.windows_default.to_string() } else { m.device.clone() };
            let open = matches!(&self.ui.popup, Some(pop) if pop.kind == PopKind::MonitorDevice);
            if self.device_tile("monitor-field", field, self.s.device, &current, TileIcon::Headphones, true, open) {
                let mut items = vec![(self.s.windows_default.to_string(), String::new())];
                items.extend(self.snap.output.devices.iter().map(|d| (d.clone(), d.clone())));
                let selected = items.iter().position(|(_, v)| *v == m.device);
                self.open_popup(PopKind::MonitorDevice, field, items, selected);
            }
            let shown = self.held(id("monitor-volume"), m.volume);
            let slider = Rect::new(field.right() + 14.0, field.cy() - 14.0, right.right() - field.right() - 14.0 - 42.0, 28.0);
            self.text(&format!("{}%", (shown * 100.0).round()), right.right(), field.cy(), 13.0, Weight::Semi, p.primary, Align::Right);
            if let Some(v) = self.slider("monitor-volume", slider, m.volume, 2.0, true) {
                self.out.actions.push(Action::MonitorVolume(v));
            }
        }
    }

    // ----- popups and dialogs ------------------------------------------------------------

    fn open_popup(&mut self, kind: PopKind, anchor: Rect, items: Vec<(String, String)>, selected: Option<usize>) {
        let scroll = selected.map(|s| s.saturating_sub(2) as f32 * POPUP_ITEM_H).unwrap_or(0.0);
        self.ui.popup = Some(Popup { kind, anchor, items, selected, scroll, shown: scroll, fresh: true });
    }

    fn popup_layer(&mut self) {
        let reveal_id = id("popup-reveal");
        self.freeze_here(2);
        let Some(mut pop) = self.ui.popup.take() else {
            // The one that was just closed folds back up.
            if let Some((old, r)) = self.ui.popup_out.take() {
                let t = self.anim_with(reveal_id, 0.0, 260.0);
                if t > 0.01 {
                    self.paint_popup(&old, r, t, false);
                    self.ui.popup_out = Some((old, r));
                    self.out.animating = true;
                }
            }
            return;
        };
        self.ui.popup_out = None;
        if pop.fresh {
            // A new menu fades in and rises a little, like the dialogs (only less).
            self.ui.anim.insert(reveal_id, 0.0);
            self.ui.anim_speed.insert(reveal_id, 0.0);
        }
        let reveal = self.anim_with(reveal_id, 1.0, 260.0);
        let item_h = POPUP_ITEM_H;
        // A long list shows half an item at the bottom, so it is plain that it goes on.
        let rows = if pop.items.len() <= 8 { pop.items.len() as f32 } else { 7.5 };
        let inner_h = rows * item_h;
        let h = inner_h + 16.0;
        let below = pop.anchor.bottom() + 4.0;
        let y = if below + h <= self.size.1 - 6.0 { below } else { (pop.anchor.y - 4.0 - h).max(6.0) };
        // The small tiles open a menu wider than themselves, so the names can be read.
        let want = match pop.kind {
            PopKind::Codec => 290.0,
            PopKind::Bitrate => 170.0,
            PopKind::Channels => 130.0,
            PopKind::FxPreset(_) => 280.0,
            _ => 0.0,
        };
        let width = pop.anchor.w.max(want);
        let left = pop.anchor.x.min(self.size.0 - 6.0 - width).max(6.0);
        let r = Rect::new(left, y, width, h);
        let (mx, my) = self.input.mouse;

        // Scrolling (it glides) and picking.
        let max_scroll = (pop.items.len() as f32 * item_h - inner_h).max(0.0);
        let scroll_id = id("popup-scroll");
        if pop.fresh {
            pop.scroll = pop.scroll.min(max_scroll);
            self.ui.anim.insert(scroll_id, pop.scroll);
            self.ui.anim_speed.insert(scroll_id, 0.0);
        }
        if r.contains(mx, my) && self.input.wheel != 0.0 {
            pop.scroll -= self.input.wheel * item_h * 1.1;
        }
        pop.scroll = pop.scroll.clamp(0.0, max_scroll);
        let shown = self.anim(scroll_id, pop.scroll);
        if (shown - pop.scroll).abs() > 0.3 {
            self.out.animating = true;
        }
        let mut closed = false;
        if !pop.fresh {
            if self.input.pressed && !r.contains(mx, my) {
                closed = true;
            }
            let inner = Rect::new(r.x, r.y + 8.0, r.w, inner_h);
            if self.input.released && inner.contains(mx, my) {
                let index = ((my - inner.y + shown) / item_h).floor();
                if index >= 0.0 && (index as usize) < pop.items.len() {
                    let index = index as usize;
                    let value = pop.items[index].1.clone();
                    let action = match pop.kind {
                        PopKind::Mic => {
                            let mic = value.parse::<i64>().ok();
                            self.hold(id("mic"), mic.map(|m| m as f32).unwrap_or(-1.0));
                            Action::Mic(mic)
                        }
                        PopKind::Codec => Action::LowLatency(value == "pcm"),
                        PopKind::Bitrate => Action::Bitrate(value.parse().unwrap_or(0)),
                        PopKind::Channels => Action::Stereo(value == "2"),
                        PopKind::Output => Action::Output(value),
                        PopKind::MonitorDevice => Action::MonitorDevice(value),
                        PopKind::ShortcutAction(row) => Action::ShortcutAction(row, value),
                        PopKind::FxPreset(part) => {
                            // "r2" a ready-made one, "s0" one saved (its cross, at the right end, deletes it), "save".
                            let n = value[1..].parse::<usize>().unwrap_or(0);
                            let cross = mx > r.right() - 8.0 - 40.0;
                            let pen = !cross && mx > r.right() - 8.0 - 76.0;
                            let refresh = !cross && !pen && mx > r.right() - 8.0 - 112.0;
                            use crate::fx::FxSet;
                            // A whole setting arrives at once: what was held from the mouse is stale.
                            self.ui.holds.clear();
                            if value.starts_with('s') && value != "save" && pen {
                                // The pencil opens a small window to rename it (an empty name changes nothing).
                                let name = self.snap.prefs.fx.saved.names(part).get(n).cloned().unwrap_or_default();
                                // A number is the name it got when saved: the box starts with how it is shown.
                                let name = if name.parse::<u32>().is_ok() { format!("{} {}", self.s.preset_mine, name) } else { name };
                                self.ui.renaming = Some(Renaming { part, index: n, text: name, fresh: false });
                                self.ui.editing = None;
                                Action::FxRename(part, n, String::new())
                            } else {
                                if value == "save" {
                                    // The setting is kept at once with a number; the window then asks for a name.
                                    let fx = &self.snap.prefs.fx;
                                    let next = fx.saved.names(part).iter().filter_map(|n| n.parse::<u32>().ok()).max().unwrap_or(0) + 1;
                                    self.ui.renaming = Some(Renaming { part, index: fx.saved.count(part), text: format!("{} {}", self.s.preset_mine, next), fresh: true });
                                    self.ui.editing = None;
                                }
                                Action::Fx(match value.as_str() {
                                    "save" => FxSet::Save(part),
                                    v if v.starts_with('s') && v != "save" && refresh => FxSet::Update(part, n),
                                    "reset" => FxSet::Reset,
                                    v if v.starts_with('s') && cross => FxSet::Delete(part, n),
                                    v if v.starts_with('s') => FxSet::Load(part, n),
                                    _ => FxSet::Ready(part, n),
                                })
                            }
                        }
                    };
                    self.out.actions.push(action);
                    closed = true;
                }
            }
        }
        pop.fresh = false;

        if reveal < 0.999 {
            self.out.animating = true;
        }
        if closed {
            self.ui.popup_out = Some((pop.clone(), r));
        }
        pop.shown = shown;
        self.paint_popup(&pop, r, reveal, true);
        if !closed {
            self.ui.popup = Some(pop);
        }
    }

    /// Draws a menu faded in to `reveal` (0 to 1): it rises 8 px while it appears.
    fn paint_popup(&mut self, pop: &Popup, r: Rect, reveal: f32, live: bool) {
        let p = self.pal;
        let item_h = POPUP_ITEM_H;
        let (mx, my) = self.input.mouse;
        let reveal = reveal.clamp(0.0, 1.0);
        let keep = self.cv.alpha();
        self.cv.set_alpha(keep * reveal);
        self.cv.set_offset(0.0, (1.0 - reveal) * 8.0);
        self.paint_popup_panel(pop, r, live);
        self.cv.set_offset(0.0, 0.0);
        self.cv.set_alpha(keep);
    }

    fn paint_popup_panel(&mut self, pop: &Popup, r: Rect, live: bool) {
        let p = self.pal;
        let item_h = POPUP_ITEM_H;
        let (mx, my) = self.input.mouse;
        let rr = r;
        self.shadow(rr, 20.0);
        self.cv.fill_rrect(rr, 20.0, p.card_high);
        self.cv.stroke_rrect(rr, 20.0, 1.0, with_alpha(p.outline, 70));

        // The items are cut off at the panel's edge, so a half item at the bottom is half drawn.
        let inner = Rect::new(r.x, r.y + 8.0, r.w, r.h - 16.0);
        let top = inner.y.max(rr.y);
        let bottom = inner.bottom().min(rr.bottom());
        if bottom <= top {
            return;
        }
        self.cv.set_clip(Some(Rect::new(r.x, top, r.w, bottom - top)));
        let first = (pop.shown / item_h).floor().max(0.0) as usize;
        for index in first..pop.items.len() {
            let y = inner.y + index as f32 * item_h - pop.shown;
            if y > bottom {
                break;
            }
            let item = Rect::new(r.x + 8.0, y, r.w - 16.0, item_h);
            let hover = live && item.contains(mx, my) && inner.contains(mx, my);
            if hover {
                self.out.hand = true;
                self.out.hot = id("popup") + index as u32;
            }
            let selected = pop.selected == Some(index);
            if selected {
                self.cv.fill_rrect(item, 14.0, p.secondary_container);
            } else if hover {
                self.overlay(item, 14.0, 20);
            }
            let color = if selected { p.on_secondary_container } else { p.on_surface };
            let room = if pop.items[index].1.starts_with('s') && pop.items[index].1 != "save" { item.w - 126.0 } else { item.w - 50.0 };
            let text = self.cv.fit(&pop.items[index].0, room, 13.5, Weight::Regular);
            self.text(&text, item.x + 14.0, item.cy(), 13.5, Weight::Regular, color, Align::Left);
            if pop.items[index].1.starts_with('s') && pop.items[index].1 != "save" {
                // A saved setting has a cross to delete it.
                let x = Rect::new(item.right() - 40.0, item.y, 40.0, item.h);
                let pen = Rect::new(x.x - 36.0, item.y, 36.0, item.h);
                let refresh = Rect::new(pen.x - 36.0, item.y, 36.0, item.h);
                let on_refresh = hover && refresh.contains(mx, my);
                if on_refresh {
                    self.cv.fill_rrect(Rect::new(refresh.cx() - 14.0, refresh.cy() - 14.0, 28.0, 28.0), 14.0, with_alpha(p.primary, 40));
                    self.tip(id("popup-update"), refresh, self.s.preset_update);
                }
                self.cv.icon_restore(refresh.cx(), refresh.cy(), 15.0, if on_refresh { p.primary } else { with_alpha(color, 150) });
                let on_pen = hover && pen.contains(mx, my);
                if on_pen {
                    self.cv.fill_rrect(Rect::new(pen.cx() - 14.0, pen.cy() - 14.0, 28.0, 28.0), 14.0, with_alpha(p.primary, 40));
                    self.tip(id("popup-rename"), pen, self.s.preset_rename);
                }
                self.cv.icon_edit(pen.cx(), pen.cy(), 15.0, if on_pen { p.primary } else { with_alpha(color, 150) });
                let on_cross = hover && x.contains(mx, my);
                if on_cross {
                    self.cv.fill_rrect(Rect::new(x.cx() - 14.0, x.cy() - 14.0, 28.0, 28.0), 14.0, with_alpha(p.error, 40));
                    self.tip(id("popup-delete"), x, self.s.preset_delete);
                }
                self.cv.icon_x(x.cx(), x.cy(), 12.0, if on_cross { p.error } else { with_alpha(color, 150) });
            } else if selected {
                self.cv.icon_check(item.right() - 22.0, item.cy(), 16.0, color);
            }
        }
        self.cv.set_clip(None);
    }

    /// A soft shadow under `r`, made of a few faint outlines.
    fn shadow(&mut self, r: Rect, radius: f32) {
        // Four soft rings (each a little darker than the one before it is wide).
        for k in [1.0f32, 3.0, 5.0, 7.0] {
            let grow = Rect::new(r.x - k, r.y - k + 2.0, r.w + 2.0 * k, r.h + 2.0 * k);
            // Only the ring around the card: what is under the card is covered anyway.
            self.cv.fill_ring(grow, radius + k, r, radius, [0, 0, 0, if self.pal.dark { 9 } else { 5 }]);
        }
    }

    /// The way every dialog comes and goes: the dimming fades without moving, the panel fades and
    /// rises 18 px in 260 ms, and the same backwards when it closes (nothing in it answers then).
    fn dialog_anim(&mut self, key: &str, open: bool, body: impl FnOnce(&mut Self)) {
        let t = self.anim_with(id(key), open as u8 as f32, 260.0);
        if !open && t < 0.01 {
            return;
        }
        let was_modal = self.modal;
        if !open {
            self.modal = true;
        }
        self.cv.set_alpha(t.clamp(0.0, 1.0));
        self.cv.set_offset(0.0, (1.0 - t) * 18.0);
        body(self);
        self.cv.set_alpha(1.0);
        self.cv.set_offset(0.0, 0.0);
        self.modal = was_modal;
    }

    /// A press outside the dialog's panel (but not in the title bar) while it is open.
    fn pressed_outside(&self, panel: Rect) -> bool {
        let (mx, my) = self.input.mouse;
        let on_notice = self.ui.forgetting.is_some() && self.undo_box().contains(mx, my);
        self.input.pressed && my > TITLE_H && !panel.contains(mx, my) && self.ui.popup.is_none() && !on_notice
    }

    /// Where the notice that offers to undo forgetting a phone sits (a press on it is not a press outside a dialog).
    fn undo_box(&self) -> Rect {
        let (sw, _) = self.size;
        let w = (sw - 2.0 * PAD - 24.0).min(380.0);
        Rect::new((sw - w) / 2.0, TITLE_H + 8.0, w, 52.0)
    }

    fn dialog_frame(&mut self, w: f32, h: f32) -> Rect {
        let p = self.pal;
        let (sw, sh) = self.size;
        // Never over the title bar (its buttons stay in view and work).
        let r = Rect::new((sw - w) / 2.0, ((sh - h) / 2.0).max(TITLE_H + 6.0), w, h);
        if self.pasted {
            // The rest (dimming, shadow, the dialog's panel) is already in the pasted picture.
            self.cv.fill_rrect(Rect::new(0.0, 0.0, sw, TITLE_H), 0.0, p.scrim);
            return r;
        }
        // The dimming stays put while the panel rises (it only fades with the rest).
        let (ox, oy) = self.cv.offset();
        self.cv.set_offset(0.0, 0.0);
        self.cv.fill_rrect(Rect::new(0.0, 0.0, sw, sh), 0.0, p.scrim);
        self.cv.set_offset(ox, oy);
        self.shadow(r, 28.0);
        self.cv.fill_rrect(r, 28.0, p.card_high);
        r
    }

    /// What is open over the window and has finished appearing, so the window under it is still:
    /// 1 the preferences, 2 a menu (a dropdown) over the window itself.
    fn frozen_kind(&self) -> Option<u8> {
        if self.snap.pairing.is_some() || self.ui.phones_open || self.ui.qr_open {
            return None;
        }
        if self.ui.prefs_open {
            return (self.ui.anim.get(&id("prefs-open")) == Some(&1.0)).then_some(1);
        }
        match &self.ui.popup {
            Some(pop) if !pop.fresh && self.ui.anim.get(&id("popup-reveal")) == Some(&1.0) => Some(2),
            _ => None,
        }
    }

    fn title_px(&self) -> u32 {
        (TITLE_H * self.cv.scale).round() as u32
    }

    /// Puts the kept picture under the preferences back, if it is still right. True if it did.
    fn paste_frozen(&mut self) -> bool {
        if self.cv.is_dry() {
            return false;
        }
        let Some(kind) = self.frozen_kind() else {
            self.ui.frozen = None;
            self.ui.frozen_since = None;
            return false;
        };
        let y = self.title_px();
        let size = (self.cv.width(), self.cv.height());
        let edge = (self.input.rounded, self.input.maximized);
        if let Some(f) = self.ui.frozen.as_mut() {
            // The level meter alone changing is not a reason to draw it all again.
            f.snap.levels = self.snap.levels;
            if f.kind == kind && f.size == size && f.edge == edge && f.pal == self.pal && f.snap == *self.snap && self.cv.paste_below(&f.img, y) {
                return true;
            }
            self.ui.frozen = None;
            self.ui.frozen_since = None;
        }
        false
    }

    /// Right after the dialog's panel is drawn: keeps the picture under it for the next frames
    /// (after a short wait, so the cards below have finished fading out of their hover).
    fn freeze_here(&mut self, kind: u8) {
        if self.cv.is_dry() || self.pasted || self.frozen_kind() != Some(kind) || self.ui.frozen.is_some() {
            return;
        }
        let since = *self.ui.frozen_since.get_or_insert(self.input.now_ms);
        if self.input.now_ms.saturating_sub(since) < 400 {
            self.out.animating = true; // Time has to keep passing.
            return;
        }
        if let Some(img) = self.cv.snapshot_below(self.title_px()) {
            self.ui.frozen = Some(Frozen {
                kind,
                size: (self.cv.width(), self.cv.height()),
                edge: (self.input.rounded, self.input.maximized),
                pal: self.pal,
                snap: self.snap.clone(),
                img,
            });
        }
    }

    /// The list of paired phones. A row connects the phone when it is near; the cross forgets it (the row
    /// goes at once, and a notice offers to undo for a few seconds before it is really forgotten).
    fn phones_dialog(&mut self) {
        let open = self.ui.phones_open && self.snap.pairing.is_none();
        self.dialog_anim("phones-open", open, |f| f.phones_body());
    }

    fn phones_body(&mut self) {
        let p = self.pal;
        let all = self.snap.phones.clone();
        // Which one is connected goes by its id: two saved phones can have the same name (the phone app
        // was reinstalled, so the old one is still listed), and only one of them is the connected one.
        let connected = self.snap.phone.is_some();
        let (connected_id, connected_name) = (self.snap.phone_id.clone(), self.snap.phone_name.clone());
        let is_connected = move |pid: &str, name: &str| connected && if connected_id.is_empty() { name == connected_name } else { pid == connected_id };
        // Connected first, then the ones near, then the rest (already the most used first).
        let rank = |pid: &String, name: &String| -> u8 {
            if is_connected(pid, name) { 0 } else if self.snap.nearby.contains(pid) { 1 } else { 2 }
        };
        let pending = self.ui.forgetting.as_ref().map(|f| f.0.clone());
        self.ui.forgotten.retain(|f| all.iter().any(|(pid, _)| pid == f));
        let gone: Vec<String> = self.ui.forgotten.iter().cloned().chain(pending).collect();
        let mut phones: Vec<(String, String)> = all.clone();
        phones.sort_by_key(|(pid, name)| rank(pid, name));
        // How much of each row is there: 1 for one in the list, 0 for one that was forgotten (it
        // folds away and the ones under it slide up, and it unfolds again if the forgetting is undone).
        let presence: Vec<f32> = phones
            .iter()
            .map(|(pid, _)| self.anim_with(id(&format!("phone-here-{pid}")), (!gone.contains(pid)) as u8 as f32, 300.0).clamp(0.0, 1.0))
            .collect();
        let count_f: f32 = presence.iter().sum();
        let live = phones.iter().filter(|(pid, _)| !gone.contains(pid)).count();
        let empty = self.anim_with(id("phones-empty"), (live == 0 && count_f < 0.02) as u8 as f32, 300.0).clamp(0.0, 1.0);
        let shown_rows = count_f.min(PHONE_ROWS_MAX as f32);
        let h_list = 76.0 + shown_rows * PHONE_ROW_H + 16.0;
        let h = h_list + (300.0 - h_list) * empty;
        let r = self.dialog_frame(440.0, h);
        self.text(self.s.phones_title, r.x + 28.0, r.y + 38.0, 18.0, Weight::Semi, p.on_surface, Align::Left);

        // The "+" to pair another phone and the cross to close, at the top right.
        let x = Rect::new(r.right() - 16.0 - 36.0, r.y + 16.0, 36.0, 36.0);
        let add = Rect::new(x.x - 8.0 - 36.0, x.y, 36.0, 36.0);
        let mut close = self.icon_button("phones-x", x, Canvas::icon_x);
        if self.icon_button("phones-add", add, Canvas::icon_plus) {
            self.ui.phones_open = false;
            self.ui.qr_open = true;
            self.out.actions.push(Action::QrOpen);
        }
        self.tip(id("phones-add"), add, self.s.add_device);

        if empty > 0.01 {
            let before = self.cv.alpha();
            self.cv.set_alpha(before * empty);
            let c = (r.cx(), r.y + 128.0);
            self.cv.fill_flower(c.0, c.1, 44.0, 8, 0.1, self.input.now_ms as f32 / 60000.0, p.primary_container);
            self.cv.icon_phone_small(c.0, c.1, 38.0, p.on_primary_container);
            self.text(self.s.none_paired, r.cx(), r.y + 200.0, 14.5, Weight::Regular, p.on_surface_variant, Align::Center);
            let go = Rect::new(r.cx() - 110.0, r.y + 224.0, 220.0, 44.0);
            if empty > 0.9 && self.button("phones-pair", go, &format!("+  {}", self.s.pair_new), true) {
                self.ui.phones_open = false;
                self.ui.qr_open = true;
                self.out.actions.push(Action::QrOpen);
            }
            self.cv.set_alpha(before);
        }
        if empty < 0.99 {
            // From six phones on the list scrolls.
            let area = Rect::new(r.x + 16.0, r.y + 76.0, r.w - 32.0, (shown_rows * PHONE_ROW_H).max(0.0));
            let max_scroll = (count_f * PHONE_ROW_H - shown_rows * PHONE_ROW_H).max(0.0);
            let (mx, my) = self.input.mouse;
            if area.contains(mx, my) && self.input.wheel != 0.0 && max_scroll > 0.0 {
                self.ui.phones_scroll_to = (self.ui.phones_scroll_to - self.input.wheel * PHONE_ROW_H).clamp(0.0, max_scroll);
            }
            self.ui.phones_scroll_to = self.ui.phones_scroll_to.clamp(0.0, max_scroll);
            let scroll = self.anim(id("phones-scroll"), self.ui.phones_scroll_to);
            let before = self.cv.alpha();
            let mut y = area.y - scroll;
            for (i, (pid, name)) in phones.iter().enumerate() {
                let pr = presence[i];
                let slot = PHONE_ROW_H * pr;
                if pr > 0.003 {
                    // The row is clipped to its slot, so a row that folds away is cut from the bottom.
                    let top = y.max(area.y);
                    let bottom = (y + slot).min(area.bottom());
                    if bottom > top {
                        let row = Rect::new(area.x, y, area.w, PHONE_ROW_H - 8.0);
                        self.cv.set_clip(Some(Rect::new(area.x, top, area.w, bottom - top)));
                        self.cv.set_alpha(before * pr * pr * (1.0 - empty));
                        let here = is_connected(pid, name);
                        let near = self.snap.nearby.contains(pid);
                        self.phone_row(row, pid, name, here, near, area, pr > 0.98 && !gone.contains(pid));
                        self.cv.set_alpha(before);
                        self.cv.set_clip(None);
                    }
                }
                y += slot;
            }
        }

        close |= self.pressed_outside(r);
        if close {
            self.ui.phones_open = false;
        }
    }

    /// One row of the list of phones: a card with the phone, how it is, and (for one that is near)
    /// a "Connect" pill; the cross at the end forgets it.
    fn phone_row(&mut self, row: Rect, pid: &str, name: &str, here: bool, near: bool, area: Rect, live: bool) {
        let p = self.pal;
        let wid = id(&format!("phone-row-{pid}"));
        let forget = Rect::new(row.right() - 10.0 - 36.0, row.cy() - 18.0, 36.0, 36.0);
        let clickable = live && near && !here && self.snap.trying.is_none();
        let (hover, clicked) = self.click_area(wid, row, clickable);
        let over_forget = self.hover(forget);
        let glow = self.anim(wid ^ 2, (hover && !over_forget) as u8 as f32);
        let press = self.anim(wid ^ 1, (hover && !over_forget && self.pressed(wid)) as u8 as f32);
        let r2 = Rect::new(row.x + 1.5 * press, row.y + 1.0 * press, row.w - 3.0 * press, row.h - 2.0 * press);
        // A card for each: tinted for the phone that is connected, and a little for the ones near.
        let (bg, fg, sub_color) = if here {
            (p.primary_container, p.on_primary_container, p.on_primary_container)
        } else {
            (lerp(p.card_high, p.on_surface, if p.dark { 0.07 } else { 0.05 }), p.on_surface, if near { p.primary } else { p.on_surface_variant })
        };
        self.cv.fill_rrect(r2, 24.0, bg);
        self.cv.fill_rrect(r2, 24.0, with_alpha(fg, (22.0 * glow) as u8));
        let avatar = Rect::new(row.x + 12.0, row.cy() - 22.0, 44.0, 44.0);
        let on = here || near;
        self.cv.fill_rrect(avatar, 22.0, if on { p.primary } else { p.secondary_container });
        self.cv.icon_phone_small(avatar.cx(), avatar.cy(), 28.0, if on { p.on_primary } else { p.on_secondary_container });
        let want_pill = near && !here;
        let room = row.w - 12.0 - 44.0 - 14.0 - 10.0 - 36.0 - 8.0 - if want_pill { 96.0 } else { 0.0 };
        let shown = self.cv.fit(name, room, 15.0, Weight::Semi);
        self.text(&shown, row.x + 70.0, row.cy() - 9.0, 15.0, Weight::Semi, fg, Align::Left);
        let state = if here { self.s.connected } else if near { self.s.phone_nearby } else { self.s.paired };
        // How it was: when it connected last and how many times (a phone that never connected has no time).
        let (uses, last) = self.snap.phone_stats.iter().find(|(sid, ..)| sid == pid).map(|(_, u, l)| (*u, *l)).unwrap_or((0, 0));
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        // The longest text that fits (the label and the count are the first to go when there is no room).
        let mut options: Vec<String> = Vec::new();
        if here {
            if uses > 0 {
                options.push(format!("{} · {}", state, self.s.connections(uses)));
            }
        } else if last > 0 {
            let ago = self.s.ago(now.saturating_sub(last));
            if uses > 1 {
                options.push(format!("{} · {} {} · {}", state, self.s.last_connection, ago, self.s.connections(uses)));
            }
            options.push(format!("{} · {} {}", state, self.s.last_connection, ago));
            options.push(format!("{} · {}", state, ago));
        }
        options.push(state.to_string());
        let sub = options.iter().find(|o| self.cv.text_width(o, 12.5, Weight::Regular) <= room).cloned().unwrap_or_else(|| state.to_string());
        let sub = self.cv.fit(&sub, room, 12.5, Weight::Regular);
        self.text(&sub, row.x + 70.0, row.cy() + 11.0, 12.5, Weight::Regular, sub_color, Align::Left);

        // The pill that says a click here connects.
        if want_pill {
            let pill = Rect::new(forget.x - 8.0 - 88.0, row.cy() - 17.0, 88.0, 34.0);
            let grow = 1.0 + 0.04 * glow - 0.06 * press;
            let pill = Rect::new(pill.cx() - pill.w * grow / 2.0, pill.cy() - pill.h * grow / 2.0, pill.w * grow, pill.h * grow);
            self.cv.fill_rrect(pill, pill.h / 2.0, p.primary);
            self.text(self.s.connect_button, pill.cx(), pill.cy(), 13.5, Weight::Semi, p.on_primary, Align::Center);
        }

        // The cross: forgets the phone (with a few seconds to undo).
        let fid = id(&format!("phone-forget-{pid}"));
        let (fh, fclicked) = self.click_area(fid, forget, live);
        let fglow = self.anim(fid ^ 2, fh as u8 as f32);
        let fpress = self.anim(fid ^ 1, (fh && self.pressed(fid)) as u8 as f32);
        self.cv.fill_circle(forget.cx(), forget.cy(), 17.0 * (1.0 - 0.1 * fpress), with_alpha(p.error, (40.0 * fglow) as u8));
        self.cv.icon_x(forget.cx(), forget.cy(), 15.0, lerp(with_alpha(fg, 170), p.error, fglow));
        if fh && area.contains(self.input.mouse.0, self.input.mouse.1) {
            self.tip(fid, forget, self.s.forget);
        }
        if fclicked {
            self.forget_phone(pid);
        }
        if clicked && !over_forget {
            self.out.actions.push(Action::Connect(pid.to_string()));
        }
    }

    /// The phone leaves the list now; it is forgotten for real when the time to undo ends (see `undo_toast`).
    /// A phone forgotten before that one is forgotten for real at once.
    fn forget_phone(&mut self, pid: &str) {
        if let Some((old, _)) = self.ui.forgetting.take() {
            self.ui.forgotten.push(old.clone());
            self.out.actions.push(Action::Forget(old));
        }
        self.ui.forgetting = Some((pid.to_string(), self.input.now_ms));
    }

    /// The notice that comes after forgetting a phone: it drops in from the top like the others, with
    /// "Undo". When it ends the phone is forgotten for real. It has to be drawn (and counted) even with
    /// the list closed, so it lives in the frame, not in the list.
    fn undo_toast(&mut self) {
        let now = self.input.now_ms;
        let wid = id("undo-toast");
        if let Some((pid, since)) = self.ui.forgetting.clone() {
            // Only a frame that is looked at by the window can ask for it: a frame that only draws loses its actions
            // (the window runs a frame of the other kind when `forget_due` says so).
            if now.saturating_sub(since) >= FORGET_UNDO_MS && !self.input.painting {
                self.ui.forgotten.push(pid.clone());
                self.out.actions.push(Action::Forget(pid));
                self.ui.forgetting = None;
            }
        }
        let want = self.ui.forgetting.is_some();
        let t = self.anim_with(wid, want as u8 as f32, 260.0);
        if want && t > 0.98 {
            self.out.light = true; // Only the time passing: about 30 frames a second are enough.
        }
        if !want && t.abs() < 0.01 {
            self.ui.anim.remove(&wid);
            self.ui.anim_speed.remove(&wid);
            return;
        }
        let p = self.pal;
        let (sw, _) = self.size;
        let w = (sw - 2.0 * PAD - 24.0).min(380.0);
        let h = 52.0;
        let y = TITLE_H + 8.0 - (1.0 - t) * 8.0;
        let alpha = t.clamp(0.0, 1.0);
        let a = (alpha * 255.0) as u8;
        let box_ = Rect::new((sw - w) / 2.0, y, w, h);
        self.cv.fill_rrect(Rect::new(box_.x - 1.0, box_.y + 3.0, box_.w + 2.0, box_.h + 2.0), 26.0, with_alpha(p.scrim, (alpha * 70.0) as u8));
        self.cv.fill_rrect(box_, 26.0, with_alpha(p.primary_container, a));
        let shown = self.cv.fit(self.s.forgotten, box_.w - 24.0 - 96.0 - 12.0 - 8.0, 14.0, Weight::Semi);
        self.text(&shown, box_.x + 22.0, box_.cy(), 14.0, Weight::Semi, with_alpha(p.on_primary_container, a), Align::Left);
        let undo = Rect::new(box_.right() - 8.0 - 96.0, box_.cy() - 18.0, 96.0, 36.0);
        // The button is only live while the notice is on screen for real.
        if want && t > 0.5 && self.button("undo-forget", undo, self.s.undo, true) {
            self.ui.forgetting = None;
        } else if !want || t <= 0.5 {
            self.cv.fill_rrect(undo, 18.0, with_alpha(p.primary, a));
            self.text(self.s.undo, undo.cx(), undo.cy(), 13.5, Weight::Semi, with_alpha(p.on_primary, a), Align::Center);
        }
    }

    /// The small window that renames a saved setting: the name, "Cancel" and "Save" (Enter saves too).
    fn rename_dialog(&mut self) {
        let open = self.ui.renaming.is_some();
        if let Some(r) = self.ui.renaming.clone() {
            self.ui.last_rename = Some(r);
        }
        if self.ui.last_rename.is_none() {
            return;
        }
        self.dialog_anim("rename-open", open, |f| f.rename_body());
    }

    fn rename_body(&mut self) {
        let p = self.pal;
        let Some(state) = self.ui.renaming.clone().or_else(|| self.ui.last_rename.clone()) else { return };
        let r = self.dialog_frame(360.0, 214.0);
        let title = if state.fresh { self.s.name_title } else { self.s.rename_title };
        self.text(title, r.x + 28.0, r.y + 38.0, 18.0, Weight::Semi, p.on_surface, Align::Left);
        let field = Rect::new(r.x + 24.0, r.y + 64.0, r.w - 48.0, 56.0);
        // The field starts with the cursor in it, so the person can type at once.
        if self.ui.renaming.is_some() && self.ui.editing.is_none() && !self.ui.rename_started {
            self.ui.editing = Some(prefs::Edit::new(id("rename-preset"), &state.text));
        }
        self.ui.rename_started = self.ui.renaming.is_some();
        let enter = self.input.key.map(|k| k.1) == Some(0x0D);
        let typed = self.text_field("rename-preset", field, self.s.rename_label, &state.text);
        let mut text = state.text.clone();
        if let Some(t) = typed {
            text = t;
        } else if let Some(e) = self.ui.editing.as_ref().filter(|e| e.id == id("rename-preset")) {
            text = e.text.clone();
        }
        if let Some(open) = self.ui.renaming.as_mut() {
            open.text = text.clone();
        }
        let cancel = Rect::new(r.x + 24.0, r.bottom() - 24.0 - 44.0, 140.0, 44.0);
        let save = Rect::new(r.right() - 24.0 - 140.0, cancel.y, 140.0, 44.0);
        let mut done = false;
        if self.button("rename-cancel", cancel, self.s.rename_cancel, false) || self.pressed_outside(r) {
            self.ui.renaming = None;
            self.ui.editing = None;
        }
        let entered = enter && !text.trim().is_empty() && self.ui.renaming.is_some();
        if self.button("rename-save", save, self.s.rename_save, true) || entered {
            done = true;
        }
        if done {
            self.out.actions.push(Action::FxRename(state.part, state.index, text));
            self.ui.renaming = None;
            self.ui.editing = None;
        }
    }

    fn pairing_dialog(&mut self) {
        if let Some(asking) = self.snap.pairing.clone() {
            self.ui.last_pairing = Some(asking);
        }
        let open = self.snap.pairing.is_some();
        let Some((name, code)) = self.ui.last_pairing.clone() else { return };
        self.dialog_anim("pairing-open", open, |f| f.pairing_body(&name, &code));
    }

    fn pairing_body(&mut self, name: &str, code: &str) {
        let p = self.pal;
        let r = self.dialog_frame(360.0, 270.0);
        let title = self.cv.fit(&format!("{} {}", self.s.pair_title, name), r.w - 48.0, 17.0, Weight::Semi);
        self.text(&title, r.cx(), r.y + 38.0, 17.0, Weight::Semi, p.on_surface, Align::Center);
        self.text(if code.is_empty() { self.s.pair_qr_ask } else { self.s.pair_ask }, r.cx(), r.y + 66.0, 13.5, Weight::Regular, p.on_surface_variant, Align::Center);
        // A phone that read the code on screen has nothing to compare: the person only says yes.
        let by_code = code.is_empty();
        if by_code {
            self.cv.icon_phone(r.cx(), r.y + 128.0, 64.0, p.primary);
        } else {
            let spaced: String = code.chars().flat_map(|c| [c, ' ']).collect::<String>().trim_end().to_string();
            self.text(&spaced, r.cx(), r.y + 128.0, 40.0, Weight::Semi, p.primary, Align::Center);
        }
        let no = Rect::new(r.cx() - 8.0 - 120.0, r.bottom() - 28.0 - 44.0, 120.0, 44.0);
        let yes = Rect::new(r.cx() + 8.0, no.y, 120.0, 44.0);
        if self.button("pair-no", no, if by_code { self.s.deny } else { self.s.different }, false) {
            self.out.actions.push(Action::Pair(false));
        }
        if self.button("pair-yes", yes, if by_code { self.s.allow } else { self.s.same }, true) {
            self.out.actions.push(Action::Pair(true));
        }
    }

    // ----- the tray menu -----------------------------------------------------------------

    /// While a phone is being called its spring keeps loading: 0 at the start of the call, then
    /// more and more compressed (a little past a full press), the longer it takes.
    fn call_charge(&self) -> f32 {
        if self.ui.trying_since.is_none() && self.just_pressed_connect() {
            return 1.0;
        }
        match self.ui.trying_since {
            Some(t) => {
                let secs = self.input.now_ms.saturating_sub(t) as f32 / 1000.0;
                // Starts where a full press leaves it (1) so nothing bounces back up.
                1.0 + 0.9 * (1.0 - (-secs / 1.6).exp())
            }
            None => 0.0,
        }
    }

    /// "Connect" was pressed a moment ago and the call has not started yet.
    fn just_pressed_connect(&self) -> bool {
        self.ui.pressed_connect.map(|t| self.input.now_ms.saturating_sub(t) < 900).unwrap_or(false)
    }

    /// A call to a phone has lasted long enough that it is worth showing a loading ring.
    fn call_is_slow(&self) -> bool {
        self.ui.trying_since.map(|t| self.input.now_ms.saturating_sub(t) > 450).unwrap_or(false)
    }

    /// The tray menu's main row: a split button. With no phone connected it connects the paired
    /// phone that is near (and the part beside it opens the list of phones, or is a "+" to pair a
    /// new one); with a phone connected it mutes, and the part beside it disconnects. The two
    /// states turn into each other: the little phone becomes the microphone.
    fn tray_action_row(&mut self, r: Rect, muted: bool, mute_hold: u32) {
        let p = self.pal;
        let s = self.s;
        let phones = self.snap.phones.clone();
        let connected = self.snap.phone.is_some();
        let trying = self.snap.trying.is_some();
        let near = phones.iter().find(|(pid, _)| self.snap.nearby.contains(pid)).cloned();
        let can_connect = near.is_some() && !trying;
        let tj = self.anim_with(id("tray-join"), connected as u8 as f32, 420.0);
        let coil = self.spring_with(id("tray-coil"), connected as u8 as f32, 330.0, 0.55);
        // Connected, the main part takes the whole row (the disconnect button is up in the header).
        let main = Rect::new(r.x, r.y, r.w - 56.0 * (1.0 - tj), r.h);
        let side = Rect::new(r.right() - 52.0, r.y, 52.0, r.h);

        // ----- the main part -----
        let wid = id("tray-main");
        let enabled = connected || can_connect;
        let (hover, clicked) = self.click_area(wid, main, enabled);
        let press = self.anim(wid ^ 1, (hover && self.pressed(wid)) as u8 as f32);
        let glow = self.anim(wid ^ 4, hover as u8 as f32);
        let shown_muted = muted && connected && tj > 0.95;
        let tm = self.anim_with(wid ^ 2, shown_muted as u8 as f32, 220.0);
        let a_on = self.anim_with(wid ^ 6, enabled as u8 as f32, 500.0);
        let a = (90.0 + 165.0 * a_on) as u8;
        let (bg, fg) = (lerp(p.primary, p.error_container, tm), lerp(p.on_primary, p.on_error_container, tm));
        let inner = (8.0 + 14.0 * tj) - 3.0 * press;
        let outer = 22.0 - 6.0 * press;
        self.cv.fill_rrect4(main, [outer, inner, inner, outer], with_alpha(bg, a));
        self.cv.fill_rrect4(main, [outer, inner, inner, outer], with_alpha(fg, (22.0 * glow) as u8));

        // The icon: the little phone grows into the microphone, with its stand coming in.
        let target = if trying || (!connected && self.just_pressed_connect()) { self.call_charge() } else if hover && !connected && self.pressed(wid) { 1.0 } else if hover && !connected { 0.45 } else { 0.0 };
        let crouch = self.spring_with(wid ^ 0x77, target, 420.0, 0.45);
        let (cx, cy) = (main.x + 30.0, main.cy());
        let squeeze = self.spring_with(wid ^ 3, 1.0 - 0.12 * press * connected as u8 as f32, 520.0, 0.4);
        let (phase, tilt) = self.slash_and_tilt("tray-mute-slash", shown_muted, 170.0);
        if tj > 0.995 {
            let pose = crate::logo::MicPose { tilt, scale: squeeze, ..Default::default() };
            crate::logo::draw_mic_posed(self.cv, cx, cy, TRAY_MIC_ICON, with_alpha(fg, a), phase, pose);
        } else {
            let size = 29.2 + (TRAY_MIC_ICON - 29.2) * coil.clamp(0.0, 1.3);
            let rise = crate::logo::phone_rise(TRAY_MIC_ICON);
            let flat = 1.0 - smooth(((tj - 0.0) / 0.7).clamp(0.0, 1.0));
            let py = cy - rise * coil + 2.2 * crouch * (1.0 - tj);
            if tj < 0.02 {
                // Still the plain little phone: it can be squeezed like the one in the list.
                let (w, h) = (0.4 * 26.0 * (1.0 + 0.10 * crouch), 0.76 * 26.0 * (1.0 - 0.14 * crouch));
                self.cv.fill_rrect(Rect::new(cx - w / 2.0, py - h / 2.0, w, h), 0.08 * 26.0, with_alpha(fg, a));
            } else {
                crate::logo::draw_phone_at(self.cv, cx, py, size, with_alpha(fg, a), flat);
            }
            let keep = self.cv.alpha();
            self.cv.set_alpha(keep * smooth(((tj - 0.35) / 0.65).clamp(0.0, 1.0)));
            crate::logo::draw_mic_part(self.cv, cx, cy, size, with_alpha(fg, a), 0.0, crate::logo::MicPart::Handler);
            self.cv.set_alpha(keep);
            let grow = self.anim_with(wid ^ 9, (trying && self.call_is_slow()) as u8 as f32, 500.0);
            if grow > 0.01 {
                let turn = (self.input.now_ms % 1100) as f32 / 1100.0;
                self.cv.icon_spinner(cx, cy, 11.0 + 6.0 * grow, turn, 2.2 * grow, with_alpha(fg, (a as f32 * grow) as u8));
                self.out.animating = true;
            }
        }
        // The words: "Connect <phone>" leaves to the left as "Mute" comes in from the right.
        let label_x = main.x + 54.0;
        let off = self.cv.alpha();
        let _ = off;
        let connect_label = match (&near, trying) {
            (_, true) => s.calling.to_string(),
            (Some((_, name)), _) => format!("{} {}", s.tray_connect, name),
            _ => s.tray_connect.to_string(),
        };
        let shown = self.cv.fit(&connect_label, main.w - 54.0 - 14.0, 14.5, Weight::Semi);
        let keep = self.cv.alpha();
        self.cv.set_alpha(keep * (1.0 - smooth((tj / 0.6).clamp(0.0, 1.0))));
        self.text(&shown, label_x - 10.0 * tj, main.cy(), 14.5, Weight::Semi, with_alpha(fg, a), Align::Left);
        self.cv.set_alpha(keep * smooth(((tj - 0.3) / 0.7).clamp(0.0, 1.0)));
        let label = if muted { s.tray_unmute } else { s.tray_mute };
        self.text(label, label_x + 10.0 * (1.0 - tj), main.cy(), 14.5, Weight::Semi, with_alpha(fg, a), Align::Left);
        let hk = self.snap.prefs.mute_keys();
        if hk.1 != 0 {
            let text = hotkey_label(hk.0, hk.1);
            self.text(&text, main.right() - 16.0, main.cy(), 11.5, Weight::Regular, with_alpha(fg, (a as f32 * 0.8) as u8), Align::Right);
        }
        self.cv.set_alpha(keep);
        if clicked {
            if connected {
                self.hold(mute_hold, (!muted) as u8 as f32);
                self.out.actions.push(Action::Mute(!muted));
            } else if let Some((pid, _)) = near {
                self.out.actions.push(Action::Connect(pid));
                self.ui.pressed_connect = Some(self.input.now_ms);
            }
        }

        // ----- the part beside it (it goes away when the phone connects) -----
        let sid = id("tray-side");
        let dropdown = !connected && phones.len() > 1;
        let (shover, sclicked) = self.click_area(sid, side, !trying && !connected);
        let spress = self.anim(sid ^ 1, (shover && self.pressed(sid)) as u8 as f32);
        let sglow = self.anim(sid ^ 4, shover as u8 as f32);
        let sinner = 8.0 - 3.0 * spress;
        let souter = 22.0 - 6.0 * spress;
        let sa = ((90.0 + 165.0 * self.anim_with(sid ^ 6, (!trying) as u8 as f32, 500.0)) * (1.0 - smooth((tj / 0.6).clamp(0.0, 1.0)))) as u8;
        self.cv.fill_rrect4(side, [sinner, souter, souter, sinner], with_alpha(p.secondary_container, sa));
        self.cv.fill_rrect4(side, [sinner, souter, souter, sinner], with_alpha(p.on_secondary_container, (22.0 * sglow * (sa as f32 / 255.0)) as u8));
        let list_t = self.spring_with(sid ^ 3, (self.ui.tray_list && dropdown) as u8 as f32, CHEVRON.0, CHEVRON.1);
        let hop = self.spring_with(sid ^ 8, shover as u8 as f32, 520.0, 0.35);
        let size = 22.0 * (1.0 + 0.12 * hop - 0.12 * spress);
        if dropdown {
            self.cv.icon_chevron_turn(side.cx(), side.cy(), size, with_alpha(p.on_secondary_container, sa), list_t);
        } else {
            self.cv.icon_plus(side.cx(), side.cy(), size, with_alpha(p.on_secondary_container, sa));
        }
        if sclicked {
            if dropdown {
                self.ui.tray_list = !self.ui.tray_list;
            } else {
                self.out.menu = Some(MenuCmd::Open);
            }
        }
        if connected || !dropdown {
            self.ui.tray_list = false;
        }
        self.ui.tray_side = side;
    }

    /// The list of paired phones that drops from the split button (and "pair a new one").
    fn tray_list(&mut self, below: Rect) {
        let p = self.pal;
        let s = self.s;
        let open = self.ui.tray_list;
        let t = self.anim_with(id("tray-list-t"), open as u8 as f32, 260.0);
        if t < 0.01 {
            return;
        }
        let phones: Vec<(String, String)> = self.snap.phones.iter().take(4).cloned().collect();
        let rows = phones.len() + 1;
        let panel = Rect::new(below.x, below.y, below.w, rows as f32 * 44.0 + 8.0);
        let keep = self.cv.alpha();
        self.cv.set_alpha(keep * t.clamp(0.0, 1.0));
        self.cv.set_offset(0.0, -(1.0 - t) * 8.0);
        if !open {
            self.modal = true;
        }
        for k in 1..=6 {
            let k = k as f32;
            self.cv.fill_ring(Rect::new(panel.x - k, panel.y - k + 3.0, panel.w + 2.0 * k, panel.h + 2.0 * k), 22.0 + k, panel, 22.0, [0, 0, 0, if p.dark { 8 } else { 4 }]);
        }
        self.cv.fill_rrect(panel, 22.0, p.card_high);
        self.cv.stroke_rrect(panel, 22.0, 1.0, with_alpha(p.outline, 90));
        for (i, (pid, name)) in phones.iter().enumerate() {
            let row = Rect::new(panel.x + 4.0, panel.y + 4.0 + i as f32 * 44.0, panel.w - 8.0, 44.0);
            let near = self.snap.nearby.contains(pid);
            let (hover, clicked) = self.click_area(id(&format!("tray-phone{i}")), row, near);
            let glow = self.anim(id(&format!("tray-phone{i}")) ^ 4, hover as u8 as f32);
            self.overlay(row, 18.0, (16.0 * glow) as u8);
            let a = self.dim(near);
            let dot = Rect::new(row.x + 8.0, row.cy() - 14.0, 28.0, 28.0);
            self.cv.fill_rrect(dot, 14.0, with_alpha(if near { p.primary } else { p.secondary_container }, a));
            self.cv.icon_phone_small(dot.cx(), dot.cy(), 18.0, with_alpha(if near { p.on_primary } else { p.on_secondary_container }, a));
            let shown = self.cv.fit(name, row.w - 52.0 - 8.0, 14.0, Weight::Regular);
            self.text(&shown, row.x + 48.0, row.cy(), 14.0, Weight::Regular, with_alpha(p.on_surface, a), Align::Left);
            if clicked {
                self.out.actions.push(Action::Connect(pid.clone()));
                self.ui.tray_list = false;
            }
        }
        let row = Rect::new(panel.x + 4.0, panel.y + 4.0 + phones.len() as f32 * 44.0, panel.w - 8.0, 44.0);
        let (hover, clicked) = self.click_area(id("tray-pair-new"), row, true);
        let glow = self.anim(id("tray-pair-new") ^ 4, hover as u8 as f32);
        self.overlay(row, 18.0, (16.0 * glow) as u8);
        self.cv.icon_plus(row.x + 22.0, row.cy(), 20.0, p.primary);
        self.text(s.tray_pair_new, row.x + 48.0, row.cy(), 14.0, Weight::Regular, p.primary, Align::Left);
        if clicked {
            self.out.menu = Some(MenuCmd::Open);
        }
        self.cv.set_offset(0.0, 0.0);
        self.cv.set_alpha(keep);
        // A click anywhere else closes it.
        let (mx, my) = self.input.mouse;
        if open && self.input.pressed && !panel.contains(mx, my) && !self.ui.tray_side.contains(mx, my) {
            self.ui.tray_list = false;
        }
    }

    fn menu_run(&mut self) {
        let p = self.pal;
        let s = self.s;
        let card = Rect::new(MENU_SHADOW, MENU_SHADOW, MENU_W, MENU_H);
        // The shadow and the card never change (twelve big soft rectangles): they are drawn once
        // per color and copied back on every frame, so the menu answers quickly.
        let size = (self.cv.width(), self.cv.height());
        let kept = match &self.ui.menu_bg {
            Some((img, at, pal)) if *at == size && *pal == p && !self.cv.is_dry() => self.cv.paste_below(img, 0),
            _ => false,
        };
        if !kept {
            self.cv.clear([0, 0, 0, 0]);
            // Shadow, then the card itself.
            for k in 1..=MENU_SHADOW as i32 {
                let k = k as f32;
                let g = Rect::new(card.x - k, card.y - k + 4.0, card.w + 2.0 * k, card.h + 2.0 * k);
                self.cv.fill_rrect(g, 26.0 + k, [0, 0, 0, if p.dark { 3 } else { 2 }]);
            }
            self.cv.fill_rrect(card, 26.0, p.card_high);
            self.cv.stroke_rrect(card, 26.0, 1.0, with_alpha(p.outline, 80));
            if !self.cv.is_dry() && self.cv.alpha() >= 1.0 {
                self.ui.menu_bg = self.cv.snapshot_below(0).map(|img| (img, size, p));
            }
        }

        let phone = self.snap.phone.clone();
        let connected = phone.is_some();
        // The mute button answers at once; the phone's own report catches up a moment later.
        let mute_hold = id("tray-mute-hold");
        let muted = self.held(mute_hold, phone.as_ref().map(|ph| ph.muted).unwrap_or(false) as u8 as f32) > 0.5;
        let x = card.x + 8.0;
        let w = card.w - 16.0;
        let mut y = card.y + 8.0;

        // Who is connected.
        let avatar = Rect::new(x + 8.0, y + 12.0, 40.0, 40.0);
        self.cv.fill_rrect(avatar, 20.0, if connected { p.primary } else { p.secondary_container });
        self.cv.icon_phone_small(avatar.cx(), avatar.cy(), 26.0, if connected { p.on_primary } else { p.on_secondary_container });
        let (title, sub) = if connected {
            (self.snap.phone_name.clone(), format!("{} · {} ms", s.connected, self.snap.stats.delay_ms))
        } else {
            (s.waiting.to_string(), self.snap.pc_name.clone())
        };
        // The disconnect button, in the corner, grows in when a phone is connected.
        let bye_t = self.anim_with(id("tray-bye-t"), connected as u8 as f32, 500.0);
        let room = 52.0 * bye_t;
        let title = self.cv.fit(&title, w - 76.0 - room, 15.0, Weight::Semi);
        let sub = self.cv.fit(&sub, w - 76.0 - room, 12.0, Weight::Regular);
        if bye_t > 0.01 {
            let bye = Rect::new(x + w - 48.0, y + 12.0, 40.0, 40.0);
            let bid = id("tray-bye");
            let (bhover, bclicked) = self.click_area(bid, bye, connected);
            let bt = self.anim(bid ^ 2, bhover as u8 as f32);
            let bpress = self.anim(bid ^ 1, (bhover && self.pressed(bid)) as u8 as f32);
            let hop = self.spring_with(bid ^ 8, bhover as u8 as f32, 520.0, 0.35);
            let sc = (0.6 + 0.4 * bye_t.min(1.0)) * (1.0 - 0.1 * bpress);
            let keep = self.cv.alpha();
            self.cv.set_alpha(keep * bye_t.clamp(0.0, 1.0));
            let rad = 20.0 * sc - 8.0 * bpress;
            let box_ = Rect::new(bye.cx() - 20.0 * sc, bye.cy() - 20.0 * sc, 40.0 * sc, 40.0 * sc);
            self.cv.fill_rrect(box_, rad, lerp(p.secondary_container, p.error_container, bt));
            self.cv.icon_power(bye.cx(), bye.cy(), 22.0 * sc * (1.0 + 0.1 * hop), lerp(p.on_secondary_container, p.on_error_container, bt));
            self.cv.set_alpha(keep);
            if bclicked {
                self.out.actions.push(Action::Disconnect);
            }
        }
        self.text(&title, x + 60.0, y + 24.0, 15.0, Weight::Semi, p.on_surface, Align::Left);
        self.text(&sub, x + 60.0, y + 43.0, 12.0, Weight::Regular, p.on_surface_variant, Align::Left);
        y += 64.0 + 4.0;

        // The main row (connect or mute) and the part beside it (list, "+" or disconnect).
        let row = Rect::new(x, y, w, 52.0);
        let list_below = Rect::new(x, y + 52.0 + 6.0, w, 0.0);
        self.tray_action_row(row, muted, mute_hold);
        y += 52.0 + 8.0;
        // While the list of phones is open, the rest of the menu waits.
        let list_open = self.ui.tray_list;
        self.modal = list_open;

        // Quick switches.
        let monitor_on = self.snap.monitor.enabled;
        let noise_on = phone.as_ref().map(|ph| ph.noise).unwrap_or(false);
        let rows: [(&str, &str, bool, bool, u8); 2] = [
            ("tray-listen", s.listen, monitor_on, true, 0),
            ("tray-noise", s.noise_short, noise_on, connected, 1),
        ];
        for (name, label, on, enabled, kind) in rows {
            let row = Rect::new(x, y, w, 44.0);
            let a = self.dim(enabled);
            let glow = self.anim(id(name) ^ 4, (enabled && self.hover(row)) as u8 as f32);
            self.overlay(row, 16.0, (14.0 * glow) as u8);
            let icon_color = with_alpha(p.on_surface_variant, a);
            if kind == 0 {
                self.cv.icon_speaker(row.x + 24.0, row.cy(), 22.0, icon_color);
            } else {
                self.cv.icon_wave(row.x + 24.0, row.cy(), 22.0, icon_color);
            }
            let inner = Rect::new(row.x + 48.0, row.y, row.w - 48.0 - 12.0, row.h);
            if let Some(v) = self.switch_row(name, inner, label, on, enabled) {
                self.out.actions.push(if kind == 0 { Action::Monitor(v) } else { Action::Noise(v) });
            }
            y += 44.0;
        }
        y += 4.0;
        self.cv.fill_rrect(Rect::new(x + 12.0, y, w - 24.0, 1.0), 0.5, with_alpha(p.outline, 70));
        y += 4.0;

        // Open, preferences, quit.
        let items: [(&str, &str, MenuCmd); 3] = [
            ("tray-open", s.tray_open, MenuCmd::Open),
            ("tray-prefs", s.prefs, MenuCmd::Preferences),
            ("tray-quit", s.tray_quit, MenuCmd::Quit),
        ];
        for (k, (name, label, cmd)) in items.into_iter().enumerate() {
            let row = Rect::new(x, y, w, 44.0);
            let (hover, clicked) = self.click_area(id(name), row, true);
            let glow = self.anim(id(name) ^ 4, hover as u8 as f32);
            let press = self.anim(id(name) ^ 5, (hover && self.pressed(id(name))) as u8 as f32);
            self.overlay(row, 16.0 - 6.0 * press, (14.0 * glow + 10.0 * press) as u8);
            let c = p.on_surface_variant;
            match k {
                0 => self.cv.icon_window_max(row.x + 24.0, row.cy(), 20.0, c, false),
                1 => self.cv.icon_tune(row.x + 24.0, row.cy(), 22.0, c),
                _ => self.cv.icon_window_close(row.x + 24.0, row.cy(), 22.0, c, 0.0),
            }
            self.text(label, row.x + 48.0, row.cy(), 14.0, Weight::Regular, p.on_surface, Align::Left);
            if clicked {
                self.out.menu = Some(cmd);
            }
            y += 44.0;
        }
        self.modal = false;
        self.tray_list(list_below);
        debug_assert!((y + 8.0 - card.y - MENU_H).abs() < 0.5, "menu height {}", y + 8.0 - card.y);

        // Switches (mute, listen, noise) leave the menu open so several can be changed; only
        // Open, Preferences, Quit and Escape close it.
        if self.out.menu.is_some() || self.input.escape {
            self.out.close_menu = true;
        }
    }
}

/// Side of the round window buttons and the space between them.
const WIN_BTN: f32 = 34.0;
const WIN_GAP: f32 = 6.0;
