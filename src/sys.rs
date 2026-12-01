//! Funções Win32 finas: estatísticas, janelas, lançar apps, volume, taskbar do Windows.

use std::{
    ffi::c_void,
    mem::size_of,
    sync::atomic::{AtomicBool, Ordering},
};
use windows::{
    core::{w, PCWSTR, PWSTR},
    Win32::{
        Foundation::*,
        System::{
            Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS},
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::*,
        },
        UI::{
            Input::KeyboardAndMouse::*,
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
};

// ---------- instância única ----------
pub fn already_running() -> bool {
    unsafe {
        match CreateMutexW(None, true, w!("Local\\VinovimTaskbarSingleInstance")) {
            Ok(_h) => GetLastError() == ERROR_ALREADY_EXISTS,
            Err(_) => false,
        }
    }
}

// ---------- estatísticas ----------
fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

/// (idle, total) acumulados; usa a diferença entre duas amostras.
pub fn cpu_sample() -> Option<(u64, u64)> {
    unsafe {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).ok()?;
        Some((ft(i), ft(k) + ft(u)))
    }
}

pub fn ram_percent() -> u32 {
    unsafe {
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        if GlobalMemoryStatusEx(&mut m).is_ok() { m.dwMemoryLoad } else { 0 }
    }
}

/// (percentagem 0-100 ou -1 se não houver bateria, ligado à corrente)
pub fn battery() -> (i32, bool) {
    unsafe {
        let mut s = SYSTEM_POWER_STATUS::default();
        if GetSystemPowerStatus(&mut s).is_err() {
            return (-1, false);
        }
        let pct = if s.BatteryLifePercent == 255 { -1 } else { s.BatteryLifePercent as i32 };
        (pct, s.ACLineStatus == 1)
    }
}

/// Jogo/vídeo em ecrã inteiro?
pub fn fullscreen_busy() -> bool {
    unsafe { SHQueryUserNotificationState().map(|s| s.0 == 2 || s.0 == 3).unwrap_or(false) }
}

// ---------- janelas abertas ----------
pub fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(|c| c.to_lowercase()).collect()
}

pub fn name_match(a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    a.len() >= 3 && b.len() >= 3 && (a.contains(&b) || b.contains(&a))
}

unsafe extern "system" fn enum_cb(h: HWND, lp: LPARAM) -> BOOL {
    let v = &mut *(lp.0 as *mut Vec<(isize, String, String)>);
    if !IsWindowVisible(h).as_bool() || GetWindowTextLengthW(h) == 0 {
        return TRUE;
    }
    if (GetWindowLongPtrW(h, GWL_EXSTYLE) as u32) & WS_EX_TOOLWINDOW.0 != 0 {
        return TRUE;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if pid == std::process::id() {
        return TRUE;
    }
    if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
        let mut buf = [0u16; 520];
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).is_ok() {
            let path = String::from_utf16_lossy(&buf[..len as usize]);
            let stem = std::path::Path::new(&path)
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            v.push((h.0 as isize, stem, path.clone()));
        }
        let _ = CloseHandle(p);
    }
    TRUE
}

/// (hwnd, nome do exe sem extensão) das janelas "de aplicação" visíveis.
pub fn windows_list() -> Vec<(isize, String, String)> {
    let mut v: Vec<(isize, String, String)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(enum_cb), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

pub fn focus_by_name(name: &str) -> bool {
    for (h, stem, _) in windows_list() {
        if name_match(name, &stem) {
            unsafe {
                let hwnd = HWND(h as *mut c_void);
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(hwnd);
            }
            return true;
        }
    }
    false
}

// ---------- lançar ----------
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

pub fn shell_open(target: &str, args: Option<&str>) {
    let t = wide(target);
    let a = args.map(wide);
    unsafe {
        ShellExecuteW(
            HWND::default(),
            w!("open"),
            PCWSTR(t.as_ptr()),
            a.as_ref().map(|a| PCWSTR(a.as_ptr())).unwrap_or(PCWSTR::null()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// Toque na tecla Windows (abre o Menu Iniciar).
pub fn press_start() {
    unsafe {
        keybd_event(0x5B, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(0x5B, 0, KEYEVENT_UP, 0);
    }
}
const KEYEVENT_UP: KEYBD_EVENT_FLAGS = KEYBD_EVENT_FLAGS(2);

// ---------- volume (teclas multimédia: zero COM, zero dependências) ----------
fn tap(vk: u8) {
    unsafe {
        keybd_event(vk, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(vk, 0, KEYEVENT_UP, 0);
    }
}
pub fn volume(cmd: &str, n: u32) {
    match cmd {
        "up" => tap(0xAF),
        "down" => tap(0xAE),
        "mute" => tap(0xAD),
        "set" => {
            // cada toque = 2%; desce tudo e sobe até ao valor
            for _ in 0..50 {
                tap(0xAE);
            }
            for _ in 0..(n.min(100) / 2) {
                tap(0xAF);
            }
        }
        _ => {}
    }
}

// ---------- taskbar do Windows (auto-ocultar; nunca modifica nada de forma permanente) ----------
static ORIGINAL_AUTOHIDE: AtomicBool = AtomicBool::new(false);
static KEEP_HIDDEN: AtomicBool = AtomicBool::new(false);

fn tray() -> Option<HWND> {
    unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()).ok() }
}

pub fn taskbar_remember() {
    unsafe {
        if let Some(h) = tray() {
            let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() };
            let st = SHAppBarMessage(ABM_GETSTATE, &mut d) as u32;
            ORIGINAL_AUTOHIDE.store(st & ABS_AUTOHIDE != 0, Ordering::SeqCst);
        }
    }
}

pub fn taskbar_autohide(on: bool) {
    unsafe {
        if let Some(h) = tray() {
            let mut d = APPBARDATA { cbSize: size_of::<APPBARDATA>() as u32, hWnd: h, ..Default::default() };
            let cur = SHAppBarMessage(ABM_GETSTATE, &mut d) as u32;
            let ns = if on { cur | ABS_AUTOHIDE } else { cur & !ABS_AUTOHIDE };
            d.lParam = LPARAM(ns as isize);
            SHAppBarMessage(ABM_SETSTATE, &mut d);
        }
    }
    // esconder a taskbar do Windows de vez (também nos monitores secundários)
    KEEP_HIDDEN.store(on, Ordering::SeqCst);
    taskbar_visible(!on);
}

/// Mostra/esconde as janelas da taskbar do Windows (Shell_TrayWnd e secundárias).
pub fn taskbar_visible(show: bool) {
    unsafe {
        for cls in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            if let Ok(h) = FindWindowW(cls, PCWSTR::null()) {
                let _ = ShowWindow(h, if show { SW_SHOW } else { SW_HIDE });
            }
        }
    }
}

pub fn taskbar_restore() {
    KEEP_HIDDEN.store(false, Ordering::SeqCst);
    taskbar_visible(true);
    taskbar_autohide(ORIGINAL_AUTOHIDE.load(Ordering::SeqCst));
    taskbar_visible(true);
}

/// Área de trabalho (left, top, right, bottom) em pixéis físicos.
pub fn work_area() -> Option<(i32, i32, i32, i32)> {
    unsafe {
        let mut r = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut r as *mut RECT as *mut c_void),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
        Some((r.left, r.top, r.right, r.bottom))
    }
}

// ---------- atalho global Alt+Espaço ----------
pub fn spawn_hotkey(f: impl Fn() + Send + 'static) {
    std::thread::spawn(move || unsafe {
        if RegisterHotKey(HWND::default(), 1, MOD_ALT | MOD_NOREPEAT, 0x20).is_err() {
            return;
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, HWND::default(), 0, 0).as_bool() {
            if m.message == WM_HOTKEY {
                f();
            }
        }
    });
}

/// O Windows volta a mostrar a taskbar (ex.: ao abrir o Iniciar). Volta a escondê-la.
pub fn taskbar_enforce() {
    if !KEEP_HIDDEN.load(Ordering::SeqCst) {
        return;
    }
    unsafe {
        for cls in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            if let Ok(h) = FindWindowW(cls, PCWSTR::null()) {
                if IsWindowVisible(h).as_bool() {
                    let _ = ShowWindow(h, SW_HIDE);
                }
            }
        }
    }
}

/// Iniciar com o Windows (chave Run do utilizador, via reg.exe sem janela).
pub fn autostart(on: bool) {
    use std::os::windows::process::CommandExt;
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    let mut c = std::process::Command::new("reg");
    if on {
        let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let val = format!("\"{}\"", exe);
        c.args(["add", key, "/v", "VinovimTaskbar", "/t", "REG_SZ", "/d", &val, "/f"]);
    } else {
        c.args(["delete", key, "/v", "VinovimTaskbar", "/f"]);
    }
    c.creation_flags(0x0800_0000);
    let _ = c.status();
}
