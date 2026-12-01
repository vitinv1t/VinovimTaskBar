#![windows_subsystem = "windows"]
#[cfg(not(windows))]
compile_error!("VinovimTaskbar só compila para Windows.");

mod icon;
mod search;
mod sys;
mod util;

use std::{path::PathBuf, thread, time::Duration};
use tao::{
    dpi::{LogicalSize, PhysicalPosition},
    event::Event,
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    platform::windows::WindowBuilderExtWindows,
    window::WindowBuilder,
};
use util::json_str;
use wry::{WebViewBuilder, WebViewBuilderExtWindows};

enum Ev {
    Layout(f64, f64, bool),
    Js(String),
    Hotkey,
    Fullscreen(bool),
    Quit,
}

fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("VinovimTaskbar")
}

/// Apps afixados na taskbar do Windows (atalhos .lnk), usados como pins iniciais.
fn default_pins() -> Vec<String> {
    let Some(ad) = std::env::var_os("APPDATA") else { return vec![] };
    let dir = PathBuf::from(ad).join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar");
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x.eq_ignore_ascii_case("lnk")).unwrap_or(false))
                .map(|p| p.to_string_lossy().to_string())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

fn handle(body: &str, proxy: &EventLoopProxy<Ev>, cfg_path: &PathBuf) {
    let mut it = body.splitn(2, '|');
    let cmd = it.next().unwrap_or("");
    let rest = it.next().unwrap_or("").to_string();
    match cmd {
        "layout" => {
            let p: Vec<&str> = rest.split('|').collect();
            if p.len() >= 3 {
                if let (Ok(w), Ok(h)) = (p[0].parse::<f64>(), p[1].parse::<f64>()) {
                    let _ = proxy.send_event(Ev::Layout(w, h, p[2] == "top"));
                }
            }
        }
        "save" => {
            let _ = std::fs::create_dir_all(cfg_path.parent().unwrap());
            let _ = std::fs::write(cfg_path, rest);
        }
        "icons" => {
            let proxy = proxy.clone();
            thread::spawn(move || {
                let mut parts = vec![];
                for p in rest.split('\n').filter(|s| !s.is_empty()) {
                    if let Some(u) = icon::data_url(p) {
                        parts.push(format!("{}:{}", json_str(p), json_str(&u)));
                    }
                }
                let _ = proxy.send_event(Ev::Js(format!("window.__icons&&__icons({{{}}})", parts.join(","))));
            });
        }
        "search" => {
            let mut s = rest.splitn(2, '|');
            let id = s.next().unwrap_or("0").to_string();
            let q = s.next().unwrap_or("").to_string();
            let proxy = proxy.clone();
            thread::spawn(move || {
                let hits = search::search(&q);
                let items: Vec<String> = hits
                    .iter()
                    .map(|h| {
                        format!(
                            "{{n:{},p:{},k:{},s:{}}}",
                            json_str(&h.name),
                            json_str(&h.path),
                            json_str(h.kind),
                            json_str(&h.sub)
                        )
                    })
                    .collect();
                let _ = proxy.send_event(Ev::Js(format!("window.__results&&__results({},[{}])", json_str(&id), items.join(","))));
            });
        }
        "open" => {
            let mut s = rest.splitn(2, '|');
            let path = s.next().unwrap_or("").to_string();
            let name = s.next().unwrap_or("").to_string();
            thread::spawn(move || {
                if name.is_empty() || !sys::focus_by_name(&name) {
                    sys::shell_open(&path, None);
                }
            });
        }
        "run" => {
            let mut s = rest.splitn(2, '|');
            let file = s.next().unwrap_or("").to_string();
            let args = s.next().map(|a| a.to_string());
            thread::spawn(move || sys::shell_open(&file, args.as_deref()));
        }
        "vol" => {
            let mut s = rest.splitn(2, '|');
            let c = s.next().unwrap_or("").to_string();
            let n = s.next().and_then(|x| x.parse().ok()).unwrap_or(0);
            thread::spawn(move || sys::volume(&c, n));
        }
        "start" => sys::press_start(),
        "autostart" => {
            let on = rest == "1";
            thread::spawn(move || sys::autostart(on));
        }
        "taskbar" => sys::taskbar_autohide(rest == "1"),
        "quit" => {
            let _ = proxy.send_event(Ev::Quit);
        }
        _ => {}
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    if sys::already_running() {
        return Ok(());
    }
    let dir = data_dir();
    std::fs::create_dir_all(&dir)?;
    std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir.join("webview"));
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "00FFFFFF");
    let cfg_path = dir.join("config.json");

    sys::taskbar_remember();

    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    let proxy = event_loop.create_proxy();

    let window = WindowBuilder::new()
        .with_title("VinovimTaskbar")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top(true)
        .with_resizable(false)
        .with_skip_taskbar(true)
        .with_undecorated_shadow(false)
        .with_inner_size(LogicalSize::new(640.0, 140.0))
        .build(&event_loop)?;

    let cfg = std::fs::read_to_string(&cfg_path)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| s.starts_with('{'))
        .unwrap_or_else(|| "null".into());
    let pins: Vec<String> = default_pins().iter().map(|p| json_str(p)).collect();
    let init = format!("window.__CFG={};window.__DEFAULT_PINS=[{}];", cfg, pins.join(","));

    let ipc_proxy = proxy.clone();
    let ipc_cfg = cfg_path.clone();
    let webview = WebViewBuilder::new()
        .with_transparent(true)
        .with_background_color((0, 0, 0, 0))
        .with_devtools(false)
        .with_additional_browser_args(
            "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,Translate,msEdgeSignin \
             --disable-background-networking --disable-sync --disable-component-update \
             --disable-breakpad --no-first-run --renderer-process-limit=1",
        )
        .with_initialization_script(&init)
        .with_ipc_handler(move |req| handle(req.body(), &ipc_proxy, &ipc_cfg))
        .with_html(include_str!("../ui/index.html"))
        .build(&window)?;

    // Alt+Espaço
    let hp = proxy.clone();
    sys::spawn_hotkey(move || {
        let _ = hp.send_event(Ev::Hotkey);
    });

    // Mantém a taskbar do Windows escondida (o Windows mostra-a ao abrir o Iniciar)
    thread::spawn(|| loop {
        thread::sleep(Duration::from_millis(400));
        sys::taskbar_enforce();
    });

    // Estatísticas leves a cada 2 s (CPU/RAM/bateria/janelas abertas/ecrã inteiro)
    let sp = proxy.clone();
    thread::spawn(move || {
        let mut prev = sys::cpu_sample().unwrap_or((0, 0));
        let mut was_full = false;
        loop {
            thread::sleep(Duration::from_secs(2));
            let cur = sys::cpu_sample().unwrap_or(prev);
            let (di, dt) = (cur.0.saturating_sub(prev.0), cur.1.saturating_sub(prev.1));
            prev = cur;
            let cpu = if dt == 0 { 0 } else { (100 - (di * 100 / dt).min(100)) as u32 };
            let (bat, ac) = sys::battery();
            let mut seen = std::collections::HashSet::new();
            let mut stems: Vec<String> = Vec::new();
            for (_, stem, path) in sys::windows_list() {
                if seen.insert(stem.to_lowercase()) {
                    stems.push(format!("{{n:{},p:{}}}", json_str(&stem), json_str(&path)));
                }
            }
            let _ = sp.send_event(Ev::Js(format!(
                "window.__stats&&__stats({{cpu:{},ram:{},bat:{},ac:{},run:[{}]}})",
                cpu,
                sys::ram_percent(),
                bat,
                ac,
                stems.join(",")
            )));
            let full = sys::fullscreen_busy();
            if full != was_full {
                was_full = full;
                let _ = sp.send_event(Ev::Fullscreen(full));
            }
        }
    });

    event_loop.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        if let Event::UserEvent(ev) = event {
            match ev {
                Ev::Layout(w, h, top) => {
                    let sf = window.scale_factor();
                    window.set_inner_size(LogicalSize::new(w, h));
                    let (l, t, r, b) = sys::work_area().unwrap_or_else(|| {
                        let m = window.primary_monitor();
                        let (s, p) = m
                            .map(|m| (m.size(), m.position()))
                            .unwrap_or((tao::dpi::PhysicalSize::new(1920, 1080), PhysicalPosition::new(0, 0)));
                        (p.x, p.y, p.x + s.width as i32, p.y + s.height as i32)
                    });
                    let (pw, ph) = ((w * sf) as i32, (h * sf) as i32);
                    let x = l + ((r - l) - pw) / 2;
                    let y = if top { t } else { b - ph };
                    window.set_outer_position(PhysicalPosition::new(x, y));
                }
                Ev::Js(s) => {
                    let _ = webview.evaluate_script(&s);
                }
                Ev::Hotkey => {
                    window.set_focus();
                    let _ = webview.focus();
                    let _ = webview.evaluate_script("window.__toggle&&__toggle()");
                }
                Ev::Fullscreen(f) => window.set_visible(!f),
                Ev::Quit => {
                    sys::taskbar_restore();
                    *flow = ControlFlow::Exit;
                }
            }
        }
    });
}

fn main() {
    if let Err(e) = run() {
        let d = data_dir();
        let _ = std::fs::create_dir_all(&d);
        let _ = std::fs::write(d.join("error.log"), e.to_string());
    }
}
