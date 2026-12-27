//! The installer's window: what it says and how it looks (the same drawing as the app, in its
//! Material colors). The part that touches Windows (copying files, shortcuts, the registry) is in
//! `setup_os`; this module has no system calls, so it is tested like the rest of the drawing.
//!
//! One program does it all: `MaterialMic-Setup.exe` installs, updates and (copied to the install
//! folder as `Uninstall.exe`) removes the receiver. The receiver itself is appended to the setup
//! file (see [`split_payload`]).

use crate::cable::Outcome;
use crate::gfx::{with_alpha, Align, Canvas, Color, Rect, Weight};
use crate::theme::Palette;

/// Logical size of the area the card lives in: the biggest the card can be. The card itself is
/// smaller or bigger from page to page and sits in the middle of this area.
pub const SIZE: (f32, f32) = (620.0, 580.0);

/// The window is this much bigger than the card area on every side: room for the shadow and for
/// confetti that flies out of the card.
pub const MARGIN: f32 = 110.0;

/// The middle of the logo on the card.
const LOGO_AT: (f32, f32) = (112.0, 124.0);

/// The words at the end of a setup file that has the receiver appended to it.
const MAGIC: &[u8; 8] = b"MMSETUP2";

/// Appends `payload` (squeezed) to `setup`: `setup | squeezed payload | length of that (8 bytes) | MAGIC`.
/// The receiver is mostly code and a neural network, which shrink to about half.
pub fn join_payload(setup: &[u8], payload: &[u8]) -> Vec<u8> {
    let squeezed = miniz_oxide::deflate::compress_to_vec(payload, 9);
    let mut out = Vec::with_capacity(setup.len() + squeezed.len() + 16);
    out.extend_from_slice(setup);
    out.extend_from_slice(&squeezed);
    out.extend_from_slice(&(squeezed.len() as u64).to_le_bytes());
    out.extend_from_slice(MAGIC);
    out
}

/// Splits a setup file into the program and the receiver appended to it, unsqueezed (None if
/// nothing is appended, or it does not come out right).
pub fn split_payload(file: &[u8]) -> Option<(&[u8], Vec<u8>)> {
    let n = file.len();
    if n < 16 || &file[n - 8..] != MAGIC {
        return None;
    }
    let len = u64::from_le_bytes(file[n - 16..n - 8].try_into().ok()?) as usize;
    let end = n - 16;
    if len == 0 || len > end {
        return None;
    }
    let payload = miniz_oxide::inflate::decompress_to_vec(&file[end - len..end]).ok()?;
    Some((&file[..end - len], payload))
}

/// How the version being installed compares with what is on the PC.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// Nothing is installed.
    Install,
    /// An older version is installed (its number).
    Update(String),
    /// This very version is installed.
    Reinstall,
    /// A newer version is installed (its number).
    Downgrade(String),
    /// The program was started as the uninstaller.
    Uninstall,
}

/// Compares versions: dotted numbers ("0.0.9" < "0.0.10"), and a pre-release suffix ("0.1.0-rc7") is older than the
/// same number without one ("0.1.0-rc7" < "0.1.0"), with "-rc7" before "-rc10".
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let split = |v: &str| -> (Vec<u64>, String) {
        let v = v.trim().trim_start_matches('v');
        let (nums, pre) = v.split_once('-').unwrap_or((v, ""));
        (nums.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect(), pre.to_string())
    };
    let ((na, pa), (nb, pb)) = (split(a), split(b));
    for i in 0..na.len().max(nb.len()) {
        let (x, y) = (na.get(i).copied().unwrap_or(0), nb.get(i).copied().unwrap_or(0));
        if x != y {
            return x.cmp(&y);
        }
    }
    // The same number: one that is a pre-release comes first; two pre-releases by name, then by their number.
    match (pa.is_empty(), pb.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            let tail = |p: &str| -> (String, u64) {
                let digits = p.len() - p.trim_end_matches(|c: char| c.is_ascii_digit()).len();
                let (name, n) = p.split_at(p.len() - digits);
                (name.to_string(), n.parse().unwrap_or(0))
            };
            tail(&pa).cmp(&tail(&pb))
        }
    }
}

/// A file of the Inno Setup installer that older versions used ("unins000.exe", "unins000.dat"). Our own
/// "Uninstall.exe" also starts with "unins", so it must not be taken for one.
pub fn is_old_installer_file(name: &str) -> bool {
    let n = name.to_lowercase();
    n.len() > 8 && n.starts_with("unins") && n.as_bytes()[5..8].iter().all(|b| b.is_ascii_digit()) && (n.ends_with(".exe") || n.ends_with(".dat") || n.ends_with(".msg"))
}

/// What is installed, said as the window needs it.
pub fn kind_for(installed: Option<&str>, this: &str) -> Kind {
    match installed {
        None => Kind::Install,
        Some(old) => match compare_versions(old, this) {
            std::cmp::Ordering::Less => Kind::Update(old.to_string()),
            std::cmp::Ordering::Equal => Kind::Reinstall,
            std::cmp::Ordering::Greater => Kind::Downgrade(old.to_string()),
        },
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Lang {
    Pt,
    En,
}

impl Lang {
    /// From a locale name such as "pt-BR" or "en-US".
    pub fn from_locale(name: &str) -> Lang {
        if name.to_lowercase().starts_with("pt") {
            Lang::Pt
        } else {
            Lang::En
        }
    }
}

/// What the worker is doing now (the window says it in words).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Step {
    Closing,
    Copying,
    Shortcuts,
    Registering,
    Cable,
    /// The VB-CABLE install (which runs next to the others) has ended.
    CableDone,
    Removing,
}

/// A big soft shape behind the logo of the left panel: where it is (in the panel, in points), how big,
/// how many lobes, how deep, how much of the accent it has (0 to 1) and how fast it turns (radians a second).
#[derive(Clone, Copy, Debug)]
pub struct Giant {
    pub at: (f32, f32),
    pub radius: f32,
    pub lobes: u32,
    pub depth: f32,
    pub tone: f32,
    pub speed: f32,
    /// `at.1` is measured from the bottom of the panel instead of the top.
    pub from_bottom: bool,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Page {
    Welcome,
    Working,
    Done,
    Failed(String),
}

/// What the window asks the program to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cmd {
    None,
    /// Begin installing (or removing).
    Start,
    /// Close the window without doing anything.
    Close,
    /// The work is done and the person pressed the last button.
    Finish,
    /// Go back to the first page after a failure.
    Retry,
    /// Ask the person for the install folder.
    PickFolder,
    /// Restart the PC (VB-CABLE needs it) and close the window.
    Restart,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Id {
    Logo,
    Close,
    Primary,
    Secondary,
    Cable,
    Launch,
    Wipe,
    /// The three shapes in the side panel.
    S0,
    S1,
    S2,
    /// "Change" next to the install folder.
    Folder,
    Desktop,
    Autostart,
    AutoUpdate,
    Strong,
}

#[derive(Default, Clone, Copy)]
pub struct Frame {
    /// Another picture is needed soon (something is moving).
    pub animating: bool,
    /// The pointer is over something that can be pressed.
    pub hand: bool,
    /// Something happens now and then (the shapes turn): a slow clock is enough while at rest.
    pub tick: bool,
}

pub struct Setup {
    pub lang: Lang,
    pub kind: Kind,
    /// The version this program installs.
    pub version: String,
    pub page: Page,
    /// The VB-CABLE box is shown (it is not installed yet).
    pub cable_offer: bool,
    pub cable: bool,
    pub launch: bool,
    /// Uninstall: also remove the settings and the paired phones.
    pub wipe: bool,
    /// 0 to 1, as reported by the worker.
    pub progress: f32,
    pub step: Option<Step>,
    /// How the VB-CABLE install went (said on the last page).
    pub cable_result: crate::cable::Outcome,
    /// Where the app is (or will be) installed, as shown to the person.
    pub dir: String,
    /// A shortcut on the desktop / "Start with Windows" (offered on a first install only).
    pub desktop: bool,
    pub autostart: bool,
    /// Keep the app up to date by itself (offered on a first install only).
    pub auto_update: bool,
    /// Use the receiver with strong isolation (downloaded while installing, about 25 MB).
    pub strong: bool,
    /// The strong receiver is what is installed now (an update then replaces it with the new strong one).
    pub strong_installed: bool,
    /// It was asked for, but could not be downloaded: the light one was kept.
    pub strong_failed: bool,
    /// The receiver is running now (an update then offers to open it again afterwards).
    pub was_running: bool,
    /// The control the keyboard is on, and whether to show it (only after Tab).
    focus: Option<Id>,
    kbd: bool,
    /// The Start menu shortcut is already there (so it is updated, not added).
    pub shortcut_exists: bool,
    /// The furthest step reached so far (never goes back, even if the worker repeats one).
    reached: usize,
    /// The VB-CABLE install, which runs next to the other steps, has ended.
    pub cable_done: bool,
    /// Big shapes behind the logo, turning slowly.
    #[doc(hidden)]
    pub giants: Vec<Giant>,
    shown: f32,
    clock: f32,
    hits: Vec<(Id, Rect)>,
    hover: Option<Id>,
    pressed: Option<Id>,
    was_down: bool,
    /// Eased 0..1 values: hover of each control, and the switches.
    glow: std::collections::HashMap<Id, f32>,
    /// Springs (position, speed) by name: the switches, the buttons, the logo.
    springs: std::collections::HashMap<u32, (f32, f32)>,
    /// Seconds since the page changed (the things on it come in one after the other).
    page_t: f32,
    last_page: u8,
    confetti: Vec<Piece>,
    /// The confetti is drawn by the caller in a layer of its own (see [`Setup::confetti_picture`]), so it
    /// can fly out of the window; the card then does not draw it.
    pub external_confetti: bool,
    /// How many quarter turns the logo was asked to make (a click on it).
    logo_turns: f32,
    /// Where the pointer was last (on the card).
    pos: (f32, f32),
    /// The pointer is over the window (so the shapes may follow it).
    inside: bool,
    /// The card's size now (it eases to `want`, which each page sets), and where its top left is.
    card: (f32, f32),
    want: (f32, f32),
    origin: (f32, f32),
    /// The three shapes' resting places and sizes (x, y, radius) on the card.
    shape_at: [(f32, f32, f32); 3],
    rng: u32,
    /// The three shapes in the panel: quarter turns so far, and when the next one is.
    shape_turns: [f32; 3],
    shape_next: [f32; 3],
}

/// A bit of confetti: a small flower that is thrown up and falls.
#[derive(Clone, Copy)]
struct Piece {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    angle: f32,
    spin: f32,
    lobes: u32,
    size: f32,
    tone: usize,
    life: f32,
}

impl Setup {
    pub fn new(lang: Lang, kind: Kind, version: &str, cable_offer: bool) -> Setup {
        Setup {
            lang,
            kind,
            version: version.to_string(),
            page: Page::Welcome,
            cable_offer,
            cable: cable_offer,
            launch: true,
            wipe: false,
            progress: 0.0,
            step: None,
            cable_result: crate::cable::Outcome::None,
            dir: String::new(),
            desktop: false,
            autostart: false,
            auto_update: true,
            strong: false,
            strong_installed: false,
            strong_failed: false,
            was_running: false,
            focus: None,
            kbd: false,
            shortcut_exists: false,
            reached: 0,
            cable_done: false,
            // One from the top right corner and a stronger, smaller one from the bottom left; both turn
            // very slowly (a turn in one to two minutes) and are cut by the panel's rounded corners.
            giants: vec![
                Giant { at: (200.0, 10.0), radius: 230.0, lobes: 5, depth: 0.16, tone: 0.14, speed: -0.06, from_bottom: false },
                Giant { at: (55.0, 86.0), radius: 150.0, lobes: 7, depth: 0.14, tone: 0.36, speed: 0.08, from_bottom: true },
            ],
            shown: 0.0,
            clock: 0.0,
            hits: Vec::new(),
            hover: None,
            pressed: None,
            was_down: false,
            glow: Default::default(),
            springs: Default::default(),
            page_t: 0.0,
            last_page: 255,
            confetti: Vec::new(),
            external_confetti: false,
            logo_turns: 0.0,
            pos: (0.0, 0.0),
            inside: false,
            card: (600.0, 400.0),
            want: (600.0, 400.0),
            origin: (10.0, 25.0),
            shape_at: [(0.0, 0.0, 1.0); 3],
            rng: 0x9E37_79B9,
            shape_turns: [0.0; 3],
            shape_next: [0.9, 1.7, 2.6],
        }
    }

    fn removing(&self) -> bool {
        self.kind == Kind::Uninstall
    }

    /// The app is already installed (an update, a reinstall or an older version).
    fn existing(&self) -> bool {
        matches!(self.kind, Kind::Update(_) | Kind::Reinstall | Kind::Downgrade(_))
    }

    // ----- words -------------------------------------------------------------------------------

    fn t(&self, pt: &'static str, en: &'static str) -> &'static str {
        match self.lang {
            Lang::Pt => pt,
            Lang::En => en,
        }
    }

    fn title(&self) -> String {
        match (&self.page, &self.kind) {
            (Page::Failed(_), _) => self.t("Não foi possível concluir", "Could not finish").into(),
            (Page::Working, Kind::Uninstall) => self.t("Desinstalando…", "Uninstalling…").into(),
            (Page::Working, Kind::Update(_)) => self.t("Atualizando…", "Updating…").into(),
            (Page::Working, _) => self.t("Instalando…", "Installing…").into(),
            (Page::Done, Kind::Uninstall) => self.t("Até logo!", "See you around!").into(),
            (Page::Done, _) => self.t("Pronto!", "All set!").into(),
            (_, Kind::Install) => self.t("Instalar o Material Mic", "Install Material Mic").into(),
            (_, Kind::Update(_)) => self.t("Atualizar o Material Mic", "Update Material Mic").into(),
            (_, Kind::Reinstall) => self.t("O Material Mic já está instalado", "Material Mic is already installed").into(),
            (_, Kind::Downgrade(_)) => self.t("Existe uma versão mais nova", "A newer version is installed").into(),
            (_, Kind::Uninstall) => self.t("Desinstalar o Material Mic", "Uninstall Material Mic").into(),
        }
    }

    fn subtitle(&self) -> String {
        let v = &self.version;
        match (&self.page, &self.kind) {
            (Page::Welcome, Kind::Update(old)) => format!("{old}  →  {v}"),
            (Page::Welcome, Kind::Downgrade(old)) => match self.lang {
                Lang::Pt => format!("Instalada: {old} · Esta: {v}"),
                Lang::En => format!("Installed: {old} · This one: {v}"),
            },
            (Page::Welcome, Kind::Reinstall) => match self.lang {
                Lang::Pt => format!("Versão {v} · reinstalar"),
                Lang::En => format!("Version {v} · reinstall"),
            },
            (Page::Done, Kind::Install) => self.t("O Material Mic está instalado. Seu celular já pode virar microfone.", "Material Mic is installed. Your phone can be a microphone now.").into(),
            (Page::Done, Kind::Uninstall) => self.t("O Material Mic foi removido.", "Material Mic was removed.").into(),
            (Page::Done, _) => match self.lang {
                Lang::Pt => format!("O Material Mic está na versão {v}."),
                Lang::En => format!("Material Mic is now version {v}."),
            },
            (Page::Failed(why), _) => why.clone(),
            (Page::Working, _) => match self.step {
                Some(Step::Closing) => self.t("Pedindo licença ao app, se estiver aberto", "Asking the app to step aside, if it is open").into(),
                Some(Step::Copying) if self.strong => self.t("Baixando o modelo forte e arrumando os arquivos", "Downloading the strong model and putting the files in place").into(),
                Some(Step::Copying) if self.existing() => self.t("Trocando os arquivos pelos novos", "Swapping in the new files").into(),
                Some(Step::Copying) => self.t("Arrumando os arquivos no lugar", "Putting the files in place").into(),
                Some(Step::Shortcuts) if self.shortcut_exists => self.t("Atualizando o atalho do Menu Iniciar", "Updating the Start menu shortcut").into(),
                Some(Step::Shortcuts) => self.t("Criando o atalho no Menu Iniciar", "Creating the Start menu shortcut").into(),
                Some(Step::Registering) if self.cable && !self.cable_done && self.progress >= 0.9 => {
                    self.t("Só falta o VB-CABLE terminar", "Only VB-CABLE is left to finish").into()
                }
                Some(Step::Registering) => self.t("Avisando o Windows", "Letting Windows know").into(),
                Some(Step::CableDone) => self.t("Avisando o Windows", "Letting Windows know").into(),
                Some(Step::Cable) => self.t("Preparando o cabo virtual", "Getting the virtual cable ready").into(),
                Some(Step::Removing) => self.t("Recolhendo tudo", "Tidying everything up").into(),
                None => self.t("Começando…", "Getting started…").into(),
            },
            _ => match self.lang {
                Lang::Pt => format!("Versão {v}"),
                Lang::En => format!("Version {v}"),
            },
        }
    }

    #[doc(hidden)]
    pub fn subtitle_for_test(&self) -> String {
        self.subtitle()
    }

    fn description(&self) -> String {
        match (&self.page, &self.kind) {
            (Page::Welcome, Kind::Install) => self
                .t(
                    "O celular vira um microfone sem fio para o PC. A instalação é só para você e não pede administrador.",
                    "The phone becomes a wireless microphone for the PC. It installs for you only and needs no administrator.",
                )
                .into(),
            (Page::Welcome, Kind::Update(_)) => self
                .t(
                    "Configurações e celulares pareados continuam.",
                    "Settings and paired phones stay as they are.",
                )
                .into(),
            (Page::Welcome, Kind::Reinstall) => self
                .t("Os arquivos serão copiados de novo. As configurações continuam.", "The files will be copied again. Settings stay.")
                .into(),
            (Page::Welcome, Kind::Downgrade(_)) => self
                .t("Instalar esta versão troca a mais nova por uma anterior.", "Installing this one replaces the newer version with an older one.")
                .into(),
            (Page::Welcome, Kind::Uninstall) => {
                self.t("O app e os atalhos serão removidos deste PC.", "The app and its shortcuts will be removed from this PC.").into()
            }
            (Page::Done, _) if !self.removing() && self.cable_result == Outcome::Ready => self
                .t(
                    "VB-CABLE instalado: o microfone padrão do Windows agora é o cabo, e a saída de áudio continua a de antes.",
                    "VB-CABLE is installed: the default microphone of Windows is the cable now, and the audio output stays the one it was.",
                )
                .into(),
            (Page::Done, _) if !self.removing() && self.cable_result == Outcome::Restart => self
                .t(
                    "Reinicie o PC para o VB-CABLE aparecer. Depois disso o Material Mic abre sozinho e termina de configurar o microfone.",
                    "Restart the PC for VB-CABLE to show up. After that Material Mic opens by itself and finishes setting up the microphone.",
                )
                .into(),
            (Page::Done, _) if !self.removing() && self.strong_failed => self
                .t(
                    "Não deu para baixar a remoção de ruído mais forte agora, então ficou a versão leve. Instale de novo depois para tentar outra vez.",
                    "The stronger noise removal could not be downloaded now, so the light version was kept. Run the installer again later to retry.",
                )
                .into(),
            (Page::Done, _) if !self.removing() && self.cable_result == Outcome::Failed => self
                .t(
                    "Não foi possível instalar o VB-CABLE agora. Dá para tentar de novo pelo app.",
                    "VB-CABLE could not be installed now. It can be tried again from the app.",
                )
                .into(),
            (Page::Failed(_), _) => self
                .t(
                    "Feche o Material Mic, se estiver aberto, e tente de novo. Se continuar, reinicie o PC.",
                    "Close Material Mic if it is open and try again. If it keeps happening, restart the PC.",
                )
                .into(),
            _ => String::new(),
        }
    }

    fn primary_label(&self) -> &'static str {
        match (&self.page, &self.kind) {
            (Page::Done, _) => self.t("Concluir", "Finish"),
            (Page::Failed(_), _) => self.t("Tentar de novo", "Try again"),
            (_, Kind::Install) => self.t("Instalar", "Install"),
            (_, Kind::Update(_)) => self.t("Atualizar", "Update"),
            (_, Kind::Reinstall) => self.t("Reinstalar", "Reinstall"),
            (_, Kind::Downgrade(_)) => self.t("Instalar mesmo assim", "Install anyway"),
            (_, Kind::Uninstall) => self.t("Desinstalar", "Uninstall"),
        }
    }

    // ----- state from the worker ---------------------------------------------------------------

    pub fn working(&mut self) {
        self.page = Page::Working;
        self.progress = 0.0;
        self.shown = 0.0;
        self.step = None;
        self.reached = 0;
        self.cable_done = false;
    }

    pub fn done(&mut self) {
        self.progress = 1.0;
        self.page = Page::Done;
    }

    pub fn failed(&mut self, why: &str) {
        self.page = Page::Failed(why.to_string());
    }

    /// The window can be closed at any moment but while the files are being changed.
    pub fn can_close(&self) -> bool {
        self.page != Page::Working
    }

    // ----- pointer -----------------------------------------------------------------------------

    /// A point in the card area as a point on the card.
    fn on_card(&self, p: (f32, f32)) -> (f32, f32) {
        (p.0 - self.origin.0, p.1 - self.origin.1)
    }

    /// Where the card is in the card area.
    pub fn card_rect(&self) -> Rect {
        Rect::new(self.origin.0, self.origin.1, self.card.0, self.card.1)
    }

    fn id_at(&self, p: (f32, f32)) -> Option<Id> {
        self.hits.iter().rev().find(|(_, r)| r.contains(p.0, p.1)).map(|(id, _)| *id)
    }

    /// Where the title bar is (for dragging the window): the top, but not over a control.
    pub fn is_caption(&self, p: (f32, f32)) -> bool {
        let p = self.on_card(p);
        p.0 >= 0.0 && p.0 <= self.card.0 && p.1 >= 0.0 && p.1 < 60.0 && self.id_at(p).is_none()
    }

    /// The pointer moved or a button changed. Returns what to do when something was pressed.
    pub fn pointer(&mut self, p: (f32, f32), down: bool) -> Cmd {
        let p = self.on_card(p);
        self.pos = p;
        self.inside = true;
        self.hover = self.id_at(p);
        let mut cmd = Cmd::None;
        if down && !self.was_down {
            self.kbd = false;
            self.pressed = self.hover;
        } else if !down && self.was_down {
            if self.pressed.is_some() && self.pressed == self.hover {
                cmd = self.activate(self.pressed.unwrap());
            }
            self.pressed = None;
        }
        self.was_down = down;
        cmd
    }

    /// The pointer left the window.
    pub fn leave(&mut self) {
        self.hover = None;
        self.inside = false;
    }

    /// Enter: the main button.
    pub fn enter(&mut self) -> Cmd {
        match (self.kbd, self.focus) {
            (true, Some(id)) if id != Id::Primary => self.activate(id),
            _ => self.activate(Id::Primary),
        }
    }

    /// Space: presses what the keyboard is on (a switch, a button).
    pub fn space(&mut self) -> Cmd {
        match (self.kbd, self.focus) {
            (true, Some(id)) => self.activate(id),
            _ => Cmd::None,
        }
    }

    /// What Tab goes through, in the order it reads on the page.
    fn focus_order(&self) -> Vec<Id> {
        [Id::Folder, Id::Cable, Id::Strong, Id::Launch, Id::Desktop, Id::Autostart, Id::AutoUpdate, Id::Wipe, Id::Secondary, Id::Primary]
            .into_iter()
            .filter(|id| self.hits.iter().any(|(i, _)| i == id))
            .collect()
    }

    /// Tab (or Shift+Tab): the keyboard goes to the next control, and a ring shows where it is.
    pub fn tab(&mut self, back: bool) {
        let order = self.focus_order();
        if order.is_empty() {
            return;
        }
        self.kbd = true;
        let n = order.len();
        let at = self.focus.and_then(|f| order.iter().position(|i| *i == f));
        let next = match (at, back) {
            (None, false) => 0,
            (None, true) => n - 1,
            (Some(p), false) => (p + 1) % n,
            (Some(p), true) => (p + n - 1) % n,
        };
        self.focus = Some(order[next]);
    }

    /// The person picked a folder: the program goes in a folder called "Material Mic" inside it.
    pub fn set_dir(&mut self, picked: &str) {
        let trimmed = picked.trim_end_matches(['\\', '/']);
        let last = trimmed.rsplit(['\\', '/']).next().unwrap_or("");
        self.dir = if last.eq_ignore_ascii_case("Material Mic") { trimmed.to_string() } else { format!("{trimmed}\\Material Mic") };
    }

    /// Escape: close, if that can be done now.
    pub fn escape(&mut self) -> Cmd {
        self.close_cmd()
    }

    /// What closing the window means now: nothing while the work goes on, and on the last page the
    /// same as "Finish" (so the choice to open the app is kept however the window is closed).
    pub fn close_cmd(&self) -> Cmd {
        if self.page == Page::Done {
            Cmd::Finish
        } else if self.can_close() {
            Cmd::Close
        } else {
            Cmd::None
        }
    }

    fn activate(&mut self, id: Id) -> Cmd {
        match id {
            Id::Secondary if self.restart_offered() => Cmd::Restart,
            Id::Close | Id::Secondary => self.close_cmd(),
            Id::Primary => match self.page {
                Page::Welcome => Cmd::Start,
                Page::Done => Cmd::Finish,
                Page::Failed(_) => Cmd::Retry,
                Page::Working => Cmd::None,
            },
            Id::Logo => {
                // The logo is pushed away from where it was clicked, bounces back, and turns the
                // way the click leans; the confetti comes out of the spot that was clicked.
                let (dx, dy) = (self.pos.0 - LOGO_AT.0, self.pos.1 - LOGO_AT.1);
                let len = (dx * dx + dy * dy).sqrt().max(1.0);
                let (x, _) = self.springs.get(&1002).copied().unwrap_or((0.0, 0.0));
                let (y, _) = self.springs.get(&1003).copied().unwrap_or((0.0, 0.0));
                self.springs.insert(1002, (x, -dx / len * 300.0));
                self.springs.insert(1003, (y, -dy / len * 300.0));
                self.logo_turns += if dx > 0.0 { -1.0 } else { 1.0 };
                self.burst(12, self.pos, Some(dy.atan2(dx)));
                Cmd::None
            }
            Id::Cable => {
                self.cable = !self.cable;
                Cmd::None
            }
            Id::Launch => {
                self.launch = !self.launch;
                Cmd::None
            }
            Id::Wipe => {
                self.wipe = !self.wipe;
                Cmd::None
            }
            Id::Desktop => {
                self.desktop = !self.desktop;
                Cmd::None
            }
            Id::Autostart => {
                self.autostart = !self.autostart;
                Cmd::None
            }
            Id::AutoUpdate => {
                self.auto_update = !self.auto_update;
                Cmd::None
            }
            Id::Strong => {
                self.strong = !self.strong;
                Cmd::None
            }
            Id::Folder => Cmd::PickFolder,
            Id::S0 | Id::S1 | Id::S2 => {
                // A shape spins a half turn and sheds a few pieces.
                let i = id as usize - Id::S0 as usize;
                self.shape_turns[i] += 2.0;
                let (x, y, _) = self.shape_at[i];
                self.burst(7, (x, y), None);
                Cmd::None
            }
        }
    }

    /// The last page offers to restart the PC now (VB-CABLE needs it to show up).
    fn restart_offered(&self) -> bool {
        self.page == Page::Done && self.cable_result == Outcome::Restart && !self.removing()
    }

    /// Back to the first page (after a failure).
    pub fn retry(&mut self) {
        self.page = Page::Welcome;
        self.progress = 0.0;
        self.shown = 0.0;
    }


    // ----- motion ------------------------------------------------------------------------------

    /// A spring (a bouncy ease): moves the number named `key` toward `target`.
    fn spring(&mut self, key: u32, target: f32, stiffness: f32, ratio: f32, dt: f32, moving: &mut bool) -> f32 {
        let damping = 2.0 * ratio * stiffness.sqrt();
        let (mut x, mut v) = self.springs.get(&key).copied().unwrap_or((target, 0.0));
        if (target - x).abs() < 0.002 && v.abs() < 0.02 {
            x = target;
            v = 0.0;
        } else {
            let steps = (dt * 240.0).ceil().clamp(1.0, 24.0) as u32;
            let h = dt / steps as f32;
            for _ in 0..steps {
                v += (stiffness * (target - x) - damping * v) * h;
                x += v * h;
            }
            *moving = true;
        }
        self.springs.insert(key, (x, v));
        x
    }

    /// Where the springs are now, for the things that are drawn after they moved.
    fn at(&self, key: u32, rest: f32) -> f32 {
        self.springs.get(&key).map(|s| s.0).unwrap_or(rest)
    }

    /// How a thing that comes in `delay` seconds after the page changed looks now: opaque from 0
    /// to 1, and how far below its place it still is.
    fn rise(&self, delay: f32) -> (f32, f32) {
        let t = ((self.page_t - delay) / 0.4).clamp(0.0, 1.0);
        // Ease out with a small overshoot.
        let c1 = 1.4;
        let e = 1.0 + (c1 + 1.0) * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2);
        ((t * 1.6).clamp(0.0, 1.0), (1.0 - e) * 16.0)
    }

    /// Starts drawing a thing that comes in `delay` seconds after the page changed. `base` is where
    /// the caller's canvas was offset (the window's shadow margin): the rise is added to it.
    fn with_rise(&self, cv: &mut Canvas, base: (f32, f32), delay: f32) {
        let (a, dy) = self.rise(delay);
        cv.set_alpha(a);
        cv.set_offset(base.0, base.1 + dy);
    }

    fn rand(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (self.rng % 10_000) as f32 / 10_000.0
    }

    /// Throws `count` pieces from a point: all around if `toward` is None, else in a fan that way.
    fn burst(&mut self, count: usize, from: (f32, f32), toward: Option<f32>) {
        // A small, fixed set of random-looking numbers keeps the drawing the same on every run.
        let mut seed = 0x2545_F491u32.wrapping_add(self.confetti.len() as u32 * 977).wrapping_add((self.clock * 1000.0) as u32);
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % 10_000) as f32 / 10_000.0
        };
        for _ in 0..count {
            let a = match toward {
                Some(t) => t + (next() - 0.5) * 1.8,
                None => -std::f32::consts::FRAC_PI_2 + (next() - 0.5) * 2.4,
            };
            let speed = 160.0 + next() * 260.0;
            self.confetti.push(Piece {
                x: from.0,
                y: from.1,
                vx: a.cos() * speed,
                vy: a.sin() * speed,
                angle: next() * 6.28,
                spin: (next() - 0.5) * 8.0,
                lobes: 3 + (next() * 5.0) as u32,
                size: 5.0 + next() * 7.0,
                tone: (next() * 5.0) as usize,
                life: 0.0,
            });
        }
    }

    // ----- drawing -----------------------------------------------------------------------------

    /// Draws the window for `dt` seconds after the last picture. The card fills the canvas from
    /// (0, 0) to [`SIZE`]; what is outside it (the shadow) is the caller's.
    pub fn frame(&mut self, cv: &mut Canvas, pal: &Palette, dt: f32) -> Frame {
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        self.page_t += dt;
        let kind_of = |p: &Page| match p {
            Page::Welcome => 0u8,
            Page::Working => 1,
            Page::Done => 2,
            Page::Failed(_) => 3,
        };
        let now_page = kind_of(&self.page);
        let mut moving = self.page_t < 0.9;
        if now_page != self.last_page {
            if self.last_page != 255 {
                self.page_t = 0.0;
                moving = true;
                // The logo pops in again, and the finish throws confetti.
                self.springs.insert(1000, (0.6, 0.0));
                if now_page == 2 {
                    self.burst(if self.removing() { 18 } else { 44 }, LOGO_AT, None);
                }
            }
            self.last_page = now_page;
            self.focus = None;
            self.kbd = false;
        }
        let ease = |value: &mut f32, target: f32, rate: f32, moving: &mut bool| {
            let k = 1.0 - (-dt * rate).exp();
            *value += (target - *value) * k;
            if (target - *value).abs() < 0.004 {
                *value = target;
            } else {
                *moving = true;
            }
        };
        // The card eases to the size the page asked for (a little bouncy), and sits in the middle.
        let (want_w, want_h) = self.want;
        let cw_now = self.spring(4000, want_w, 170.0, 0.6, dt, &mut moving).clamp(360.0, SIZE.0);
        let ch_now = self.spring(4001, want_h, 170.0, 0.6, dt, &mut moving).clamp(300.0, SIZE.1);
        self.card = (cw_now, ch_now);
        self.origin = (((SIZE.0 - cw_now) / 2.0).round(), ((SIZE.1 - ch_now) / 2.0).round());
        // An error turns the whole window red (and back, if the person tries again).
        let bad = self.spring(4100, matches!(self.page, Page::Failed(_)) as u8 as f32, 140.0, 0.8, dt, &mut moving).clamp(0.0, 1.0);
        let mood;
        let pal = if bad > 0.002 {
            let on = if pal.dark { [0x60, 0x14, 0x10, 255] } else { [255, 255, 255, 255] };
            let mid = |a: Color, b: Color, t: f32| -> Color {
                let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
                [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), 255]
            };
            let red = Palette {
                primary: pal.error,
                on_primary: on,
                primary_container: pal.error_container,
                on_primary_container: pal.on_error_container,
                secondary_container: pal.error_container,
                on_secondary_container: pal.on_error_container,
                logo: [pal.on_error_container, pal.error, mid(pal.error_container, pal.error, 0.4), pal.error_container],
                ..*pal
            };
            mood = pal.blend(&red, bad);
            &mood
        } else {
            pal
        };
        let target = self.progress;
        ease(&mut self.shown, target, 7.0, &mut moving);
        let ids = [Id::Logo, Id::Close, Id::Primary, Id::Secondary, Id::Cable, Id::Launch, Id::Wipe, Id::S0, Id::S1, Id::S2, Id::Folder, Id::Desktop, Id::Autostart, Id::AutoUpdate, Id::Strong];
        for id in ids {
            let want = if self.hover == Some(id) { 1.0 } else { 0.0 };
            let g = self.glow.entry(id).or_insert(0.0);
            ease(g, want, 16.0, &mut moving);
        }
        // Springs: the logo's size and turn, the switches' knobs, the buttons' squish and shape.
        let logo_scale = self.spring(1000, 1.0, 420.0, 0.42, dt, &mut moving);
        let turns = self.logo_turns;
        let logo_turn = self.spring(1001, turns, 150.0, 0.38, dt, &mut moving);
        let push = (self.spring(1002, 0.0, 170.0, 0.28, dt, &mut moving), self.spring(1003, 0.0, 170.0, 0.28, dt, &mut moving));
        let squeeze = if self.pressed == Some(Id::Logo) && self.hover == Some(Id::Logo) { 0.9 } else { 1.0 };
        let logo_scale = logo_scale * self.spring(1004, squeeze, 500.0, 0.4, dt, &mut moving);
        // The three shapes in the panel turn a quarter, each when its time comes, and lean toward
        // the pointer when it is near; each also grows a little under it.
        let panel_bottom = self.card.1 - 12.0;
        let bases = [(70.0, panel_bottom - 50.0, 46.0), (168.0, panel_bottom - 92.0, 30.0), (174.0, panel_bottom - 38.0, 20.0)];
        let mut shapes = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 3];
        for i in 0..3 {
            if self.clock >= self.shape_next[i] {
                self.shape_turns[i] += 1.0;
                let wait = 1.8 + self.rand() * 2.6;
                self.shape_next[i] = self.clock + wait;
            }
            let t = self.shape_turns[i];
            let angle = self.spring(2000 + i as u32, t, 110.0, 0.45, dt, &mut moving) * std::f32::consts::FRAC_PI_2;
            let (bx, by, br) = bases[i];
            let (dx, dy) = (self.pos.0 - bx, self.pos.1 - by);
            let dist = (dx * dx + dy * dy).sqrt().max(1.0);
            let near = if self.inside { (1.0 - dist / 130.0).clamp(0.0, 1.0) } else { 0.0 };
            let on = if self.hover == Some([Id::S0, Id::S1, Id::S2][i]) { 1.0 } else { 0.0 };
            let ox = self.spring(2100 + 2 * i as u32, dx / dist * near * 14.0, 150.0, 0.5, dt, &mut moving);
            let oy = self.spring(2101 + 2 * i as u32, dy / dist * near * 14.0, 150.0, 0.5, dt, &mut moving);
            let grow = self.spring(2200 + i as u32, 1.0 + 0.12 * near + 0.08 * on, 220.0, 0.5, dt, &mut moving);
            shapes[i] = (bx + ox, by + oy, br * grow, angle);
            self.shape_at[i] = (bx, by, br);
        }
        for (id, on) in [(Id::Cable, self.cable), (Id::Launch, self.launch), (Id::Wipe, self.wipe), (Id::Desktop, self.desktop), (Id::Autostart, self.autostart), (Id::AutoUpdate, self.auto_update), (Id::Strong, self.strong)] {
            let key = id as u32 + 10;
            self.spring(key, on as u8 as f32, 520.0, 0.42, dt, &mut moving);
        }
        for id in [Id::Primary, Id::Secondary, Id::Cable, Id::Launch, Id::Wipe, Id::Close, Id::Folder, Id::Desktop, Id::Autostart, Id::AutoUpdate, Id::Strong] {
            let down = (self.pressed == Some(id) && self.hover == Some(id)) as u8 as f32;
            self.spring(id as u32 + 30, down, 700.0, 0.4, dt, &mut moving);
        }
        // The steps' ticks pop when a step is done.
        if let Some(list) = Some(self.steps()) {
            let others: Vec<Step> = list.iter().map(|(k, _)| *k).filter(|k| *k != Step::Cable).collect();
            self.reached = self.reached.max(self.step.and_then(|s| others.iter().position(|k| *k == s)).unwrap_or(0));
            for i in 0..list.len() {
                let done = (self.row_state(i) == 2) as u8 as f32;
                self.spring(3000 + i as u32, done, 480.0, 0.38, dt, &mut moving);
            }
        }
        // The confetti falls and fades.
        for p in &mut self.confetti {
            p.life += dt;
            p.vy += 620.0 * dt;
            p.vx *= 1.0 - 0.9 * dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.angle += p.spin * dt;
        }
        let card_h = self.card.1;
        let floor = if self.external_confetti { 4000.0 } else { card_h + MARGIN };
        self.confetti.retain(|p| p.life < 1.9 && p.y < floor);
        if !self.confetti.is_empty() {
            moving = true;
        }


        // Everything is drawn where the caller's canvas is offset to (the window's shadow margin);
        // the rise of each thing is added to that and put back, never replaced.
        let base0 = cv.offset();
        let (w, h) = self.card;
        let base = (base0.0 + self.origin.0, base0.1 + self.origin.1);
        cv.set_offset(base.0, base.1);
        // The shadow, then the card.
        for k in (2..=24).step_by(2) {
            let k = k as f32;
            cv.fill_rrect(Rect::new(-k, -k + 6.0, w + 2.0 * k, h + 2.0 * k), 28.0 + k, [0, 0, 0, if pal.dark { 8 } else { 6 }]);
        }
        cv.fill_rrect(Rect::new(0.0, 0.0, w, h), 28.0, pal.surface);
        cv.stroke_rrect(Rect::new(0.5, 0.5, w - 1.0, h - 1.0), 27.5, 1.0, with_alpha(pal.outline, 90));
        self.hits.clear();
        self.hero(cv, pal, h, logo_scale, logo_turn, push, shapes);

        let x = 240.0;
        let cw = w - x - 28.0;
        let working = self.page == Page::Working;

        // Title, then the line under it; each comes in a moment after the one before.
        self.with_rise(cv, base, 0.0);
        let title = self.title();
        cv.text(&title, x, 54.0, 22.0, Weight::Semi, pal.on_surface, Align::Left);
        self.with_rise(cv, base, 0.06);
        let sub = self.subtitle();
        let sub_color = if matches!(self.page, Page::Failed(_)) { pal.error } else { pal.on_surface_variant };
        let mut sub_end = 84.0;
        if let (Page::Welcome, Kind::Update(_)) = (&self.page, &self.kind) {
            let tag = self.t("Atualização", "Update");
            let tw = cv.text_width(tag, 11.5, Weight::Semi) + 20.0;
            cv.fill_rrect(Rect::new(x, sub_end - 11.0, tw, 22.0), 11.0, pal.secondary_container);
            cv.text(tag, x + tw / 2.0, sub_end, 11.5, Weight::Semi, pal.on_secondary_container, Align::Center);
            cv.text(&sub, x + tw + 12.0, sub_end, 13.0, Weight::Regular, sub_color, Align::Left);
        } else {
            let room = if working { cw - 48.0 } else { cw };
            let mut ly = 84.0;
            for line in cv.wrap(&sub, room, 13.0, Weight::Regular).into_iter().take(3) {
                cv.text(&line, x, ly, 13.0, Weight::Regular, sub_color, Align::Left);
                sub_end = ly;
                ly += 19.0;
            }
        }
        // The description, if the page has one; `top` is where what comes next starts.
        self.with_rise(cv, base, 0.12);
        let desc = self.description();
        let mut last = sub_end;
        let mut dy = sub_end + 28.0;
        for line in cv.wrap(&desc, cw, 13.0, Weight::Regular) {
            cv.text(&line, x, dy, 13.0, Weight::Regular, pal.on_surface_variant, Align::Left);
            last = dy;
            dy += 19.0;
        }
        let top = last + 22.0;
        // Where the last thing on the page ends: the card is made to fit it.
        let mut bottom = top;

        match self.page {
            Page::Welcome => {
                let mut oy = top;
                if matches!(self.kind, Kind::Update(_)) {
                    // What is new, in a few short lines.
                    self.with_rise(cv, base, 0.16);
                    let head = match self.lang {
                        Lang::Pt => format!("Novidades da {}", self.version),
                        Lang::En => format!("What's new in {}", self.version),
                    };
                    cv.text(&head, x, oy + 8.0, 12.0, Weight::Semi, pal.primary, Align::Left);
                    for (i, line) in self.news().into_iter().enumerate() {
                        let ty = oy + 32.0 + 21.0 * i as f32;
                        cv.fill_circle(x + 4.0, ty, 3.0, pal.primary);
                        cv.text(&cv.fit(line, cw - 18.0, 13.0, Weight::Regular), x + 18.0, ty, 13.0, Weight::Regular, pal.on_surface, Align::Left);
                    }
                    oy += 88.0;
                } else {
                    self.with_rise(cv, base, 0.16);
                    let label = if self.removing() { self.t("Pasta que será removida", "Folder that will be removed") } else { self.t("Pasta de instalação", "Install folder") };
                    let dir = self.dir_text();
                    let card = Rect::new(x, oy, cw, 44.0);
                    let change = self.kind == Kind::Install;
                    self.info_card(cv, pal, card, label, &dir, if change { 92.0 } else { 0.0 });
                    if change {
                        let r = Rect::new(card.right() - 88.0, card.y + 7.0, 78.0, 30.0);
                        let label = self.t("Alterar", "Change");
                        self.button(cv, pal, Id::Folder, r, label, false);
                    }
                    oy += 52.0;
                }
                if self.removing() {
                    self.with_rise(cv, base, 0.22);
                    let (a, b) = (self.t("Apagar também as configurações", "Also delete the settings"), self.t("Presets salvos continuam guardados", "Saved presets are kept"));
                    self.switch(cv, pal, Id::Wipe, Rect::new(x, oy, cw, 48.0), a, Some(b));
                    bottom = oy + 48.0;
                } else {
                    if self.cable_offer {
                        self.with_rise(cv, base, 0.22);
                        let (a, b) = (self.t("Instalar o VB-CABLE (recomendado)", "Install VB-CABLE (recommended)"), self.t("Para outros apps usarem o celular como microfone", "Lets other apps use the phone as a microphone"));
                        self.switch(cv, pal, Id::Cable, Rect::new(x, oy, cw, 44.0), a, Some(b));
                        oy += 48.0;
                    }
                    // An update keeps the stronger noise removal that is already there, so it does not ask
                    // about it again (reinstalling still does, which is the way back to the light one).
                    if !(self.strong_installed && matches!(self.kind, Kind::Update(_))) {
                        self.with_rise(cv, base, 0.25);
                        let b = if self.strong_installed {
                            // Already there: the switch only says so, and turning it off goes back to the light one.
                            self.t("Já instalada. Desligue para voltar à versão leve", "Already installed. Turn off to go back to the light version")
                        } else {
                            self.t("Baixa cerca de 25 MB a mais (experimental)", "Downloads about 25 MB more (experimental)")
                        };
                        let (a, b) = (self.t("Remoção de ruído mais forte", "Stronger noise removal"), b);
                        self.switch(cv, pal, Id::Strong, Rect::new(x, oy, cw, 44.0), a, Some(b));
                        oy += 48.0;
                    }
                    self.with_rise(cv, base, 0.28);
                    let a = if self.was_running {
                        self.t("Abrir o Material Mic de novo ao terminar", "Open Material Mic again when done")
                    } else {
                        self.t("Abrir o Material Mic ao terminar", "Open Material Mic when done")
                    };
                    self.switch(cv, pal, Id::Launch, Rect::new(x, oy, cw, 32.0), a, None);
                    oy += 35.0;
                    if self.kind == Kind::Install {
                        self.with_rise(cv, base, 0.32);
                        let a = self.t("Atalho na Área de Trabalho", "Desktop shortcut");
                        self.switch(cv, pal, Id::Desktop, Rect::new(x, oy, cw, 32.0), a, None);
                        oy += 35.0;
                        self.with_rise(cv, base, 0.36);
                        let a = self.t("Iniciar com o Windows", "Start with Windows");
                        self.switch(cv, pal, Id::Autostart, Rect::new(x, oy, cw, 32.0), a, None);
                        oy += 35.0;
                        self.with_rise(cv, base, 0.40);
                        let a = self.t("Manter atualizado automaticamente", "Keep it up to date automatically");
                        self.switch(cv, pal, Id::AutoUpdate, Rect::new(x, oy, cw, 32.0), a, None);
                        oy += 35.0;
                    }
                    bottom = oy - 4.0;
                }
            }
            Page::Working => {
                self.with_rise(cv, base, 0.1);
                self.wavy_bar(cv, pal, Rect::new(x, 112.0, cw, 14.0));
                let pct = format!("{}%", (self.shown * 100.0).round() as i32);
                cv.text(&pct, x + cw, 84.0, 13.0, Weight::Semi, pal.primary, Align::Right);
                self.checklist(cv, pal, base, x, 158.0, 30.0);
                bottom = 158.0 + 30.0 * (self.steps().len() as f32 - 1.0) + 14.0 + 56.0;
                // A tip at the bottom, changing every few seconds.
                let tips = self.tips();
                let period = 4.2;
                let n = ((self.clock / period) as usize) % tips.len();
                let phase = self.clock % period;
                let fade = (phase / 0.4).min((period - phase) / 0.4).clamp(0.0, 1.0);
                cv.set_offset(base.0, base.1);
                cv.set_alpha(fade);
                let ty = h - 24.0 - 14.0;
                cv.fill_flower(x + 6.0, ty, 6.0, 6, 0.2, self.clock * 0.8, pal.primary);
                cv.text(&cv.fit(tips[n], cw - 24.0, 12.5, Weight::Regular), x + 22.0, ty, 12.5, Weight::Regular, pal.on_surface_variant, Align::Left);
            }
            Page::Done if self.kind == Kind::Install => {
                self.with_rise(cv, base, 0.16);
                let head = self.t("Próximos passos", "Next steps");
                cv.text(head, x, top + 8.0, 12.0, Weight::Semi, pal.primary, Align::Left);
                let steps = [
                    if self.launch {
                        self.t("Concluir abre o Material Mic", "Finish opens Material Mic")
                    } else {
                        self.t("Abra o Material Mic pelo Menu Iniciar", "Open Material Mic from the Start menu")
                    },
                    self.t("No celular: Procurar meu PC ou ler o QR", "On the phone: Find my PC or scan the QR"),
                    if self.cable_result == Outcome::Restart {
                        self.t("Reinicie o PC: o app abre sozinho depois", "Restart the PC: the app opens by itself after")
                    } else if self.cable || !self.cable_offer {
                        self.t("Nos apps, use CABLE Output de microfone", "In your apps, pick CABLE Output as the mic")
                    } else {
                        self.t("Falta o VB-CABLE para virar microfone", "Still needs VB-CABLE to work as a mic")
                    },
                ];
                for (i, line) in steps.into_iter().enumerate() {
                    self.with_rise(cv, base, 0.22 + 0.07 * i as f32);
                    let cy = top + 38.0 + 32.0 * i as f32;
                    cv.fill_flower(x + 12.0, cy, 12.5, 6, 0.2, 0.2 * i as f32, pal.primary_container);
                    cv.text(&(i + 1).to_string(), x + 12.0, cy, 11.5, Weight::Semi, pal.on_primary_container, Align::Center);
                    cv.text(&cv.fit(line, cw - 34.0, 13.0, Weight::Regular), x + 34.0, cy, 13.0, Weight::Regular, pal.on_surface, Align::Left);
                    bottom = cy + 14.0;
                }
            }
            Page::Done => {
                self.checklist(cv, pal, base, x, top + 12.0, 30.0);
                bottom = top + 12.0 + 30.0 * (self.steps().len() as f32 - 1.0) + 14.0;
            }
            Page::Failed(_) => {}
        }
        cv.set_alpha(1.0);
        cv.set_offset(base.0, base.1);
        // The size the page needs: its content, then the buttons (none while working) and the margin.
        let want_h = if working { bottom + 24.0 } else { bottom + 22.0 + 44.0 + 24.0 };
        let want_w = match self.page {
            Page::Welcome => 600.0,
            Page::Working => 560.0,
            Page::Done => 580.0,
            Page::Failed(_) => 560.0,
        };
        self.want = (want_w, want_h.clamp(370.0, SIZE.1 - 10.0));

        // Buttons at the bottom.
        let by = h - 24.0 - 44.0;
        let primary_w = (cv.text_width(self.primary_label(), 13.5, Weight::Semi) + 44.0).max(104.0);
        self.with_rise(cv, base, 0.3);
        if self.page != Page::Working {
            let r = Rect::new(x + cw - primary_w, by, primary_w, 44.0);
            self.button(cv, pal, Id::Primary, r, self.primary_label(), true);
        }
        let second = match self.page {
            Page::Welcome => Some(self.t("Cancelar", "Cancel")),
            Page::Failed(_) => Some(self.t("Fechar", "Close")),
            Page::Done if self.restart_offered() => Some(self.t("Reiniciar agora", "Restart now")),
            _ => None,
        };
        if let Some(label) = second {
            let sw = (cv.text_width(label, 13.5, Weight::Semi) + 36.0).max(92.0);
            let r = Rect::new(x + cw - primary_w - 8.0 - sw, by, sw, 44.0);
            self.button(cv, pal, Id::Secondary, r, label, false);
        }
        cv.set_alpha(1.0);
        cv.set_offset(base.0, base.1);

        // The close button of the window, in the card's top right corner.
        if self.can_close() {
            let r = Rect::new(w - 46.0, 10.0, 36.0, 36.0);
            let g = self.glow.get(&Id::Close).copied().unwrap_or(0.0);
            let down = self.at(Id::Close as u32 + 30, 0.0).clamp(0.0, 1.0);
            let a = (g * 24.0 + down * 22.0) as u8;
            if a > 0 {
                cv.fill_circle(r.cx(), r.cy(), 18.0 - 2.0 * down, with_alpha(pal.on_surface, a));
            }
            cv.icon_x(r.cx(), r.cy(), 16.0 * (1.0 - 0.15 * down), pal.on_surface_variant);
            self.hits.push((Id::Close, r));
        }

        // The keyboard's place, after Tab.
        if self.kbd {
            if let Some(f) = self.focus {
                if let Some((_, r)) = self.hits.iter().rev().find(|(i, _)| *i == f) {
                    let ring = r.inset(-3.0);
                    cv.stroke_rrect(ring, (ring.h / 2.0).min(20.0), 2.0, pal.primary);
                }
            }
        }

        // Confetti on top of everything.
        let tones = [pal.primary, pal.logo[0], pal.logo[1], pal.logo[2], pal.secondary_container];
        for p in self.confetti.iter().filter(|_| !self.external_confetti) {
            // Pieces fly out of the card; they fade out before the edge of the window cuts them.
            let (win_w, win_h) = (cv.width() as f32 / cv.scale, cv.height() as f32 / cv.scale);
            let (gx, gy) = (p.x + base.0, p.y + base.1);
            let edge = gx.min(win_w - gx).min(gy).min(win_h - gy) - p.size;
            let fade = (1.0 - (p.life - 1.2).max(0.0) / 0.7).clamp(0.0, 1.0) * (edge / 30.0).clamp(0.0, 1.0);
            cv.fill_flower(p.x, p.y, p.size, p.lobes, 0.22, p.angle, with_alpha(tones[p.tone % tones.len()], (fade * 255.0) as u8));
        }

        // Leave the canvas as it was given.
        cv.set_offset(base0.0, base0.1);
        let hand = self.hover.is_some() && !(self.hover == Some(Id::Close) && !self.can_close());
        // Only what moves asks for more pictures: nothing at rest, and the bar while it works.
        Frame { animating: moving || working, hand, tick: true }
    }

    /// The window was dragged by (`dx`, `dy`) points: the confetti that is already in the air belongs to
    /// the desktop, not to the window, so it stays where it was on the screen.
    pub fn window_moved(&mut self, dx: f32, dy: f32) {
        for p in &mut self.confetti {
            p.x -= dx;
            p.y -= dy;
        }
    }

    /// The confetti as a picture of its own, for a transparent layer over the desktop: the pieces
    /// fly out of the window and fade by themselves, so nothing is cut at an edge. Returns where the
    /// picture's top left corner is (in the card area, in points) and the picture; None when there is
    /// no confetti to show.
    pub fn confetti_picture(&self, pal: &Palette, scale: f32) -> Option<(f32, f32, Canvas)> {
        let fade = |p: &Piece| (1.0 - (p.life - 1.2).max(0.0) / 0.7).clamp(0.0, 1.0);
        let shown: Vec<&Piece> = self.confetti.iter().filter(|p| fade(p) > 0.01).collect();
        if shown.is_empty() {
            return None;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &shown {
            let r = p.size * 1.35 + 2.0;
            x0 = x0.min(p.x - r);
            y0 = y0.min(p.y - r);
            x1 = x1.max(p.x + r);
            y1 = y1.max(p.y + r);
        }
        let (x0, y0) = (x0.floor(), y0.floor());
        let (w, h) = ((x1 - x0).ceil().min(4000.0), (y1 - y0).ceil().min(4000.0));
        let mut cv = Canvas::new((w * scale).ceil() as u32, (h * scale).ceil() as u32, scale)?;
        let tones = [pal.primary, pal.logo[0], pal.logo[1], pal.logo[2], pal.secondary_container];
        for p in shown {
            cv.fill_flower(p.x - x0, p.y - y0, p.size, p.lobes, 0.22, p.angle, with_alpha(tones[p.tone % tones.len()], (fade(p) * 255.0) as u8));
        }
        Some((self.origin.0 + x0, self.origin.1 + y0, cv))
    }

    // ----- content -----------------------------------------------------------------------------

    /// What the work goes through, in order: the step, and what it is called. What is already
    /// there is updated, not created.
    fn steps(&self) -> Vec<(Step, &'static str)> {
        let close = self.t("Fechar o app, se estiver aberto", "Close the app if it is open");
        if self.removing() {
            return vec![(Step::Closing, close), (Step::Removing, self.t("Remover arquivos e atalhos", "Remove files and shortcuts"))];
        }
        // VB-CABLE is the slowest, so it starts first and runs next to the others.
        let mut v = Vec::new();
        if self.cable {
            v.push((Step::Cable, self.t("Instalar o VB-CABLE (recomendado)", "Install VB-CABLE (recommended)")));
        }
        v.extend([
            (Step::Closing, close),
            (Step::Copying, if self.existing() { self.t("Atualizar os arquivos", "Update the files") } else { self.t("Copiar os arquivos", "Copy the files") }),
            (
                Step::Shortcuts,
                if self.shortcut_exists { self.t("Atualizar o atalho do Menu Iniciar", "Update the Start menu shortcut") } else { self.t("Criar o atalho no Menu Iniciar", "Create the Start menu shortcut") },
            ),
            (Step::Registering, if self.existing() { self.t("Atualizar o registro no Windows", "Update the Windows registration") } else { self.t("Registrar no Windows", "Register with Windows") }),
        ]);
        v
    }

    /// 0 waiting, 1 in progress, 2 done.
    fn row_state(&self, i: usize) -> u8 {
        let list = self.steps();
        if self.page == Page::Done {
            return 2;
        }
        let working = self.page == Page::Working;
        if list.get(i).map(|(k, _)| *k) == Some(Step::Cable) {
            // It has its own clock: it runs from the start and ends when it ends.
            return if self.cable_done {
                2
            } else if working {
                1
            } else {
                0
            };
        }
        // The other steps go one after the other.
        let k = i - list.iter().take(i).filter(|(s, _)| *s == Step::Cable).count();
        if k < self.reached {
            2
        } else if k == self.reached && working {
            1
        } else {
            0
        }
    }

    /// The list of steps: a ring while it waits, a turning flower while it works, a tick when done.
    fn checklist(&mut self, cv: &mut Canvas, pal: &Palette, base: (f32, f32), x: f32, first: f32, spacing: f32) {
        for (i, (_, label)) in self.steps().into_iter().enumerate() {
            self.with_rise(cv, base, 0.14 + 0.05 * i as f32);
            let (cx, cy) = (x + 11.0, first + spacing * i as f32);
            let state = self.row_state(i);
            match state {
                2 => {
                    let s = self.at(3000 + i as u32, 1.0).max(0.0);
                    cv.fill_circle(cx, cy, 10.0 * s, pal.primary);
                    cv.icon_check(cx, cy, 13.0 * s, pal.on_primary);
                }
                1 => cv.fill_flower(cx, cy, 11.0, 5, 0.25, self.clock * 2.4, pal.primary),
                _ => cv.stroke_rrect(Rect::new(cx - 9.0, cy - 9.0, 18.0, 18.0), 9.0, 2.0, with_alpha(pal.outline, 200)),
            }
            let (color, weight) = match state {
                1 => (pal.on_surface, Weight::Semi),
                2 => (pal.on_surface, Weight::Regular),
                _ => (with_alpha(pal.on_surface_variant, 170), Weight::Regular),
            };
            cv.text(label, x + 32.0, cy, 13.5, weight, color, Align::Left);
        }
    }

    /// Short lines about the new version, one per line of `whatsnew.txt` ("português | English").
    fn news(&self) -> Vec<&'static str> {
        include_str!("whatsnew.txt")
            .lines()
            .filter_map(|l| {
                let (pt, en) = l.split_once('|')?;
                Some(match self.lang {
                    Lang::Pt => pt.trim(),
                    Lang::En => en.trim(),
                })
            })
            .filter(|s| !s.is_empty())
            .take(3)
            .collect()
    }

    /// Things to read while the work goes on (nothing about opening the app if it will not open).
    fn tips(&self) -> Vec<&'static str> {
        let mut v = vec![
            self.t("O celular acha o PC sozinho pelo Wi‑Fi.", "The phone finds the PC by itself over Wi‑Fi."),
            self.t("Experimente clicar no logo ao lado.", "Try clicking the logo on the left."),
            self.t("No celular, ler o QR code já faz o pareamento.", "On the phone, scanning the QR code pairs it."),
        ];
        if self.launch && !self.removing() {
            v.push(self.t("Fechar a janela do app o deixa na bandeja, perto do relógio.", "Closing the app's window leaves it in the tray, near the clock."));
        }
        if self.removing() {
            v = vec![
                self.t("Os celulares pareados só somem se você marcou para apagar.", "Paired phones only go if you chose to delete the settings."),
                self.t("Experimente clicar no logo ao lado.", "Try clicking the logo on the left."),
            ];
        }
        v
    }

    fn dir_text(&self) -> String {
        if self.dir.is_empty() {
            "%LOCALAPPDATA%\\Programs\\Material Mic".to_string()
        } else {
            self.dir.clone()
        }
    }

    /// A small tonal card with a label and a value under it.
    fn info_card(&self, cv: &mut Canvas, pal: &Palette, r: Rect, label: &str, value: &str, reserve: f32) {
        cv.fill_rrect(r, 14.0, pal.card);
        cv.text(label, r.x + 16.0, r.y + 13.0, 11.5, Weight::Semi, pal.on_surface_variant, Align::Left);
        cv.text(&fit_middle(cv, value, r.w - 32.0 - reserve), r.x + 16.0, r.y + 30.0, 13.0, Weight::Regular, pal.on_surface, Align::Left);
    }

    /// Where a control is on the card (for tests and the window's hit testing).
    #[doc(hidden)]
    pub fn hit_rect(&self, name: &str) -> Option<Rect> {
        let id = match name {
            "logo" => Id::Logo,
            "close" => Id::Close,
            "primary" => Id::Primary,
            "secondary" => Id::Secondary,
            "cable" => Id::Cable,
            "launch" => Id::Launch,
            "wipe" => Id::Wipe,
            "desktop" => Id::Desktop,
            "autostart" => Id::Autostart,
            "autoupdate" => Id::AutoUpdate,
            "strong" => Id::Strong,
            "folder" => Id::Folder,
            "shape0" => Id::S0,
            "shape1" => Id::S1,
            "shape2" => Id::S2,
            _ => return None,
        };
        self.hits.iter().rev().find(|(i, _)| *i == id).map(|(_, r)| Rect::new(r.x + self.origin.0, r.y + self.origin.1, r.w, r.h))
    }

    /// M3 Expressive's wavy progress bar: the done part waves and moves, the rest is a flat track.
    fn wavy_bar(&mut self, cv: &mut Canvas, pal: &Palette, r: Rect) {
        let cy = r.cy();
        let end = (r.w * self.shown.clamp(0.0, 1.0)).max(0.0);
        let amp = 3.0;
        // The rest of the track, with a dot at its end.
        let gap = 8.0;
        if end + gap < r.w {
            cv.polyline(&[(r.x + end + gap, cy), (r.right(), cy)], 4.0, pal.secondary_container);
        }
        cv.fill_circle(r.right() - 1.0, cy, 2.5, pal.primary);
        if end > 1.0 {
            let mut pts = Vec::new();
            let steps = (end / 3.0).ceil().max(2.0) as usize;
            for i in 0..=steps {
                let px = end * i as f32 / steps as f32;
                // The wave grows from the left, so the start is calm.
                let grow = (px / 30.0).clamp(0.0, 1.0);
                let py = cy + amp * grow * (px * 0.21 - self.clock * 4.0).sin();
                pts.push((r.x + px, py));
            }
            cv.polyline(&pts, 4.5, pal.primary);
        }
    }

    /// The panel on the left: the app's logo (it is pushed and turns when clicked), its name, and
    /// three solid shapes that turn a quarter now and then.
    fn hero(&mut self, cv: &mut Canvas, pal: &Palette, h: f32, scale: f32, turn: f32, push: (f32, f32), shapes: [(f32, f32, f32, f32); 3]) {
        // The panel's corners are the card's, less the space around it.
        let panel = Rect::new(12.0, 12.0, 200.0, h - 24.0);
        cv.fill_rrect(panel, 18.0, pal.primary_container);
        let tone = |t: f32| -> Color {
            let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
            [m(pal.primary_container[0], pal.primary[0]), m(pal.primary_container[1], pal.primary[1]), m(pal.primary_container[2], pal.primary[2]), 255]
        };
        let bottom = panel.bottom();
        let working = self.page == Page::Working;
        if !self.giants.is_empty() {
            // Only inside the panel: what goes past its edge is cut with the panel's own corners.
            cv.set_clip_round(Some((panel, 18.0)));
            for g in &self.giants {
                let y = if g.from_bottom { panel.bottom() - g.at.1 } else { panel.y + g.at.1 };
                cv.fill_flower(panel.x + g.at.0, y, g.radius, g.lobes, g.depth, self.clock * g.speed, tone(g.tone));
            }
            cv.set_clip_round(None);
        }
        // While the work goes on the shapes also drift and breathe.
        let drift = if working { self.clock } else { 0.0 };
        let breathe = |k: f32| if working { (self.clock * 1.2 + k).sin() } else { 0.0 };
        let _ = bottom;
        let lobes = [8, 5, 3];
        let depth = [0.12, 0.2, 0.2];
        let tones = [0.16, 0.24, 0.12];
        let drifts = [0.25, -0.35, 0.5];
        let breath = [2.5, 2.0, 1.5];
        let ids = [Id::S0, Id::S1, Id::S2];
        for i in 0..3 {
            let (sx, sy, sr, sa) = shapes[i];
            let glow = self.glow.get(&ids[i]).copied().unwrap_or(0.0);
            cv.fill_flower(sx, sy, sr + breath[i] * breathe(i as f32 * 1.5), lobes[i], depth[i], sa + drift * drifts[i], tone(tones[i] + 0.1 * glow));
            let (bx, by, br) = self.shape_at[i];
            self.hits.push((ids[i], Rect::new(bx - br, by - br, 2.0 * br, 2.0 * br)));
        }
        let (cx, cy) = (LOGO_AT.0 + push.0, LOGO_AT.1 + push.1);
        // The logo grows a little when the pointer is on it and shrinks while it is pressed.
        let glow = self.glow.get(&Id::Logo).copied().unwrap_or(0.0);
        let size = 120.0 * scale * (1.0 + 0.04 * glow);
        let angle = turn * std::f32::consts::FRAC_PI_2 + if working { self.clock * 0.9 } else { 0.0 };
        match (&self.page, &self.kind) {
            (Page::Failed(_), _) => {
                cv.fill_flower(cx, cy, 62.0 * scale, 8, 0.14, angle, pal.primary);
                cv.icon_x(cx, cy, 52.0 * scale, pal.on_primary);
            }
            (Page::Done, _) => {
                cv.fill_flower(cx, cy, 62.0 * scale, 8, 0.14, angle, pal.primary);
                cv.icon_check(cx, cy, 64.0 * scale, pal.on_primary);
            }
            _ => {
                let muted = if self.removing() { 1.0 } else { 0.0 };
                let look = crate::logo::look(pal, muted);
                let pose = crate::logo::Pose { morph: 0.0, angle, slash: 0.0 };
                crate::logo::draw(cv, Rect::new(cx - size / 2.0, cy - size / 2.0, size, size), true, &look, pose);
            }
        }
        self.hits.push((Id::Logo, Rect::new(LOGO_AT.0 - 60.0, LOGO_AT.1 - 60.0, 120.0, 120.0)));
        cv.text("Material Mic", panel.cx(), panel.y + 214.0, 15.0, Weight::Semi, pal.on_primary_container, Align::Center);
        let v = format!("v{}", self.version);
        cv.text(&v, panel.cx(), panel.y + 236.0, 12.0, Weight::Regular, pal.on_primary_container, Align::Center);
    }


    /// A button like the app's: pressing squeezes it and makes its corners squarer, the pointer on it
    /// adds a soft glow. Its hit area is always the whole button.
    fn button(&mut self, cv: &mut Canvas, pal: &Palette, id: Id, r: Rect, label: &str, filled: bool) {
        let g = self.glow.get(&id).copied().unwrap_or(0.0);
        let down = self.at(id as u32 + 30, 0.0).clamp(0.0, 1.0);
        let (bg, fg) = if filled { (pal.primary, pal.on_primary) } else { (pal.secondary_container, pal.on_secondary_container) };
        let q = Rect::new(r.x + 1.5 * down, r.y + down, r.w - 3.0 * down, r.h - 2.0 * down);
        let radius = q.h / 2.0 - (q.h / 2.0 - 12.0) * down;
        cv.fill_rrect(q, radius, bg);
        cv.fill_rrect(q, radius, with_alpha(fg, (22.0 * g) as u8));
        cv.text(label, q.cx(), q.cy(), 13.5, Weight::Semi, fg, Align::Center);
        self.hits.push((id, r));
    }

    /// A row with a switch on the right, drawn like the app's: the track fills with the accent, the
    /// handle grows and shows a tick (and overshoots a little when it moves).
    fn switch(&mut self, cv: &mut Canvas, pal: &Palette, id: Id, r: Rect, title: &str, sub: Option<&str>) {
        let g = self.glow.get(&id).copied().unwrap_or(0.0);
        let k = self.at(id as u32 + 10, 0.0);
        let down = self.at(id as u32 + 30, 0.0).clamp(0.0, 1.0);
        let a = (g * 14.0 + down * 12.0) as u8;
        if a > 0 {
            cv.fill_rrect(r.inset(-6.0), 14.0, with_alpha(pal.on_surface, a));
        }
        let text_w = r.w - 52.0 - 16.0;
        match sub {
            Some(sub) => {
                cv.text(&cv.fit(title, text_w, 14.0, Weight::Regular), r.x, r.cy() - 9.0, 14.0, Weight::Regular, pal.on_surface, Align::Left);
                cv.text(&cv.fit(sub, text_w, 12.0, Weight::Regular), r.x, r.cy() + 10.0, 12.0, Weight::Regular, pal.on_surface_variant, Align::Left);
            }
            None => cv.text(&cv.fit(title, text_w, 14.0, Weight::Regular), r.x, r.cy(), 14.0, Weight::Regular, pal.on_surface, Align::Left),
        }
        let t = k.clamp(0.0, 1.0);
        let mix = |a: Color, b: Color| -> Color {
            let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
            [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
        };
        let track = Rect::new(r.right() - 52.0, r.cy() - 16.0, 52.0, 32.0);
        cv.fill_rrect(track, 16.0, mix(pal.card_high, pal.primary));
        if t < 0.99 {
            cv.stroke_rrect(track, 16.0, 2.0, with_alpha(pal.outline, ((1.0 - t) * 255.0) as u8));
        }
        let radius = 8.0 + 4.0 * t + 2.0 * down + g;
        // The handle uses the spring's own number, so it runs past its place and comes back.
        let cx = track.x + 16.0 + 20.0 * k;
        cv.fill_circle(cx, track.cy(), radius, mix(pal.outline, pal.on_primary));
        if t > 0.5 {
            cv.icon_check(cx, track.cy(), 14.0, with_alpha(pal.primary, ((t - 0.5) * 2.0 * 255.0) as u8));
        }
        self.hits.push((id, r.inset(-4.0)));
    }
}


/// A path that is too long loses its middle ("C:\\Users\\…\\Material Mic"), so both ends show.
fn fit_middle(cv: &Canvas, text: &str, room: f32) -> String {
    if cv.text_width(text, 13.0, Weight::Regular) <= room {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    for keep in (2..chars.len()).rev() {
        let head = keep / 2;
        let tail = keep - head;
        let candidate: String = chars[..head].iter().chain(std::iter::once(&'…')).chain(chars[chars.len() - tail..].iter()).collect();
        if cv.text_width(&candidate, 13.0, Weight::Regular) <= room {
            return candidate;
        }
    }
    "…".to_string()
}
