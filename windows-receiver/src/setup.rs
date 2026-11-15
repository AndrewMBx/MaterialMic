//! The installer's window: what it says and how it looks (the same drawing as the app, in its
//! Material colors). The part that touches Windows (copying files, shortcuts, the registry) is in
//! `setup_os`; this module has no system calls, so it is tested like the rest of the drawing.
//!
//! One program does it all: `MaterialMic-Setup.exe` installs, updates and (copied to the install
//! folder as `Uninstall.exe`) removes the receiver. The receiver itself is appended to the setup
//! file (see [`split_payload`]).

use crate::gfx::{with_alpha, Align, Canvas, Color, Rect, Weight};
use crate::theme::Palette;

/// Logical size of the window.
pub const SIZE: (f32, f32) = (600.0, 420.0);

/// The words at the end of a setup file that has the receiver appended to it.
const MAGIC: &[u8; 8] = b"MMSETUP1";

/// Appends `payload` to `setup`: `setup | payload | length (8 bytes) | MAGIC`.
pub fn join_payload(setup: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(setup.len() + payload.len() + 16);
    out.extend_from_slice(setup);
    out.extend_from_slice(payload);
    out.extend_from_slice(&(payload.len() as u64).to_le_bytes());
    out.extend_from_slice(MAGIC);
    out
}

/// Splits a setup file into the program and the receiver appended to it (None if nothing is).
pub fn split_payload(file: &[u8]) -> Option<(&[u8], &[u8])> {
    let n = file.len();
    if n < 16 || &file[n - 8..] != MAGIC {
        return None;
    }
    let len = u64::from_le_bytes(file[n - 16..n - 8].try_into().ok()?) as usize;
    let end = n - 16;
    if len == 0 || len > end {
        return None;
    }
    Some((&file[..end - len], &file[end - len..end]))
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

/// Compares dotted version numbers ("0.0.9" < "0.0.10").
pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
    let parts = |v: &str| -> Vec<u64> { v.split('.').map(|p| p.trim().parse::<u64>().unwrap_or(0)).collect() };
    let (a, b) = (parts(a), parts(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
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
    Removing,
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
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Id {
    Close,
    Primary,
    Secondary,
    Cable,
    Launch,
    Wipe,
}

#[derive(Default, Clone, Copy)]
pub struct Frame {
    /// Another picture is needed soon (something is moving).
    pub animating: bool,
    /// The pointer is over something that can be pressed.
    pub hand: bool,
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
    /// The VB-CABLE installer was opened: say what is left to do.
    pub cable_opened: bool,
    shown: f32,
    clock: f32,
    hits: Vec<(Id, Rect)>,
    hover: Option<Id>,
    pressed: Option<Id>,
    was_down: bool,
    /// Eased 0..1 values: hover of each control, and the switches.
    glow: std::collections::HashMap<Id, f32>,
    knob: std::collections::HashMap<Id, f32>,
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
            cable_opened: false,
            shown: 0.0,
            clock: 0.0,
            hits: Vec::new(),
            hover: None,
            pressed: None,
            was_down: false,
            glow: Default::default(),
            knob: Default::default(),
        }
    }

    fn removing(&self) -> bool {
        self.kind == Kind::Uninstall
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
            (Page::Done, _) => self.t("Tudo pronto", "All done").into(),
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
            (Page::Done, Kind::Install) => self.t("O Material Mic está instalado.", "Material Mic is installed.").into(),
            (Page::Done, Kind::Uninstall) => self.t("O Material Mic foi removido.", "Material Mic was removed.").into(),
            (Page::Done, _) => match self.lang {
                Lang::Pt => format!("O Material Mic está na versão {v}."),
                Lang::En => format!("Material Mic is now version {v}."),
            },
            (Page::Failed(why), _) => why.clone(),
            (Page::Working, _) => match self.step {
                Some(Step::Closing) => self.t("Fechando o app", "Closing the app").into(),
                Some(Step::Copying) => self.t("Copiando os arquivos", "Copying files").into(),
                Some(Step::Shortcuts) => self.t("Criando os atalhos", "Creating shortcuts").into(),
                Some(Step::Registering) => self.t("Registrando no Windows", "Registering with Windows").into(),
                Some(Step::Cable) => self.t("Preparando o VB-CABLE", "Preparing VB-CABLE").into(),
                Some(Step::Removing) => self.t("Removendo os arquivos", "Removing files").into(),
                None => String::new(),
            },
            _ => match self.lang {
                Lang::Pt => format!("Versão {v}"),
                Lang::En => format!("Version {v}"),
            },
        }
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
                    "Suas configurações e os celulares pareados continuam como estão.",
                    "Your settings and the paired phones stay as they are.",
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
            (Page::Done, _) if self.cable_opened && !self.removing() => self
                .t(
                    "Conclua o instalador do VB-CABLE e reinicie o PC se o Windows pedir.",
                    "Finish the VB-CABLE installer and restart the PC if Windows asks.",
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

    fn id_at(&self, p: (f32, f32)) -> Option<Id> {
        self.hits.iter().rev().find(|(_, r)| r.contains(p.0, p.1)).map(|(id, _)| *id)
    }

    /// Where the title bar is (for dragging the window): the top, but not over a control.
    pub fn is_caption(&self, p: (f32, f32)) -> bool {
        p.1 < 60.0 && self.id_at(p).is_none()
    }

    /// The pointer moved or a button changed. Returns what to do when something was pressed.
    pub fn pointer(&mut self, p: (f32, f32), down: bool) -> Cmd {
        self.hover = self.id_at(p);
        let mut cmd = Cmd::None;
        if down && !self.was_down {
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
    }

    /// Enter: the main button.
    pub fn enter(&mut self) -> Cmd {
        self.activate(Id::Primary)
    }

    /// Escape: close, if that can be done now.
    pub fn escape(&mut self) -> Cmd {
        if self.can_close() {
            Cmd::Close
        } else {
            Cmd::None
        }
    }

    fn activate(&mut self, id: Id) -> Cmd {
        match id {
            Id::Close | Id::Secondary => {
                if self.can_close() {
                    Cmd::Close
                } else {
                    Cmd::None
                }
            }
            Id::Primary => match self.page {
                Page::Welcome => Cmd::Start,
                Page::Done => Cmd::Finish,
                Page::Failed(_) => Cmd::Retry,
                Page::Working => Cmd::None,
            },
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
        }
    }

    /// Back to the first page (after a failure).
    pub fn retry(&mut self) {
        self.page = Page::Welcome;
        self.progress = 0.0;
        self.shown = 0.0;
    }

    // ----- drawing -----------------------------------------------------------------------------

    /// Draws the window for `dt` seconds after the last picture.
    pub fn frame(&mut self, cv: &mut Canvas, pal: &Palette, dt: f32) -> Frame {
        let dt = dt.clamp(0.0, 0.1);
        self.clock += dt;
        let mut moving = false;
        let ease = |value: &mut f32, target: f32, rate: f32, moving: &mut bool| {
            let k = 1.0 - (-dt * rate).exp();
            *value += (target - *value) * k;
            if (target - *value).abs() < 0.004 {
                *value = target;
            } else {
                *moving = true;
            }
        };
        // The bar catches up with the worker's number, softly.
        let target = self.progress;
        ease(&mut self.shown, target, 7.0, &mut moving);
        let ids = [Id::Close, Id::Primary, Id::Secondary, Id::Cable, Id::Launch, Id::Wipe];
        for id in ids {
            let want = if self.hover == Some(id) { 1.0 } else { 0.0 };
            let g = self.glow.entry(id).or_insert(0.0);
            ease(g, want, 16.0, &mut moving);
        }
        let want_cable = self.cable as u8 as f32;
        let want_launch = self.launch as u8 as f32;
        let want_wipe = self.wipe as u8 as f32;
        for (id, want) in [(Id::Cable, want_cable), (Id::Launch, want_launch), (Id::Wipe, want_wipe)] {
            let k = self.knob.entry(id).or_insert(want);
            ease(k, want, 18.0, &mut moving);
        }

        cv.clear(pal.surface);
        let h = SIZE.1;
        self.hits.clear();
        self.hero(cv, pal, h);

        let x = 244.0;
        let w = SIZE.0 - x - 28.0;
        let working = self.page == Page::Working;

        // Title, then the line under it.
        let title = self.title();
        cv.text(&title, x, 66.0, 22.0, Weight::Semi, pal.on_surface, Align::Left);
        let sub = self.subtitle();
        let sub_color = if matches!(self.page, Page::Failed(_)) { pal.error } else { pal.on_surface_variant };
        let mut y = 96.0;
        if let (Page::Welcome, Kind::Update(_)) = (&self.page, &self.kind) {
            // A small label says this is an update.
            let tag = self.t("Atualização", "Update");
            let tw = cv.text_width(tag, 11.5, Weight::Semi) + 20.0;
            cv.fill_rrect(Rect::new(x, y - 11.0, tw, 22.0), 11.0, pal.secondary_container);
            cv.text(tag, x + tw / 2.0, y, 11.5, Weight::Semi, pal.on_secondary_container, Align::Center);
            cv.text(&sub, x + tw + 12.0, y, 13.0, Weight::Regular, sub_color, Align::Left);
        } else {
            for line in cv.wrap(&sub, w, 13.0, Weight::Regular).into_iter().take(3) {
                cv.text(&line, x, y, 13.0, Weight::Regular, sub_color, Align::Left);
                y += 19.0;
            }
        }
        let mut y = if matches!(self.page, Page::Welcome | Page::Done) { 126.0 } else { y + 8.0 };
        let desc = self.description();
        for line in cv.wrap(&desc, w, 13.0, Weight::Regular) {
            cv.text(&line, x, y, 13.0, Weight::Regular, pal.on_surface_variant, Align::Left);
            y += 19.0;
        }

        match self.page {
            Page::Welcome => {
                let mut oy = (y + 10.0).max(176.0);
                if self.removing() {
                    let (a, b) = (self.t("Apagar também as configurações", "Also delete the settings"), self.t("Remove os celulares pareados", "Removes the paired phones"));
                    self.switch(cv, pal, Id::Wipe, Rect::new(x, oy, w, 60.0), a, Some(b));
                } else {
                    if self.cable_offer {
                        let (a, b) = (self.t("Instalar o VB-CABLE", "Install VB-CABLE"), self.t("Faz o celular aparecer como microfone", "Makes the phone show up as a microphone"));
                        self.switch(cv, pal, Id::Cable, Rect::new(x, oy, w, 60.0), a, Some(b));
                        oy += 68.0;
                    }
                    let a = self.t("Abrir o Material Mic ao terminar", "Open Material Mic when done");
                    self.switch(cv, pal, Id::Launch, Rect::new(x, oy, w, 52.0), a, None);
                }
            }
            Page::Working => {
                let track = Rect::new(x, 150.0, w, 10.0);
                cv.fill_rrect(track, 5.0, pal.secondary_container);
                let fill = (track.w * self.shown.clamp(0.0, 1.0)).max(if self.shown > 0.0 { 10.0 } else { 0.0 });
                if fill > 0.0 {
                    cv.fill_rrect(Rect::new(track.x, track.y, fill, track.h), 5.0, pal.primary);
                }
                let pct = format!("{}%", (self.shown * 100.0).round() as i32);
                cv.text(&pct, x + w, 178.0, 12.0, Weight::Semi, pal.on_surface_variant, Align::Right);
            }
            Page::Done | Page::Failed(_) => {}
        }

        // Buttons at the bottom.
        let by = h - 16.0 - 44.0 - 12.0;
        let primary_w = (cv.text_width(self.primary_label(), 14.0, Weight::Semi) + 44.0).max(104.0);
        let can_primary = self.page != Page::Working;
        if can_primary {
            let r = Rect::new(x + w - primary_w, by, primary_w, 44.0);
            self.button(cv, pal, Id::Primary, r, self.primary_label(), true);
        }
        let second = match self.page {
            Page::Welcome | Page::Failed(_) => Some(if matches!(self.page, Page::Failed(_)) { self.t("Fechar", "Close") } else { self.t("Cancelar", "Cancel") }),
            _ => None,
        };
        if let Some(label) = second {
            let sw = (cv.text_width(label, 14.0, Weight::Semi) + 36.0).max(92.0);
            let r = Rect::new(x + w - primary_w - 8.0 - sw, by, sw, 44.0);
            self.button(cv, pal, Id::Secondary, r, label, false);
        }

        // The close button of the window.
        if self.can_close() {
            let r = Rect::new(SIZE.0 - 48.0, 12.0, 36.0, 36.0);
            let g = self.glow.get(&Id::Close).copied().unwrap_or(0.0);
            if g > 0.0 {
                cv.fill_circle(r.cx(), r.cy(), 18.0, with_alpha(pal.on_surface, (g * 26.0) as u8));
            }
            cv.icon_x(r.cx(), r.cy(), 16.0, pal.on_surface_variant);
            self.hits.push((Id::Close, r));
        }

        let hand = self.hover.is_some() && !(self.hover == Some(Id::Close) && !self.can_close());
        // The emblem turns while the work goes on, and nothing else asks for pictures at rest.
        Frame { animating: moving || working, hand }
    }

    /// The panel on the left: the app's logo, its name, and a few solid shapes that do not touch.
    fn hero(&mut self, cv: &mut Canvas, pal: &Palette, h: f32) {
        let panel = Rect::new(16.0, 16.0, 200.0, h - 32.0);
        cv.fill_rrect(panel, 28.0, pal.primary_container);
        // Solid colors (no see-through), a little darker than the panel; all inside it.
        let tone = |t: f32| -> Color {
            let m = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
            [m(pal.primary_container[0], pal.primary[0]), m(pal.primary_container[1], pal.primary[1]), m(pal.primary_container[2], pal.primary[2]), 255]
        };
        let bottom = panel.bottom();
        cv.fill_flower(panel.x + 62.0, bottom - 62.0, 52.0, 8, 0.12, 0.2, tone(0.16));
        cv.fill_flower(panel.right() - 46.0, bottom - 120.0, 34.0, 5, 0.2, 0.6, tone(0.24));
        cv.fill_flower(panel.right() - 40.0, bottom - 44.0, 22.0, 3, 0.2, -1.1, tone(0.12));
        let (cx, cy) = (panel.cx(), panel.y + 112.0);
        let angle = if self.page == Page::Working { self.clock * 0.9 } else { 0.0 };
        match (&self.page, &self.kind) {
            (Page::Failed(_), _) => {
                cv.fill_flower(cx, cy, 62.0, 8, 0.14, angle, pal.primary);
                cv.icon_x(cx, cy, 52.0, pal.on_primary);
            }
            (Page::Done, _) => {
                cv.fill_flower(cx, cy, 62.0, 8, 0.14, angle, pal.primary);
                cv.icon_check(cx, cy, 64.0, pal.on_primary);
            }
            _ => {
                // The app's own logo (muted when it is being removed).
                let muted = if self.removing() { 1.0 } else { 0.0 };
                let look = crate::logo::look(pal, muted);
                let pose = crate::logo::Pose { morph: 0.0, angle, slash: 0.0 };
                crate::logo::draw(cv, Rect::new(cx - 60.0, cy - 60.0, 120.0, 120.0), true, &look, pose);
            }
        }
        cv.text("Material Mic", cx, panel.y + 214.0, 15.0, Weight::Semi, pal.on_primary_container, Align::Center);
        let v = format!("v{}", self.version);
        cv.text(&v, cx, panel.y + 236.0, 12.0, Weight::Regular, pal.on_primary_container, Align::Center);
    }

    fn button(&mut self, cv: &mut Canvas, pal: &Palette, id: Id, r: Rect, label: &str, filled: bool) {
        let g = self.glow.get(&id).copied().unwrap_or(0.0);
        // Pressing shrinks the button a little.
        let press = if self.pressed == Some(id) && self.hover == Some(id) { 2.0 } else { 0.0 };
        let r = r.inset(press);
        let (bg, fg) = if filled { (pal.primary, pal.on_primary) } else { (with_alpha(pal.primary, 0), pal.primary) };
        if filled {
            cv.fill_rrect(r, r.h / 2.0, bg);
            cv.fill_rrect(r, r.h / 2.0, with_alpha(pal.on_primary, (g * 30.0) as u8));
        } else {
            cv.fill_rrect(r, r.h / 2.0, with_alpha(pal.primary, (g * 30.0) as u8));
        }
        cv.text(label, r.cx(), r.cy(), 14.0, Weight::Semi, fg, Align::Center);
        self.hits.push((id, r.inset(-press)));
    }

    /// A row with a switch on the right.
    fn switch(&mut self, cv: &mut Canvas, pal: &Palette, id: Id, r: Rect, title: &str, sub: Option<&str>) {
        let g = self.glow.get(&id).copied().unwrap_or(0.0);
        let k = self.knob.get(&id).copied().unwrap_or(0.0);
        let press = if self.pressed == Some(id) && self.hover == Some(id) { 1.5 } else { 0.0 };
        let r = r.inset(press);
        cv.fill_rrect(r, 20.0, pal.card);
        cv.fill_rrect(r, 20.0, with_alpha(pal.on_surface, (g * 14.0) as u8));
        let text_w = r.w - 16.0 - 52.0 - 20.0 - 4.0;
        match sub {
            Some(sub) => {
                cv.text(&cv.fit(title, text_w, 14.0, Weight::Semi), r.x + 18.0, r.cy() - 9.0, 14.0, Weight::Semi, pal.on_surface, Align::Left);
                cv.text(&cv.fit(sub, text_w, 12.0, Weight::Regular), r.x + 18.0, r.cy() + 11.0, 12.0, Weight::Regular, pal.on_surface_variant, Align::Left);
            }
            None => cv.text(&cv.fit(title, text_w, 14.0, Weight::Semi), r.x + 18.0, r.cy(), 14.0, Weight::Semi, pal.on_surface, Align::Left),
        }
        // The switch: the track fills with the main color and the knob grows and moves.
        let track = Rect::new(r.right() - 16.0 - 52.0, r.cy() - 16.0, 52.0, 32.0);
        let off = with_alpha(pal.on_surface_variant, 255);
        let mix = |a: Color, b: Color, t: f32| -> Color {
            let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
            [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2]), m(a[3], b[3])]
        };
        cv.fill_rrect(track, 16.0, mix(pal.card_high, pal.primary, k));
        cv.stroke_rrect(track.inset(1.0), 15.0, 2.0, with_alpha(off, ((1.0 - k) * 255.0) as u8));
        let radius = 8.0 + 4.0 * k;
        let kx = track.x + 16.0 + 20.0 * k;
        cv.fill_circle(kx, track.cy(), radius, mix(off, pal.on_primary, k));
        self.hits.push((id, r.inset(-press)));
    }
}
