//! no-tengo-enie — hold a letter down to pick an accented variant
//! (n → ñ, a → á, ? → ¿ …), like the "press and hold" of KDE Plasma.
//!
//! It works as a Wayland *input method* (protocol input-method-unstable-v2):
//!   1. When an application activates a text field (text-input-v3), the compositor
//!      tells us (`activate`) and we "grab" the keyboard (`grab_keyboard`).
//!   2. Every key goes through here. Ordinary keys are forwarded at once to the
//!      application through a virtual keyboard (virtual-keyboard-unstable-v1).
//!   3. Letters with variants (see `TABLE`) are held back: if released quickly they
//!      are forwarded as they are; if held longer than `--delay` ms a popup is shown.
//!   4. The chosen variant is typed with the input method's `commit_string`.
//!
//! See README.md for details and how to extend it.

use std::collections::HashSet;
use std::fs::File;
use std::os::fd::{AsFd, AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

use pangocairo::{cairo, pango};
use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_registry, wl_seat, wl_shm, wl_shm_pool,
        wl_surface,
    },
    Connection, Dispatch, QueueHandle, WEnum,
};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2 as grab_v2, zwp_input_method_manager_v2 as imm_v2,
    zwp_input_method_v2 as im_v2, zwp_input_popup_surface_v2 as popup_v2,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1 as vkm_v1, zwp_virtual_keyboard_v1 as vk_v1,
};
use xkbcommon::xkb::{self, keysyms};

// ───────────────────────── Configuration ─────────────────────────

/// Base letter (lowercase) → variants, in the order they appear in the popup.
/// Uppercase is derived automatically (N → Ñ). To add more, edit this table.
const TABLE: &[(char, &[&str])] = &[
    ('a', &["á", "à", "â", "ä", "ã", "å", "æ", "ª"]),
    ('e', &["é", "è", "ê", "ë", "€"]),
    ('i', &["í", "ì", "î", "ï"]),
    ('o', &["ó", "ò", "ô", "ö", "õ", "ø", "œ", "º"]),
    ('u', &["ú", "ü", "ù", "û"]),
    ('n', &["ñ"]),
    ('c', &["ç"]),
    ('s', &["ß", "§"]),
    ('y', &["ý", "ÿ"]),
    ('?', &["¿"]),
    ('!', &["¡"]),
];

/// Default delay (ms) before the popup is shown. Changed with `--delay N`.
const DELAY_MS: u64 = 400;

// Colours (gruvbox): 0xRRGGBB
const C_BG: u32 = 0x282828;
const C_BORDER: u32 = 0x504945;
const C_FG: u32 = 0xebdbb2;
const C_HINT: u32 = 0xa89984;
const C_SEL_BG: u32 = 0xd79921;
const C_SEL_FG: u32 = 0x1d2021;
const FONT_CHAR: &str = "Sans 15";
const FONT_HINT: &str = "Sans Bold 7";

// evdev codes (linux/input-event-codes.h) of the keys 1..9 on the top row.
const KEY_1: u32 = 2;
const KEY_9: u32 = 10;

// ──────────────────────────── Logic ────────────────────────────

fn variants(c: char) -> Option<Vec<String>> {
    let lower = c.to_lowercase().next()?;
    let (_, vars) = TABLE.iter().find(|(b, _)| *b == lower)?;
    let upper = c != lower;
    Some(
        vars.iter()
            .map(|v| {
                let up = v.to_uppercase();
                if upper && up.chars().count() == 1 { up } else { v.to_string() }
            })
            .collect(),
    )
}

enum Mode {
    /// Nothing in progress.
    Idle,
    /// A letter with variants is pressed and not forwarded yet. Waiting for its release or the timeout.
    Pending { key: u32, time: u32, ch: char, deadline: Instant },
    /// Popup visible.
    Popup { base: char, cands: Vec<String>, sel: usize },
}

struct App {
    qh: QueueHandle<App>,
    im: im_v2::ZwpInputMethodV2,
    vk: vk_v1::ZwpVirtualKeyboardV1,
    shm: wl_shm::WlShm,
    surface: wl_surface::WlSurface,
    _popup: popup_v2::ZwpInputPopupSurfaceV2,
    scale: i32,

    grab: Option<grab_v2::ZwpInputMethodKeyboardGrabV2>,
    pending_active: bool,
    reactivated: bool,
    serial: u32,

    xkb_ctx: xkb::Context,
    xkb_state: Option<xkb::State>,
    mods: (u32, u32, u32, u32),

    mode: Mode,
    /// Keys whose press was NOT forwarded: their release must not be forwarded either.
    swallowed: HashSet<u32>,
    delay: Duration,
    unavailable: bool,
}

impl App {
    // ── activation / grab ──
    fn apply_done(&mut self) {
        self.serial = self.serial.wrapping_add(1);
        if self.pending_active {
            if self.grab.is_none() {
                self.grab = Some(self.im.grab_keyboard(&self.qh, ()));
            }
            if self.reactivated {
                self.cancel();
            }
        } else if let Some(g) = self.grab.take() {
            g.release();
            self.cancel();
            self.swallowed.clear();
        }
        self.reactivated = false;
    }

    fn cancel(&mut self) {
        if let Mode::Pending { key, .. } = self.mode {
            self.swallowed.remove(&key);
        }
        if matches!(self.mode, Mode::Popup { .. }) {
            self.hide_popup();
        }
        self.mode = Mode::Idle;
    }

    // ── keys ──
    fn send_key(&self, time: u32, key: u32, pressed: bool) {
        self.vk.key(time, key, pressed as u32);
    }

    fn flush_pending(&mut self) {
        if let Mode::Pending { key, time, .. } = self.mode {
            self.mode = Mode::Idle;
            self.swallowed.remove(&key);
            self.send_key(time, key, true);
        }
    }

    fn on_mods(&mut self, d: u32, l: u32, k: u32, g: u32) {
        if (d, l, k, g) != self.mods {
            // Keep the order: the held letter was pressed BEFORE this change.
            self.flush_pending();
        }
        self.mods = (d, l, k, g);
        if let Some(st) = self.xkb_state.as_mut() {
            st.update_mask(d, l, k, 0, 0, g);
        }
        self.vk.modifiers(d, l, k, g);
    }

    fn accentable(&self, key: u32) -> Option<char> {
        let st = self.xkb_state.as_ref()?;
        for m in [xkb::MOD_NAME_CTRL, xkb::MOD_NAME_ALT, xkb::MOD_NAME_LOGO] {
            if st.mod_name_is_active(m, xkb::STATE_MODS_EFFECTIVE) {
                return None;
            }
        }
        let s = st.key_get_utf8(xkb::Keycode::new(key + 8));
        let mut it = s.chars();
        let c = it.next()?;
        if it.next().is_some() {
            return None;
        }
        variants(c).map(|_| c)
    }

    fn keysym(&self, key: u32) -> u32 {
        self.xkb_state
            .as_ref()
            .map(|st| st.key_get_one_sym(xkb::Keycode::new(key + 8)).raw())
            .unwrap_or(0)
    }

    fn on_key(&mut self, time: u32, key: u32, pressed: bool) {
        // 1. A letter is being held back
        if let Mode::Pending { key: pk, time: pt, .. } = self.mode {
            if !pressed && key == pk {
                // Short press: behaves like an ordinary key.
                self.mode = Mode::Idle;
                self.swallowed.remove(&key);
                self.send_key(pt, key, true);
                self.send_key(time, key, false);
                return;
            }
            // Any other key: let the held letter go first (fast typing).
            self.flush_pending();
        }

        // 2. Popup open
        if pressed && matches!(self.mode, Mode::Popup { .. }) && self.popup_key(key) {
            self.swallowed.insert(key);
            return;
        }

        // 3. Normal flow
        if !pressed {
            if !self.swallowed.remove(&key) {
                self.send_key(time, key, false);
            }
            return;
        }
        if let Some(ch) = self.accentable(key) {
            self.swallowed.insert(key);
            self.mode = Mode::Pending { key, time, ch, deadline: Instant::now() + self.delay };
            return;
        }
        self.send_key(time, key, true);
    }

    /// Key pressed while the popup is open. Returns true if it consumes the key.
    fn popup_key(&mut self, key: u32) -> bool {
        let sym = self.keysym(key);
        let is_modifier =
            (keysyms::KEY_Shift_L..=keysyms::KEY_Hyper_R).contains(&sym) || (0xfe01..=0xfe13).contains(&sym);
        if is_modifier {
            return false;
        }
        let Mode::Popup { base, cands, sel } = &mut self.mode else { return false };
        let n = cands.len();
        let mut choice: Option<String> = None;
        let mut close = true;
        let mut consumed = true;
        match sym {
            keysyms::KEY_Escape => choice = Some(base.to_string()),
            keysyms::KEY_BackSpace | keysyms::KEY_Delete => {}
            keysyms::KEY_Return | keysyms::KEY_KP_Enter => choice = Some(cands[*sel].clone()),
            keysyms::KEY_Left | keysyms::KEY_Up | keysyms::KEY_ISO_Left_Tab => {
                *sel = (*sel + n - 1) % n;
                close = false;
            }
            keysyms::KEY_Right | keysyms::KEY_Down | keysyms::KEY_Tab => {
                *sel = (*sel + 1) % n;
                close = false;
            }
            _ if (KEY_1..=KEY_9).contains(&key) && ((key - KEY_1) as usize) < n => {
                choice = Some(cands[(key - KEY_1) as usize].clone());
            }
            _ => {
                // Another key: type the original letter and process the key normally.
                choice = Some(base.to_string());
                consumed = false;
            }
        }
        if let Some(text) = choice {
            self.im.commit_string(text);
            self.im.commit(self.serial);
        }
        if close {
            self.mode = Mode::Idle;
            self.hide_popup();
        } else {
            self.render();
        }
        consumed
    }

    fn check_timer(&mut self) {
        if let Mode::Pending { ch, deadline, .. } = self.mode {
            if Instant::now() >= deadline {
                // The key is still in `swallowed`: its release will be ignored.
                let cands = variants(ch).unwrap_or_default();
                self.mode = Mode::Popup { base: ch, cands, sel: 0 };
                self.render();
            }
        }
    }

    // ── popup ──
    fn hide_popup(&self) {
        self.surface.attach(None, 0, 0);
        self.surface.commit();
    }

    fn render(&self) {
        let Mode::Popup { cands, sel, .. } = &self.mode else { return };
        let s = self.scale.max(1);
        let (cell_w, cell_h, pad, gap) = (34, 44, 5, 3);
        let n = cands.len() as i32;
        let w = pad * 2 + n * cell_w + (n - 1) * gap;
        let h = pad * 2 + cell_h;
        let (pw, ph) = (w * s, h * s);

        let mut img = match cairo::ImageSurface::create(cairo::Format::ARgb32, pw, ph) {
            Ok(i) => i,
            Err(e) => return eprintln!("cairo: {e}"),
        };
        {
            let cr = cairo::Context::new(&img).unwrap();
            cr.scale(s as f64, s as f64);
            rounded(&cr, 0.5, 0.5, w as f64 - 1.0, h as f64 - 1.0, 8.0);
            rgb(&cr, C_BG);
            let _ = cr.fill_preserve();
            rgb(&cr, C_BORDER);
            cr.set_line_width(1.0);
            let _ = cr.stroke();

            let f_char = pango::FontDescription::from_string(FONT_CHAR);
            let f_hint = pango::FontDescription::from_string(FONT_HINT);
            for (i, c) in cands.iter().enumerate() {
                let x = (pad + i as i32 * (cell_w + gap)) as f64;
                let y = pad as f64;
                let selected = i == *sel;
                if selected {
                    rounded(&cr, x, y, cell_w as f64, cell_h as f64, 5.0);
                    rgb(&cr, C_SEL_BG);
                    let _ = cr.fill();
                }
                let lay = pangocairo::functions::create_layout(&cr);
                lay.set_font_description(Some(&f_char));
                lay.set_text(c);
                let (lw, _) = lay.pixel_size();
                cr.move_to(x + (cell_w - lw) as f64 / 2.0, y + 2.0);
                rgb(&cr, if selected { C_SEL_FG } else { C_FG });
                pangocairo::functions::show_layout(&cr, &lay);

                if i < 9 {
                    lay.set_font_description(Some(&f_hint));
                    lay.set_text(&(i + 1).to_string());
                    let (lw, lh) = lay.pixel_size();
                    cr.move_to(x + (cell_w - lw) as f64 / 2.0, y + cell_h as f64 - lh as f64 - 2.0);
                    rgb(&cr, if selected { C_SEL_FG } else { C_HINT });
                    pangocairo::functions::show_layout(&cr, &lay);
                }
            }
        }
        img.flush();
        let src_stride = img.stride() as usize;
        let data = match img.data() {
            Ok(d) => d,
            Err(e) => return eprintln!("cairo data: {e}"),
        };

        let stride = (pw * 4) as usize;
        let size = stride * ph as usize;
        let Some(file) = memfd(size) else { return };
        let mut map = match unsafe { memmap2::MmapMut::map_mut(&file) } {
            Ok(m) => m,
            Err(e) => return eprintln!("mmap: {e}"),
        };
        for row in 0..ph as usize {
            map[row * stride..(row + 1) * stride]
                .copy_from_slice(&data[row * src_stride..row * src_stride + stride]);
        }
        drop(map);

        let pool = self.shm.create_pool(file.as_fd(), size as i32, &self.qh, ());
        let buf = pool.create_buffer(0, pw, ph, stride as i32, wl_shm::Format::Argb8888, &self.qh, ());
        pool.destroy();
        self.surface.set_buffer_scale(s);
        self.surface.attach(Some(&buf), 0, 0);
        self.surface.damage_buffer(0, 0, pw, ph);
        self.surface.commit();
    }
}

fn rgb(cr: &cairo::Context, c: u32) {
    let f = |v: u32| ((v & 0xff) as f64) / 255.0;
    cr.set_source_rgb(f(c >> 16), f(c >> 8), f(c));
}

fn rounded(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::PI;
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

fn memfd(size: usize) -> Option<File> {
    let fd = unsafe { libc::memfd_create(c"no-tengo-enie".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        eprintln!("memfd_create failed");
        return None;
    }
    let file = unsafe { File::from(OwnedFd::from_raw_fd(fd)) };
    file.set_len(size as u64).ok()?;
    Some(file)
}

// ─────────────────────── Wayland events ────────────────────────

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

delegate_noop!(App: ignore wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: ignore wl_shm_pool::WlShmPool);
delegate_noop!(App: ignore wl_seat::WlSeat);
delegate_noop!(App: ignore imm_v2::ZwpInputMethodManagerV2);
delegate_noop!(App: ignore popup_v2::ZwpInputPopupSurfaceV2);
delegate_noop!(App: ignore vkm_v1::ZwpVirtualKeyboardManagerV1);
delegate_noop!(App: ignore vk_v1::ZwpVirtualKeyboardV1);

impl Dispatch<wl_buffer::WlBuffer, ()> for App {
    fn event(_: &mut Self, buf: &wl_buffer::WlBuffer, ev: wl_buffer::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_buffer::Event::Release = ev {
            buf.destroy();
        }
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for App {
    fn event(app: &mut Self, _: &wl_surface::WlSurface, ev: wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let wl_surface::Event::PreferredBufferScale { factor } = ev {
            if factor != app.scale {
                app.scale = factor;
                app.render();
            }
        }
    }
}

impl Dispatch<im_v2::ZwpInputMethodV2, ()> for App {
    fn event(app: &mut Self, _: &im_v2::ZwpInputMethodV2, ev: im_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            im_v2::Event::Activate => {
                app.pending_active = true;
                app.reactivated = true;
            }
            im_v2::Event::Deactivate => app.pending_active = false,
            im_v2::Event::Done => app.apply_done(),
            im_v2::Event::Unavailable => {
                eprintln!("no-tengo-enie: another input method is already active (ibus/fcitx5?).");
                app.unavailable = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<grab_v2::ZwpInputMethodKeyboardGrabV2, ()> for App {
    fn event(app: &mut Self, _: &grab_v2::ZwpInputMethodKeyboardGrabV2, ev: grab_v2::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match ev {
            grab_v2::Event::Keymap { format, fd, size } => {
                let fmt = match format {
                    WEnum::Value(v) => v as u32,
                    WEnum::Unknown(u) => u,
                };
                // The virtual keyboard uses exactly the same keymap as the real one.
                app.vk.keymap(fmt, fd.as_fd(), size);
                if fmt == wl_keyboard::KeymapFormat::XkbV1 as u32 {
                    let km = unsafe {
                        xkb::Keymap::new_from_fd(&app.xkb_ctx, fd, size as usize, xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS)
                    };
                    match km {
                        Ok(Some(km)) => {
                            let mut st = xkb::State::new(&km);
                            let (d, l, k, g) = app.mods;
                            st.update_mask(d, l, k, 0, 0, g);
                            app.xkb_state = Some(st);
                        }
                        _ => eprintln!("no-tengo-enie: could not read the keymap"),
                    }
                }
            }
            grab_v2::Event::Key { time, key, state, .. } => {
                let pressed = matches!(state, WEnum::Value(wl_keyboard::KeyState::Pressed));
                app.on_key(time, key, pressed);
            }
            grab_v2::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                app.on_mods(mods_depressed, mods_latched, mods_locked, group);
            }
            _ => {}
        }
    }
}

// ─────────────────────────── main ────────────────────────────

fn main() {
    let mut delay = DELAY_MS;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--delay" | "-d" => delay = args.next().and_then(|v| v.parse().ok()).unwrap_or(DELAY_MS),
            "--help" | "-h" => {
                println!("no-tengo-enie [--delay MS]   (default {DELAY_MS} ms)");
                return;
            }
            _ => {}
        }
    }

    let conn = Connection::connect_to_env().expect("no Wayland connection");
    let (globals, mut queue) = registry_queue_init::<App>(&conn).expect("registry");
    let qh = queue.handle();

    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).expect("wl_seat");
    let compositor: wl_compositor::WlCompositor = globals.bind(&qh, 4..=6, ()).expect("wl_compositor");
    let shm: wl_shm::WlShm = globals.bind(&qh, 1..=1, ()).expect("wl_shm");
    let imm: imm_v2::ZwpInputMethodManagerV2 =
        globals.bind(&qh, 1..=1, ()).expect("the compositor does not support input-method-v2");
    let vkm: vkm_v1::ZwpVirtualKeyboardManagerV1 =
        globals.bind(&qh, 1..=1, ()).expect("the compositor does not support virtual-keyboard-v1");

    let im = imm.get_input_method(&seat, &qh, ());
    let vk = vkm.create_virtual_keyboard(&seat, &qh, ());
    let surface = compositor.create_surface(&qh, ());
    let popup = im.get_input_popup_surface(&surface, &qh, ());

    let mut app = App {
        qh: qh.clone(),
        im,
        vk,
        shm,
        surface,
        _popup: popup,
        scale: 2,
        grab: None,
        pending_active: false,
        reactivated: false,
        serial: 0,
        xkb_ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
        xkb_state: None,
        mods: (0, 0, 0, 0),
        mode: Mode::Idle,
        swallowed: HashSet::new(),
        delay: Duration::from_millis(delay),
        unavailable: false,
    };

    loop {
        if queue.dispatch_pending(&mut app).is_err() {
            break;
        }
        if app.unavailable {
            std::process::exit(1);
        }
        if conn.flush().is_err() {
            break;
        }
        let timeout = match app.mode {
            Mode::Pending { deadline, .. } => {
                deadline.saturating_duration_since(Instant::now()).as_millis() as i32 + 1
            }
            _ => -1,
        };
        if let Some(guard) = queue.prepare_read() {
            let mut pfd = libc::pollfd { fd: guard.connection_fd().as_raw_fd(), events: libc::POLLIN, revents: 0 };
            let r = unsafe { libc::poll(&mut pfd, 1, timeout) };
            if r > 0 {
                if let Err(e) = guard.read() {
                    if !matches!(&e, wayland_client::backend::WaylandError::Io(io) if io.kind() == std::io::ErrorKind::WouldBlock) {
                        eprintln!("no-tengo-enie: connection lost: {e}");
                        break;
                    }
                }
            }
        }
        app.check_timer();
    }
}
