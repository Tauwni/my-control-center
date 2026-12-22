//! Native overlays: in-game statistics and keyboard / mouse display.
//!
//! Plain Win32 layered windows drawn with GDI by a thread of this process: nothing is injected
//! into games (no anti-cheat risk), the windows let every click through, cost a few hundred KB
//! and no WebView. Limit shared by every external overlay: a game in *exclusive* full screen
//! hides them; borderless / windowed full screen shows them.
//! Keys are read with GetAsyncKeyState for display only: nothing is recorded or sent.

use crate::config::{InputOverlayCfg, OverlayCfg};
use crate::AppState;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Hidden for this session with the hotkeys (Ctrl+Maj+F10 / F11), without touching the settings.
static HIDE_STATS: AtomicBool = AtomicBool::new(false);
static HIDE_INPUT: AtomicBool = AtomicBool::new(false);
static READY: AtomicBool = AtomicBool::new(false);

fn start_time() -> std::time::Instant {
    static T: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *T.get_or_init(std::time::Instant::now)
}

/// Rainbow colour: `pos` in turns (0..1 = full circle), shifted with time (one turn / 4 s).
fn hue(pos: f32) -> COLORREF {
    let h = (pos + start_time().elapsed().as_secs_f32() / 4.0).rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    let c = |v: f32| ((v * 225.0) as u32 + 30).min(255);
    COLORREF(c(r) | (c(g) << 8) | (c(b) << 16))
}

/// Mix of two colours, t = 0 → a, 1 → b.
fn blend(a: COLORREF, b: COLORREF, t: f32) -> COLORREF {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let x = ((a.0 >> s) & 255) as f32;
        let y = ((b.0 >> s) & 255) as f32;
        ((x + (y - x) * t) as u32) << s
    };
    let c = ch(0) | ch(8) | ch(16);
    COLORREF(if c == KEY.0 { 0x0002_0002 } else { c })
}

/// True once the overlay windows exist (used by the diagnostic report).
pub fn ready() -> bool {
    READY.load(Ordering::Relaxed)
}

/// Colour made transparent (never used by the drawing itself).
const KEY: COLORREF = COLORREF(0x0001_0001);
const HK_STATS: i32 = 1;
const HK_INPUT: i32 = 2;

pub fn hidden_by_hotkey() -> (bool, bool) {
    (HIDE_STATS.load(Ordering::Relaxed), HIDE_INPUT.load(Ordering::Relaxed))
}

/// One overlay line: "GPU  97 %  66 °C". Each value keeps its own alert level (0 normal, 1 warm, 2 hot).
struct Line {
    label: String,
    parts: Vec<(String, u8)>,
}

impl Line {
    fn value(&self) -> String {
        self.parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join("  ")
    }
}

#[derive(Clone)]
struct Cap {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    label: String,
    vk: u16,
    down: bool,
    /// when the key was released (for the fading glow)
    up_at: Option<std::time::Instant>,
}

#[derive(Default)]
struct View {
    st: Option<Arc<AppState>>,
    stats_hwnd: HWND,
    input_hwnd: HWND,
    stats_cfg: Option<OverlayCfg>,
    input_cfg: Option<InputOverlayCfg>,
    lines: Vec<Line>,
    caps: Vec<Cap>,
    caps_key: String,
    kb_w: f32,
    kb_h: f32,
    mouse: [bool; 5],
    stats_shown: bool,
    input_shown: bool,
    fps: Option<i32>,
    tick: u32,
    interval: u32,
}

thread_local! {
    static V: RefCell<View> = RefCell::new(View::default());
}

/// Starts the overlay thread (idle until an overlay is enabled).
pub fn start(st: Arc<AppState>) {
    std::thread::Builder::new()
        .name("overlay".into())
        .spawn(move || unsafe { run(st) })
        .ok();
}

unsafe fn run(st: Arc<AppState>) {
    let Ok(module) = GetModuleHandleW(None) else { return };
    let inst = HINSTANCE(module.0);
    let class = w!("MCC_Overlay");
    let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst, lpszClassName: class, hCursor: HCURSOR::default(), ..Default::default() };
    RegisterClassW(&wc);
    let ex = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
    let mk = |title: PCWSTR| CreateWindowExW(ex, class, title, WS_POPUP, 0, 0, 10, 10, None, None, Some(inst), None).unwrap_or_default();
    let stats = mk(w!("MY CONTROL CENTER overlay"));
    let input = mk(w!("MY CONTROL CENTER clavier"));
    if stats.is_invalid() || input.is_invalid() {
        crate::logger::warn("overlay", "fenêtres de l'overlay impossibles à créer");
        return;
    }
    let mods = MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT;
    let _ = RegisterHotKey(Some(stats), HK_STATS, mods, VK_F10.0 as u32);
    let _ = RegisterHotKey(Some(stats), HK_INPUT, mods, VK_F11.0 as u32);
    V.with(|v| {
        let mut v = v.borrow_mut();
        v.st = Some(st);
        v.stats_hwnd = stats;
        v.input_hwnd = input;
        v.interval = 250;
    });
    SetTimer(Some(stats), 1, 250, None);
    READY.store(true, Ordering::Relaxed);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_TIMER => {
            tick();
            LRESULT(0)
        }
        WM_HOTKEY => {
            let flag = if wp.0 as i32 == HK_STATS { &HIDE_STATS } else { &HIDE_INPUT };
            flag.fetch_xor(true, Ordering::Relaxed);
            tick();
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            // double buffer: draw off-screen, then copy in one go (no flicker)
            let mem = CreateCompatibleDC(Some(hdc));
            let bmp = CreateCompatibleBitmap(hdc, rc.right, rc.bottom);
            let old = SelectObject(mem, bmp.into());
            V.with(|v| {
                let v = v.borrow();
                if hwnd == v.stats_hwnd {
                    paint_stats(&v, mem, rc);
                } else {
                    paint_input(&v, mem, rc);
                }
            });
            let _ = BitBlt(hdc, 0, 0, rc.right, rc.bottom, Some(mem), 0, 0, SRCCOPY);
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn rgb(hex: &str, fallback: u32) -> COLORREF {
    let h = hex.trim_start_matches('#');
    match u32::from_str_radix(h, 16) {
        Ok(v) if h.len() == 6 => {
            let (r, g, b) = ((v >> 16) & 255, (v >> 8) & 255, v & 255);
            // never produce the transparent key colour
            let c = r | (g << 8) | (b << 16);
            COLORREF(if c == KEY.0 { 0x0002_0002 } else { c })
        }
        _ => COLORREF(fallback),
    }
}

unsafe fn dpi_scale() -> f32 {
    let dc = GetDC(None);
    let d = GetDeviceCaps(Some(dc), LOGPIXELSY);
    ReleaseDC(None, dc);
    if d > 0 { d as f32 / 96.0 } else { 1.0 }
}

unsafe fn font_named(px: i32, bold: bool, smooth: bool, family: &str) -> HFONT {
    let allowed = ["Segoe UI", "Bahnschrift", "Consolas", "Arial Black", "Verdana", "Impact", "Trebuchet MS"];
    let fam = if allowed.contains(&family) { family } else { "Segoe UI" };
    let mut name = wide(fam);
    name.push(0);
    CreateFontW(
        -px.max(6),
        0,
        0,
        0,
        if bold { 700 } else { 500 },
        0,
        0,
        0,
        DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS,
        CLIP_DEFAULT_PRECIS,
        if smooth { CLEARTYPE_QUALITY } else { NONANTIALIASED_QUALITY },
        0,
        PCWSTR(name.as_ptr()),
    )
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

unsafe fn text_size(dc: HDC, s: &str) -> SIZE {
    let mut sz = SIZE::default();
    let _ = GetTextExtentPoint32W(dc, &wide(s), &mut sz);
    sz
}

unsafe fn place(hwnd: HWND, pos: &str, ox: i32, oy: i32, w: i32, h: i32, opacity: u8) {
    let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
    let x = match pos {
        "top_right" | "bottom_right" => sw - w - ox,
        "top_center" | "bottom_center" => (sw - w) / 2 + ox,
        _ => ox,
    };
    let y = if pos.starts_with("bottom") { sh - h - oy } else { oy };
    let alpha = (opacity.clamp(20, 100) as u32 * 255 / 100) as u8;
    let _ = SetLayeredWindowAttributes(hwnd, KEY, alpha, LWA_COLORKEY | LWA_ALPHA);
    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
}

/// Timer: refreshes data and visibility. Fast (33 ms) only while the keyboard overlay is shown.
unsafe fn tick() {
    let Some(st) = V.with(|v| v.borrow().st.clone()) else { return };
    let (ocfg, icfg) = {
        let c = st.cfg.lock().unwrap();
        (c.overlay.clone(), c.input_overlay.clone())
    };
    let in_game = !st.running_games.lock().unwrap().is_empty() || st.rp_session.lock().unwrap().is_some();
    let show_stats = ocfg.enabled && !HIDE_STATS.load(Ordering::Relaxed) && (!ocfg.only_in_game || in_game);
    let show_input = icfg.enabled && !HIDE_INPUT.load(Ordering::Relaxed) && (icfg.show_keyboard || icfg.show_mouse);

    let (stats_hwnd, input_hwnd, tick_n, interval) = V.with(|v| {
        let mut v = v.borrow_mut();
        v.tick = v.tick.wrapping_add(1);
        (v.stats_hwnd, v.input_hwnd, v.tick, v.interval)
    });

    // keyboard / mouse: poll every tick, redraw only on change
    if show_input {
        let key = format!("{}|{}|{}|{}|{}", crate::lang::code(), icfg.layout, icfg.iso, icfg.show_keyboard, icfg.show_mouse);
        let rebuild = V.with(|v| v.borrow().caps_key != key);
        if rebuild {
            let (caps, w, h) = if icfg.show_keyboard { build_keyboard(&icfg.layout, icfg.iso) } else { (vec![], 0.0, 0.0) };
            V.with(|v| {
                let mut v = v.borrow_mut();
                v.caps = caps;
                v.kb_w = w;
                v.kb_h = h;
                v.caps_key = key;
            });
        }
        let mut changed = rebuild || V.with(|v| v.borrow().input_cfg.as_ref().map(|c| cfg_key_i(c) != cfg_key_i(&icfg)).unwrap_or(true));
        let mouse = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON, VK_XBUTTON1, VK_XBUTTON2].map(|k| GetAsyncKeyState(k.0 as i32) as u16 & 0x8000 != 0);
        V.with(|v| {
            let mut v = v.borrow_mut();
            for c in v.caps.iter_mut() {
                let d = GetAsyncKeyState(c.vk as i32) as u16 & 0x8000 != 0;
                if d != c.down {
                    if !d {
                        c.up_at = Some(std::time::Instant::now());
                    }
                    c.down = d;
                    changed = true;
                }
                if let Some(t) = c.up_at {
                    if t.elapsed().as_millis() as u32 <= icfg.fade_ms + 40 {
                        changed = true; // glow still fading
                    } else {
                        c.up_at = None;
                    }
                }
            }
            if v.mouse != mouse {
                v.mouse = mouse;
                changed = true;
            }
            v.input_cfg = Some(icfg.clone());
        });
        if icfg.rgb_mode == "wave" || (icfg.rgb_mode == "pressed" && V.with(|v| v.borrow().caps.iter().any(|c| c.down))) {
            changed = true; // animated colours
        }
        let shown = V.with(|v| v.borrow().input_shown);
        if changed || !shown || tick_n % 40 == 0 {
            let (w, h) = input_size(&icfg);
            place(input_hwnd, &icfg.position, icfg.offset_x, icfg.offset_y, w, h, icfg.opacity);
            let _ = InvalidateRect(Some(input_hwnd), None, false);
            V.with(|v| v.borrow_mut().input_shown = true);
        }
    } else if V.with(|v| v.borrow().input_shown) {
        let _ = ShowWindow(input_hwnd, SW_HIDE);
        V.with(|v| v.borrow_mut().input_shown = false);
    }

    // statistics: about 4 times per second
    let every = (250 / interval.max(1)).max(1);
    if show_stats && tick_n % every == 0 {
        let wants_fps = ocfg.items.iter().any(|i| i == "fps" || i == "frametime");
        let vendor = st.static_info.lock().unwrap().gpu_vendor.clone();
        if wants_fps && vendor == "amd" && tick_n % (every * 4) == 0 {
            let f = crate::adlx::current_fps().filter(|f| *f > 0);
            V.with(|v| v.borrow_mut().fps = f);
        }
        let fps = V.with(|v| v.borrow().fps);
        let lines = build_lines(&st, &ocfg, fps, vendor == "amd");
        let mem = CreateCompatibleDC(None);
        let scale = dpi_scale();
        let f = font_named((ocfg.font_size.clamp(9, 40) as f32 * scale) as i32, true, ocfg.background, &ocfg.font);
        let old = SelectObject(mem, f.into());
        let (pad, gap, spacing) = stats_metrics(&ocfg, scale);
        let lab = |l: &Line| if ocfg.show_labels { text_size(mem, &l.label).cx + gap / 2 } else { 0 };
        let (w, h) = if ocfg.layout == "horizontal" {
            let mut w = 0;
            let mut h = 0;
            for l in &lines {
                let b = text_size(mem, &l.value());
                w += lab(l) + b.cx + gap;
                h = h.max(b.cy);
            }
            (w - gap + pad * 2, h + pad * 2)
        } else {
            let lw = if ocfg.show_labels { lines.iter().map(|l| text_size(mem, &l.label).cx).max().unwrap_or(0) + gap } else { 0 };
            let vw = lines.iter().map(|l| text_size(mem, &l.value()).cx).max().unwrap_or(0);
            let lh = (text_size(mem, "Ag").cy as f32 * spacing) as i32;
            (lw + vw + pad * 2, lh * lines.len().max(1) as i32 + pad * 2)
        };
        SelectObject(mem, old);
        let _ = DeleteObject(f.into());
        let _ = DeleteDC(mem);
        V.with(|v| {
            let mut v = v.borrow_mut();
            v.lines = lines;
            v.stats_cfg = Some(ocfg.clone());
            v.stats_shown = true;
        });
        place(stats_hwnd, &ocfg.position, ocfg.offset_x, ocfg.offset_y, w.max(20), h.max(10), ocfg.opacity);
        let _ = InvalidateRect(Some(stats_hwnd), None, false);
    } else if show_stats && ocfg.rgb_mode != "off" {
        // animated colours between two data refreshes
        V.with(|v| v.borrow_mut().stats_cfg = Some(ocfg.clone()));
        let _ = InvalidateRect(Some(stats_hwnd), None, false);
    } else if !show_stats && V.with(|v| v.borrow().stats_shown) {
        let _ = ShowWindow(stats_hwnd, SW_HIDE);
        V.with(|v| v.borrow_mut().stats_shown = false);
    }

    let want = if show_input || (show_stats && ocfg.rgb_mode != "off") { 33 } else { 250 };
    if want != interval {
        SetTimer(Some(stats_hwnd), 1, want, None);
        V.with(|v| v.borrow_mut().interval = want);
    }
}

/// Padding, gap between label and value, and line height factor (same for measuring and painting).
fn stats_metrics(c: &OverlayCfg, scale: f32) -> (i32, i32, f32) {
    ((c.padding.min(40) as f32 * scale) as i32, (10.0 * scale) as i32, c.line_spacing.clamp(70, 250) as f32 / 100.0)
}

fn cfg_key_i(c: &InputOverlayCfg) -> String {
    format!(
        "{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}|{}",
        c.position, c.offset_x, c.offset_y, c.scale, c.key_color, c.pressed_color, c.text_color, c.opacity, c.rgb_mode, c.outline, c.fade_ms, c.rounded, c.font,
        c.key_gap, c.show_labels, c.text_scale, c.border_color, c.mouse_color
    )
}

fn build_lines(st: &AppState, c: &OverlayCfg, fps: Option<i32>, amd: bool) -> Vec<Line> {
    let s = st.snap.lock().unwrap();
    let pct = |v: Option<f64>| v.map(|x| format!("{x:.0} %")).unwrap_or_else(|| "—".into());
    let deg = |v: Option<f64>| v.map(|x| format!("{x:.0} °C")).unwrap_or_else(|| "—".into());
    let lvl = |v: Option<f64>, warm: f64, hot: f64| match v {
        Some(x) if x >= hot => 2,
        Some(x) if x >= warm => 1,
        _ => 0,
    };
    let mut out = vec![];
    for it in &c.items {
        let (label, value, alert) = match it.as_str() {
            "fps" => ("FPS", fps.map(|f| f.to_string()).unwrap_or_else(|| if amd { "—".into() } else { crate::lang::pick(["n/d", "n/a", "n/v", "n/d"]).into() }), 0),
            "frametime" => ("FPS", fps.map(|f| format!("{:.1} ms", 1000.0 / f as f64)).unwrap_or_else(|| "—".into()), 0),
            "gpu_load" => ("GPU", pct(s.gpu.load), 0),
            "gpu_temp" => ("GPU", deg(s.gpu.temp), lvl(s.gpu.temp, 80.0, 88.0)),
            "gpu_hotspot" => ("Hotspot", deg(s.gpu.hotspot), lvl(s.gpu.hotspot, 95.0, 105.0)),
            "gpu_power" => ("GPU", s.gpu.power.map(|p| format!("{p:.0} W")).unwrap_or_else(|| "—".into()), 0),
            "clock" => ("GPU", s.gpu.core_clock.map(|p| format!("{p:.0} MHz")).unwrap_or_else(|| "—".into()), 0),
            "vram" => (
                "VRAM",
                match (s.gpu.vram_used_mb, s.gpu.vram_total_mb) {
                    (Some(u), Some(t)) if t > 0.0 => format!("{:.1}/{:.0} {}", u / 1024.0, t / 1024.0, crate::lang::pick(["Go", "GB", "GB", "GB"])),
                    (Some(u), _) => format!("{:.1} {}", u / 1024.0, crate::lang::pick(["Go", "GB", "GB", "GB"])),
                    _ => "—".into(),
                },
                match (s.gpu.vram_used_mb, s.gpu.vram_total_mb) {
                    (Some(u), Some(t)) if t > 0.0 => lvl(Some(u / t * 100.0), 85.0, 95.0),
                    _ => 0,
                },
            ),
            "cpu_load" => ("CPU", format!("{:.0} %", s.cpu.load), 0),
            "cpu_temp" => ("CPU", deg(s.cpu.temp), lvl(s.cpu.temp, 85.0, 95.0)),
            "ram" => ("RAM", format!("{:.0} %", s.ram.percent), lvl(Some(s.ram.percent), 85.0, 95.0)),
            "time" => (crate::lang::pick(["Heure", "Time", "Zeit", "Hora"]), chrono::Local::now().format("%H:%M").to_string(), 0),
            _ => continue,
        };
        let alert = if c.alert_colors { alert } else { 0 };
        let label = c.labels.get(label).map(|s| s.trim()).filter(|s| !s.is_empty()).map(|s| s.chars().take(16).collect::<String>()).unwrap_or_else(|| label.to_string());
        let label = label.as_str();
        // values of the same component share one line (GPU 97 %  66 °C  180 W)
        match out.iter_mut().find(|l: &&mut Line| l.label == label) {
            Some(l) => l.parts.push((value, alert)),
            None => out.push(Line { label: label.into(), parts: vec![(value, alert)] }),
        }
    }
    out
}

unsafe fn fill_round(dc: HDC, r: RECT, radius: i32, color: COLORREF) {
    let b = CreateSolidBrush(color);
    let p = CreatePen(PS_SOLID, 1, color);
    let ob = SelectObject(dc, b.into());
    let op = SelectObject(dc, p.into());
    let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, radius, radius);
    SelectObject(dc, ob);
    SelectObject(dc, op);
    let _ = DeleteObject(b.into());
    let _ = DeleteObject(p.into());
}

unsafe fn fill(dc: HDC, r: RECT, color: COLORREF) {
    let b = CreateSolidBrush(color);
    FillRect(dc, &r, b);
    let _ = DeleteObject(b.into());
}

unsafe fn draw_text(dc: HDC, s: &str, mut r: RECT, flags: DRAW_TEXT_FORMAT) {
    let mut w = wide(s);
    DrawTextW(dc, &mut w, &mut r, flags | DT_NOPREFIX);
}

unsafe fn paint_stats(v: &View, dc: HDC, rc: RECT) {
    let Some(c) = &v.stats_cfg else { return };
    fill(dc, rc, KEY);
    let scale = dpi_scale();
    let radius = (c.radius.min(40) as f32 * 2.0 * scale) as i32;
    if c.background {
        fill_round(dc, rc, radius, rgb(&c.bg_color, 0x0021_1711));
        if c.border && c.border_width > 0 {
            let col = if c.rgb_mode != "off" { hue(0.0) } else if !c.border_color.is_empty() { rgb(&c.border_color, 0x005C_3BFF) } else { rgb(&c.label_color, 0x005C_3BFF) };
            let pen = CreatePen(PS_SOLID, (c.border_width.min(10) as f32 * scale).max(1.0) as i32, col);
            let op = SelectObject(dc, pen.into());
            let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
            let _ = RoundRect(dc, rc.left + 1, rc.top + 1, rc.right - 1, rc.bottom - 1, radius, radius);
            SelectObject(dc, ob);
            SelectObject(dc, op);
            let _ = DeleteObject(pen.into());
        }
    }
    let f = font_named((c.font_size.clamp(9, 40) as f32 * scale) as i32, true, c.background, &c.font);
    let old = SelectObject(dc, f.into());
    SetBkMode(dc, TRANSPARENT);
    let (pad, gap, spacing) = stats_metrics(c, scale);
    let label_c = rgb(&c.label_color, 0x005C_3BFF);
    let (warm_c, hot_c) = (rgb(&c.warm_color, 0x000B_9EF5), rgb(&c.hot_color, 0x0044_44EF));
    let value_c = rgb(&c.color, 0x00FF_FFFF);
    let n = v.lines.len().max(1) as f32;
    let label_at = |i: usize| if c.rgb_mode != "off" { hue(i as f32 / n * 0.5) } else { label_c };
    let alert_c = |a: u8, i: usize| match a {
        2 => hot_c,
        1 => warm_c,
        _ if c.rgb_mode == "all" => hue(i as f32 / n * 0.5 + 0.08),
        _ => value_c,
    };
    // without background: dark outline so the text stays readable on any image
    let outlined = |s: &str, x: i32, y: i32, col: COLORREF| {
        let wv = wide(s);
        if !c.background && c.text_outline {
            SetTextColor(dc, COLORREF(0x0000_0000));
            for (dx, dy) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                let _ = TextOutW(dc, x + dx, y + dy, &wv);
            }
        }
        SetTextColor(dc, col);
        let _ = TextOutW(dc, x, y, &wv);
    };
    let sep = text_size(dc, "  ").cx;
    let values = |l: &Line, li: usize, mut x: i32, y: i32| {
        for (i, (t, a)) in l.parts.iter().enumerate() {
            if i > 0 {
                x += sep;
            }
            outlined(t, x, y, alert_c(*a, li));
            x += text_size(dc, t).cx;
        }
        x
    };
    if c.layout == "horizontal" {
        let mut x = pad;
        for (i, l) in v.lines.iter().enumerate() {
            if c.show_labels {
                outlined(&l.label, x, pad, label_at(i));
                x += text_size(dc, &l.label).cx + gap / 2;
            }
            x = values(l, i, x, pad) + gap;
        }
    } else {
        let lw = if c.show_labels { v.lines.iter().map(|l| text_size(dc, &l.label).cx).max().unwrap_or(0) + gap } else { 0 };
        let lh0 = text_size(dc, "Ag").cy;
        let lh = (lh0 as f32 * spacing) as i32;
        for (i, l) in v.lines.iter().enumerate() {
            let y = pad + i as i32 * lh + (lh - lh0) / 2;
            if c.show_labels {
                outlined(&l.label, pad, y, label_at(i));
            }
            values(l, i, pad + lw, y);
        }
    }
    SelectObject(dc, old);
    let _ = DeleteObject(f.into());
}

fn unit_px(c: &InputOverlayCfg) -> f32 {
    unsafe { 38.0 * c.scale.clamp(50, 200) as f32 / 100.0 * dpi_scale() }
}

fn input_size(c: &InputOverlayCfg) -> (i32, i32) {
    let (kw, kh) = V.with(|v| {
        let v = v.borrow();
        (v.kb_w, v.kb_h)
    });
    let u = unit_px(c);
    let pad = 4.0;
    let mut w = if c.show_keyboard { kw * u } else { 0.0 };
    let mut h = if c.show_keyboard { kh * u } else { 0.0 };
    if c.show_mouse {
        if c.show_keyboard {
            w += 0.4 * u;
        }
        w += 2.4 * u;
        h = h.max(3.6 * u);
    }
    ((w + pad * 2.0) as i32, (h + pad * 2.0) as i32)
}

unsafe fn paint_input(v: &View, dc: HDC, rc: RECT) {
    let Some(c) = &v.input_cfg else { return };
    fill(dc, rc, KEY);
    SetBkMode(dc, TRANSPARENT);
    let u = unit_px(c);
    let pad = 4.0;
    let key_c = rgb(&c.key_color, 0x0030_221E);
    let on_c = rgb(&c.pressed_color, 0x005C_3BFF);
    let text_c = rgb(&c.text_color, 0x00FF_FFFF);
    let m = (u * c.key_gap.min(30) as f32 / 100.0).max(1.0);
    let radius = if c.rounded { (u * 0.22) as i32 } else { 2 };
    let ts = c.text_scale.clamp(50, 200) as f32 / 100.0;
    let big = font_named((u * 0.34 * ts) as i32, true, true, &c.font);
    let small = font_named((u * 0.24 * ts) as i32, true, true, &c.font);
    let key_border = (!c.border_color.is_empty()).then(|| rgb(&c.border_color, 0x00FF_FFFF));
    let kw = v.kb_w.max(1.0);
    // colour of a key from its state and position (x in key units)
    let key_fill = |down: bool, up_at: Option<std::time::Instant>, x: f32| -> Option<COLORREF> {
        let pos = x / (kw + 3.0);
        let on = match c.rgb_mode.as_str() {
            "pressed" | "wave" => hue(pos),
            _ => on_c,
        };
        let idle = if c.rgb_mode == "wave" { blend(key_c, hue(pos), 0.45) } else { key_c };
        if down {
            return Some(if c.rgb_mode == "wave" { blend(on, COLORREF(0x00FF_FFFF), 0.35) } else { on });
        }
        if let (Some(t), true) = (up_at, c.fade_ms > 0) {
            let k = t.elapsed().as_millis() as f32 / c.fade_ms as f32;
            if k < 1.0 {
                return Some(blend(on, idle, k));
            }
        }
        if c.outline { None } else { Some(idle) }
    };
    let outline_c = |x: f32| if c.rgb_mode == "wave" { hue(x / (kw + 3.0)) } else if c.outline { on_c } else { key_c };
    let stroke = |r: RECT, rad: i32, col: COLORREF| {
        let pen = CreatePen(PS_SOLID, (u * 0.05).max(1.5) as i32, col);
        let op = SelectObject(dc, pen.into());
        let ob = SelectObject(dc, GetStockObject(NULL_BRUSH));
        let _ = RoundRect(dc, r.left, r.top, r.right, r.bottom, rad, rad);
        SelectObject(dc, ob);
        SelectObject(dc, op);
        let _ = DeleteObject(pen.into());
    };
    let paint_part = |r: RECT, rad: i32, down: bool, up_at: Option<std::time::Instant>, x: f32| -> Option<COLORREF> {
        let f = key_fill(down, up_at, x);
        match f {
            Some(col) => fill_round(dc, r, rad, col),
            None => stroke(r, rad, outline_c(x)),
        }
        f
    };
    let lum = |c: COLORREF| (c.0 & 255) as f32 * 0.3 + ((c.0 >> 8) & 255) as f32 * 0.59 + ((c.0 >> 16) & 255) as f32 * 0.11;
    let old = SelectObject(dc, big.into());
    SetTextColor(dc, text_c);
    if c.show_keyboard {
        for k in &v.caps {
            let r = RECT {
                left: (pad + k.x * u + m) as i32,
                top: (pad + k.y * u + m) as i32,
                right: (pad + (k.x + k.w) * u - m) as i32,
                bottom: (pad + (k.y + k.h) * u - m) as i32,
            };
            let fillc = paint_part(r, radius, k.down, k.up_at, k.x);
            // keep the label readable on a pressed key of a similar colour
            let tc = match fillc {
                Some(fc) if (lum(fc) - lum(text_c)).abs() < 90.0 => if lum(fc) > 128.0 { COLORREF(0x0010_1010) } else { COLORREF(0x00FF_FFFF) },
                _ => text_c,
            };
            SetTextColor(dc, tc);
            if let (Some(bc), Some(_)) = (key_border, fillc) {
                stroke(r, radius, bc);
            }
            if c.show_labels && !k.label.is_empty() {
                let fits = text_size(dc, &k.label).cx <= r.right - r.left - 4;
                if !fits {
                    SelectObject(dc, small.into());
                }
                draw_text(dc, &k.label, r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                if !fits {
                    SelectObject(dc, big.into());
                }
            }
        }
    }
    if c.show_mouse {
        let x0 = pad + if c.show_keyboard { v.kb_w * u + 0.4 * u } else { 0.0 };
        let (mw, mh) = (2.4 * u, 3.6 * u);
        let body = RECT { left: (x0 + 0.2 * u) as i32, top: pad as i32, right: (x0 + mw) as i32, bottom: (pad + mh) as i32 };
        let mx = v.kb_w + 1.5;
        if c.outline {
            stroke(body, (u * 1.0) as i32, outline_c(mx));
        } else {
            let mc = if c.mouse_color.is_empty() { key_c } else { rgb(&c.mouse_color, 0x0030_221E) };
            fill_round(dc, body, (u * 1.0) as i32, if c.rgb_mode == "wave" { blend(mc, hue(mx / (kw + 3.0)), 0.45) } else { mc });
        }
        let mid = (body.left + body.right) / 2;
        let top_h = (mh * 0.42) as i32;
        let half = |left: i32, right: i32, on: bool| {
            let r = RECT { left: left + m as i32, top: body.top + m as i32, right: right - m as i32, bottom: body.top + top_h };
            match key_fill(on, None, mx) {
                Some(col) if on => fill_round(dc, r, (u * 0.6) as i32, col),
                Some(col) => fill_round(dc, r, (u * 0.6) as i32, COLORREF(lighten(lighten(col.0)))),
                None => stroke(r, (u * 0.6) as i32, outline_c(mx)),
            }
        };
        half(body.left, mid, v.mouse[0]);
        half(mid, body.right, v.mouse[1]);
        let wheel = RECT { left: mid - (u * 0.14) as i32, top: body.top + (u * 0.35) as i32, right: mid + (u * 0.14) as i32, bottom: body.top + (u * 1.0) as i32 };
        let _ = paint_part(wheel, (u * 0.2) as i32, v.mouse[2], None, mx);
        // side buttons (X1 back, X2 forward)
        for (i, on) in [(1, v.mouse[4]), (0, v.mouse[3])] {
            let y = body.top + top_h + (u * 0.25) as i32 + i * (u * 0.55) as i32;
            let r = RECT { left: (x0) as i32, top: y, right: (x0 + 0.32 * u) as i32, bottom: y + (u * 0.45) as i32 };
            let _ = paint_part(r, (u * 0.15) as i32, on, None, mx);
        }
    }
    SelectObject(dc, old);
    let _ = DeleteObject(big.into());
    let _ = DeleteObject(small.into());
}

fn lighten(c: u32) -> u32 {
    let f = |s: u32| (((c >> s) & 255) + 22).min(255) << s;
    f(0) | f(8) | f(16)
}

// ---------------------------------------------------------------- keyboard layouts

#[derive(Clone, Copy)]
enum K {
    /// physical key by scan code: its label follows the Windows keyboard layout (AZERTY, QWERTY…)
    Sc(u16),
    /// fixed key: virtual-key code + label
    Vk(VIRTUAL_KEY, &'static str),
    Gap,
}

fn sc_label(sc: u16) -> String {
    if (0x02..=0x0B).contains(&sc) {
        return ((sc - 1) % 10).to_string();
    }
    let mut buf = [0u16; 32];
    let n = unsafe { GetKeyNameTextW((sc as i32) << 16, &mut buf) };
    let s = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
    if s.chars().count() <= 2 { s.to_uppercase() } else { String::new() }
}

fn sc_vk(sc: u16) -> u16 {
    unsafe { MapVirtualKeyW(sc as u32, MAPVK_VSC_TO_VK_EX) as u16 }
}

struct Builder {
    caps: Vec<Cap>,
}

impl Builder {
    fn row(&mut self, x0: f32, y: f32, keys: &[(K, f32)]) {
        let mut x = x0;
        for (k, w) in keys {
            match *k {
                K::Gap => {}
                K::Sc(sc) => self.caps.push(Cap { x, y, w: *w, h: 1.0, label: sc_label(sc), vk: sc_vk(sc), down: false, up_at: None }),
                K::Vk(vk, l) => self.caps.push(Cap { x, y, w: *w, h: 1.0, label: l.into(), vk: vk.0, down: false, up_at: None }),
            }
            x += w;
        }
    }
    fn tall(&mut self, x: f32, y: f32, w: f32, vk: VIRTUAL_KEY, label: &str) {
        self.caps.push(Cap { x, y, w, h: 2.0, label: crate::lang::key(label).into(), vk: vk.0, down: false, up_at: None });
    }
}

fn scs(r: std::ops::RangeInclusive<u16>) -> Vec<(K, f32)> {
    r.map(|s| (K::Sc(s), 1.0)).collect()
}

/// Returns the keys (positions in key units) and the keyboard size.
fn build_keyboard(layout: &str, iso: bool) -> (Vec<Cap>, f32, f32) {
    let mut b = Builder { caps: vec![] };
    if layout == "movement" {
        let mut r0 = vec![(K::Vk(VK_ESCAPE, "Échap"), 1.5)];
        r0.extend(scs(0x02..=0x05));
        b.row(0.0, 0.0, &r0);
        let mut r1 = vec![(K::Vk(VK_TAB, "Tab"), 1.5)];
        r1.extend(scs(0x10..=0x13));
        b.row(0.0, 1.0, &r1);
        let mut r2 = vec![(K::Vk(VK_LSHIFT, "Maj"), 1.75)];
        r2.extend(scs(0x1E..=0x21));
        b.row(0.0, 2.0, &r2);
        b.row(0.0, 3.0, &[(K::Vk(VK_LCONTROL, "Ctrl"), 1.5), (K::Vk(VK_SPACE, "Espace"), 4.25)]);
        return (b.caps, 5.75, 4.0);
    }
    let full = layout == "full";
    let with_fn = layout == "tkl" || full;
    let y0 = if with_fn { 1.25 } else { 0.0 };
    if with_fn {
        let mut f = vec![(K::Vk(VK_ESCAPE, "Échap"), 1.0), (K::Gap, 1.0)];
        let fk = [VK_F1, VK_F2, VK_F3, VK_F4, VK_F5, VK_F6, VK_F7, VK_F8, VK_F9, VK_F10, VK_F11, VK_F12];
        let names = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"];
        for i in 0..12 {
            if i == 4 || i == 8 {
                f.push((K::Gap, 0.5));
            }
            f.push((K::Vk(fk[i], names[i]), 1.0));
        }
        b.row(0.0, 0.0, &f);
        b.row(15.25, 0.0, &[(K::Vk(VK_SNAPSHOT, "Impr"), 1.0), (K::Vk(VK_SCROLL, "Défil"), 1.0), (K::Vk(VK_PAUSE, "Pause"), 1.0)]);
    }
    // main block (15 units wide)
    let mut r1 = vec![(K::Sc(0x29), 1.0)];
    r1.extend(scs(0x02..=0x0D));
    r1.push((K::Vk(VK_BACK, "Retour"), 2.0));
    b.row(0.0, y0, &r1);
    let mut r2 = vec![(K::Vk(VK_TAB, "Tab"), 1.5)];
    r2.extend(scs(0x10..=0x1B));
    r2.push(if iso { (K::Vk(VK_RETURN, "Entrée"), 1.5) } else { (K::Sc(0x2B), 1.5) });
    b.row(0.0, y0 + 1.0, &r2);
    let mut r3 = vec![(K::Vk(VK_CAPITAL, "Verr Maj"), 1.75)];
    r3.extend(scs(0x1E..=0x28));
    if iso {
        r3.push((K::Sc(0x2B), 1.0));
        r3.push((K::Vk(VK_RETURN, ""), 1.25));
    } else {
        r3.push((K::Vk(VK_RETURN, "Entrée"), 2.25));
    }
    b.row(0.0, y0 + 2.0, &r3);
    let mut r4 = if iso { vec![(K::Vk(VK_LSHIFT, "Maj"), 1.25), (K::Sc(0x56), 1.0)] } else { vec![(K::Vk(VK_LSHIFT, "Maj"), 2.25)] };
    r4.extend(scs(0x2C..=0x35));
    r4.push((K::Vk(VK_RSHIFT, "Maj"), 2.75));
    b.row(0.0, y0 + 3.0, &r4);
    b.row(
        0.0,
        y0 + 4.0,
        &[
            (K::Vk(VK_LCONTROL, "Ctrl"), 1.25),
            (K::Vk(VK_LWIN, "Win"), 1.25),
            (K::Vk(VK_LMENU, "Alt"), 1.25),
            (K::Vk(VK_SPACE, ""), 6.25),
            (K::Vk(VK_RMENU, "Alt Gr"), 1.25),
            (K::Vk(VK_RWIN, "Win"), 1.25),
            (K::Vk(VK_APPS, "Menu"), 1.25),
            (K::Vk(VK_RCONTROL, "Ctrl"), 1.25),
        ],
    );
    let mut width = 15.0;
    if with_fn {
        let x = 15.25;
        b.row(x, y0, &[(K::Vk(VK_INSERT, "Inser"), 1.0), (K::Vk(VK_HOME, "Début"), 1.0), (K::Vk(VK_PRIOR, "Pg↑"), 1.0)]);
        b.row(x, y0 + 1.0, &[(K::Vk(VK_DELETE, "Suppr"), 1.0), (K::Vk(VK_END, "Fin"), 1.0), (K::Vk(VK_NEXT, "Pg↓"), 1.0)]);
        b.row(x, y0 + 3.0, &[(K::Gap, 1.0), (K::Vk(VK_UP, "↑"), 1.0)]);
        b.row(x, y0 + 4.0, &[(K::Vk(VK_LEFT, "←"), 1.0), (K::Vk(VK_DOWN, "↓"), 1.0), (K::Vk(VK_RIGHT, "→"), 1.0)]);
        width = 18.25;
    }
    if full {
        let x = 18.5;
        b.row(x, y0, &[(K::Vk(VK_NUMLOCK, "Verr"), 1.0), (K::Vk(VK_DIVIDE, "/"), 1.0), (K::Vk(VK_MULTIPLY, "*"), 1.0), (K::Vk(VK_SUBTRACT, "-"), 1.0)]);
        b.row(x, y0 + 1.0, &[(K::Vk(VK_NUMPAD7, "7"), 1.0), (K::Vk(VK_NUMPAD8, "8"), 1.0), (K::Vk(VK_NUMPAD9, "9"), 1.0)]);
        b.tall(x + 3.0, y0 + 1.0, 1.0, VK_ADD, "+");
        b.row(x, y0 + 2.0, &[(K::Vk(VK_NUMPAD4, "4"), 1.0), (K::Vk(VK_NUMPAD5, "5"), 1.0), (K::Vk(VK_NUMPAD6, "6"), 1.0)]);
        b.row(x, y0 + 3.0, &[(K::Vk(VK_NUMPAD1, "1"), 1.0), (K::Vk(VK_NUMPAD2, "2"), 1.0), (K::Vk(VK_NUMPAD3, "3"), 1.0)]);
        b.tall(x + 3.0, y0 + 3.0, 1.0, VK_RETURN, "Ent");
        b.row(x, y0 + 4.0, &[(K::Vk(VK_NUMPAD0, "0"), 2.0), (K::Vk(VK_DECIMAL, "."), 1.0)]);
        width = 22.5;
    }
    (b.caps, width, y0 + 5.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_have_expected_sizes() {
        for (l, n) in [("movement", 17), ("60", 63), ("tkl", 63 + 13 + 13), ("full", 63 + 13 + 13 + 17)] {
            let (caps, w, _) = build_keyboard(l, true);
            assert_eq!(caps.len(), n, "{l}");
            // no key may go past the declared width
            assert!(caps.iter().all(|c| c.x + c.w <= w + 0.001), "{l}");
        }
        // ANSI: no key left of Z/W and a one-piece Enter
        assert_eq!(build_keyboard("60", false).0.len(), 61);
    }

    #[test]
    fn colours_parse_and_avoid_the_key() {
        assert_eq!(rgb("#FF0000", 0).0, 0x0000_00FF);
        assert_eq!(rgb("#010001", 0).0, 0x0002_0002);
        assert_eq!(rgb("bad", 7).0, 7);
    }
}
