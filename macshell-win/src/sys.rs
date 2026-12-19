#![allow(non_snake_case, non_camel_case_types, dead_code)]
//! Small hand-written Win32 FFI layer. Everything unsafe lives here.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

// ---------------------------------------------------------------------------
// Raw structs
// ---------------------------------------------------------------------------

#[repr(C)]
struct Msg {
    hwnd: isize,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt_x: i32,
    pt_y: i32,
}

#[repr(C)]
struct SystemTime {
    year: u16,
    month: u16,
    dow: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    ms: u16,
}

#[repr(C)]
struct PowerStatus {
    ac: u8,
    flag: u8,
    percent: u8,
    sys: u8,
    life: u32,
    full: u32,
}

#[repr(C)]
struct ShFileInfoW {
    hicon: isize,
    iicon: i32,
    attrs: u32,
    display: [u16; 260],
    typ: [u16; 80],
}

#[repr(C)]
struct IconInfo {
    ficon: i32,
    xh: u32,
    yh: u32,
    mask: isize,
    color: isize,
}

#[repr(C)]
struct Bitmap {
    typ: i32,
    w: i32,
    h: i32,
    wbytes: i32,
    planes: u16,
    bpp: u16,
    bits: *mut c_void,
}

#[repr(C)]
struct BitmapInfo {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bpp: u16,
    comp: u32,
    img: u32,
    xp: i32,
    yp: i32,
    used: u32,
    imp: u32,
    quad: [u32; 1],
}

#[repr(C)]
struct AppBarData {
    size: u32,
    hwnd: isize,
    cb: u32,
    edge: u32,
    rc: [i32; 4],
    lparam: isize,
}

#[repr(C)]
struct AccentPolicy {
    state: i32,
    flags: i32,
    color: u32,
    anim: i32,
}

#[repr(C)]
struct Wcad {
    attr: i32,
    data: *mut c_void,
    size: usize,
}

// ---------------------------------------------------------------------------
// Raw functions
// ---------------------------------------------------------------------------

#[link(name = "user32")]
extern "system" {
    fn FindWindowW(class: *const u16, title: *const u16) -> isize;
    fn GetForegroundWindow() -> isize;
    fn GetWindowTextW(h: isize, buf: *mut u16, max: i32) -> i32;
    fn GetWindowThreadProcessId(h: isize, pid: *mut u32) -> u32;
    fn EnumWindows(cb: unsafe extern "system" fn(isize, isize) -> i32, l: isize) -> i32;
    fn IsWindowVisible(h: isize) -> i32;
    fn IsIconic(h: isize) -> i32;
    fn GetWindow(h: isize, cmd: u32) -> isize;
    fn GetWindowLongPtrW(h: isize, idx: i32) -> isize;
    fn ShowWindow(h: isize, cmd: i32) -> i32;
    fn SetForegroundWindow(h: isize) -> i32;
    fn SystemParametersInfoW(action: u32, p: u32, pv: *mut c_void, winini: u32) -> i32;
    fn RegisterHotKey(h: isize, id: i32, mods: u32, vk: u32) -> i32;
    fn GetMessageW(m: *mut Msg, h: isize, a: u32, b: u32) -> i32;
    fn SetWindowCompositionAttribute(h: isize, d: *mut Wcad) -> i32;
    fn GetDC(h: isize) -> isize;
    fn ReleaseDC(h: isize, dc: isize) -> i32;
    fn GetIconInfo(icon: isize, out: *mut IconInfo) -> i32;
    fn DestroyIcon(icon: isize) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
    fn QueryFullProcessImageNameW(h: isize, flags: u32, buf: *mut u16, size: *mut u32) -> i32;
    fn CloseHandle(h: isize) -> i32;
    fn GetLocalTime(t: *mut SystemTime);
    fn GetSystemPowerStatus(p: *mut PowerStatus) -> i32;
    fn GetCurrentProcessId() -> u32;
    fn CreateMutexW(attrs: *const c_void, owner: i32, name: *const u16) -> isize;
    fn GetLastError() -> u32;
}

#[link(name = "shell32")]
extern "system" {
    fn SHGetFileInfoW(path: *const u16, attrs: u32, sfi: *mut ShFileInfoW, cb: u32, flags: u32) -> usize;
    fn SHAppBarMessage(msg: u32, d: *mut AppBarData) -> usize;
}

#[link(name = "gdi32")]
extern "system" {
    fn GetObjectW(h: isize, cb: i32, pv: *mut c_void) -> i32;
    fn GetDIBits(dc: isize, bm: isize, start: u32, lines: u32, bits: *mut c_void, bi: *mut BitmapInfo, usage: u32) -> i32;
    fn DeleteObject(h: isize) -> i32;
}

#[link(name = "dwmapi")]
extern "system" {
    fn DwmSetWindowAttribute(h: isize, attr: u32, pv: *const c_void, cb: u32) -> i32;
    fn DwmGetWindowAttribute(h: isize, attr: u32, pv: *mut c_void, cb: u32) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegSetKeyValueW(key: isize, sub: *const u16, name: *const u16, typ: u32, data: *const c_void, cb: u32) -> i32;
    fn RegDeleteKeyValueW(key: isize, sub: *const u16, name: *const u16) -> i32;
}

// ---------------------------------------------------------------------------
// Time, battery
// ---------------------------------------------------------------------------

pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub dow: u16, // 0 = Sunday
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
}

pub fn local_time() -> LocalTime {
    unsafe {
        let mut t: SystemTime = zeroed();
        GetLocalTime(&mut t);
        LocalTime {
            year: t.year,
            month: t.month,
            dow: t.dow,
            day: t.day,
            hour: t.hour,
            minute: t.minute,
        }
    }
}

/// (percent, plugged in). None when there is no battery.
pub fn battery() -> Option<(u8, bool)> {
    unsafe {
        let mut p: PowerStatus = zeroed();
        if GetSystemPowerStatus(&mut p) == 0 {
            return None;
        }
        if p.flag == 128 || p.percent > 100 {
            return None;
        }
        Some((p.percent, p.ac == 1))
    }
}

// ---------------------------------------------------------------------------
// Windows / processes
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq)]
pub struct WinInfo {
    pub hwnd: isize,
    pub exe: String,
    pub title: String,
}

pub fn stem(p: &str) -> String {
    let f = p.rsplit(['\\', '/']).next().unwrap_or(p);
    let s = f
        .strip_suffix(".exe")
        .or_else(|| f.strip_suffix(".EXE"))
        .unwrap_or(f);
    let mut c = s.chars();
    match c.next() {
        Some(first) => first.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

unsafe fn window_title(h: isize) -> String {
    let mut b = [0u16; 512];
    let n = GetWindowTextW(h, b.as_mut_ptr(), 512);
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

unsafe fn exe_of(pid: u32) -> Option<String> {
    let h = OpenProcess(0x1000, 0, pid); // PROCESS_QUERY_LIMITED_INFORMATION
    if h == 0 {
        return None;
    }
    let mut buf = [0u16; 1024];
    let mut n = 1024u32;
    let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut n);
    CloseHandle(h);
    if ok == 0 {
        None
    } else {
        Some(String::from_utf16_lossy(&buf[..n as usize]))
    }
}

unsafe extern "system" fn enum_cb(h: isize, l: isize) -> i32 {
    let out = &mut *(l as *mut Vec<WinInfo>);
    if IsWindowVisible(h) == 0 {
        return 1;
    }
    if GetWindowLongPtrW(h, -20) & 0x80 != 0 {
        return 1; // WS_EX_TOOLWINDOW
    }
    if GetWindow(h, 4) != 0 {
        return 1; // has an owner
    }
    let mut cloaked: u32 = 0;
    DwmGetWindowAttribute(h, 14, &mut cloaked as *mut u32 as *mut c_void, 4);
    if cloaked != 0 {
        return 1;
    }
    let title = window_title(h);
    if title.is_empty() || title == "Program Manager" {
        return 1;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, &mut pid);
    if pid == 0 || pid == GetCurrentProcessId() {
        return 1;
    }
    if let Some(exe) = exe_of(pid) {
        out.push(WinInfo { hwnd: h, exe, title });
    }
    1
}

pub fn list_windows() -> Vec<WinInfo> {
    let mut v: Vec<WinInfo> = Vec::new();
    unsafe {
        EnumWindows(enum_cb, &mut v as *mut Vec<WinInfo> as isize);
    }
    v
}

/// Name of the app that owns the foreground window (None if it is us).
pub fn foreground_app() -> Option<String> {
    unsafe {
        let h = GetForegroundWindow();
        if h == 0 {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        exe_of(pid).map(|e| stem(&e))
    }
}

pub fn activate(hwnd: isize) {
    unsafe {
        if IsIconic(hwnd) != 0 {
            ShowWindow(hwnd, 9); // SW_RESTORE
        }
        SetForegroundWindow(hwnd);
    }
}

/// Open an exe, a .lnk, a folder or a URL the same way "Run" would.
pub fn launch(target: &str) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("cmd")
        .raw_arg(format!("/C start \"\" \"{}\"", target))
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .spawn();
}

// ---------------------------------------------------------------------------
// Icons
// ---------------------------------------------------------------------------

/// Large (32x32) shell icon of a file as straight RGBA.
pub fn icon_rgba(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let wp = wide(path);
        let mut sfi: ShFileInfoW = zeroed();
        let r = SHGetFileInfoW(wp.as_ptr(), 0, &mut sfi, size_of::<ShFileInfoW>() as u32, 0x100); // SHGFI_ICON
        if r == 0 || sfi.hicon == 0 {
            return None;
        }
        let mut ii: IconInfo = zeroed();
        if GetIconInfo(sfi.hicon, &mut ii) == 0 {
            DestroyIcon(sfi.hicon);
            return None;
        }

        let out = (|| -> Option<(u32, u32, Vec<u8>)> {
            if ii.color == 0 {
                return None;
            }
            let mut bm: Bitmap = zeroed();
            GetObjectW(ii.color, size_of::<Bitmap>() as i32, &mut bm as *mut Bitmap as *mut c_void);
            let (w, h) = (bm.w, bm.h);
            if w <= 0 || h <= 0 || w > 512 || h > 512 {
                return None;
            }

            let mk_info = || {
                let mut bi: BitmapInfo = zeroed();
                bi.size = 40;
                bi.w = w;
                bi.h = -h; // top-down
                bi.planes = 1;
                bi.bpp = 32;
                bi
            };

            let mut px = vec![0u8; (w * h * 4) as usize];
            let dc = GetDC(0);
            let mut bi = mk_info();
            let n = GetDIBits(dc, ii.color, 0, h as u32, px.as_mut_ptr() as *mut c_void, &mut bi, 0);
            if n == 0 {
                ReleaseDC(0, dc);
                return None;
            }

            let has_alpha = px.chunks(4).any(|c| c[3] != 0);
            if !has_alpha {
                // Old-style icon: use the 1-bit mask for transparency.
                let mut got_mask = false;
                if ii.mask != 0 {
                    let mut mk = vec![0u8; (w * h * 4) as usize];
                    let mut bi2 = mk_info();
                    if GetDIBits(dc, ii.mask, 0, h as u32, mk.as_mut_ptr() as *mut c_void, &mut bi2, 0) != 0 {
                        for (p, m) in px.chunks_mut(4).zip(mk.chunks(4)) {
                            p[3] = if m[0] == 0 { 255 } else { 0 };
                        }
                        got_mask = true;
                    }
                }
                if !got_mask {
                    for p in px.chunks_mut(4) {
                        p[3] = 255;
                    }
                }
            }
            ReleaseDC(0, dc);

            for p in px.chunks_mut(4) {
                p.swap(0, 2); // BGRA -> RGBA
            }
            Some((w as u32, h as u32, px))
        })();

        DeleteObject(ii.color);
        DeleteObject(ii.mask);
        DestroyIcon(sfi.hicon);
        out
    }
}

// ---------------------------------------------------------------------------
// Glass (acrylic) + rounded corners
// ---------------------------------------------------------------------------

/// Apply acrylic blur to the window with this exact title. `tint` is 0xAABBGGRR.
/// Returns false while the window does not exist yet.
pub fn glass(title: &str, tint: u32, round: bool) -> bool {
    unsafe {
        let t = wide(title);
        let h = FindWindowW(std::ptr::null(), t.as_ptr());
        if h == 0 {
            return false;
        }
        let mut p = AccentPolicy { state: 4, flags: 2, color: tint, anim: 0 };
        let mut d = Wcad {
            attr: 19, // WCA_ACCENT_POLICY
            data: &mut p as *mut AccentPolicy as *mut c_void,
            size: size_of::<AccentPolicy>(),
        };
        SetWindowCompositionAttribute(h, &mut d);
        if round {
            let v: i32 = 2; // DWMWCP_ROUND (Windows 11)
            DwmSetWindowAttribute(h, 33, &v as *const i32 as *const c_void, 4);
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Work area + taskbar
// ---------------------------------------------------------------------------

pub fn data_dir() -> PathBuf {
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    let d = PathBuf::from(base).join("macshell");
    let _ = std::fs::create_dir_all(&d);
    d
}

fn state_file() -> PathBuf {
    data_dir().join("state.txt")
}

/// Reserve `top` / `bottom` pixels so maximised windows do not cover the bar and dock.
/// The original values are saved once so that `restore()` / `--reset` can undo this.
pub fn reserve(top: i32, bottom: i32, w: i32, h: i32, hide_taskbar: bool) {
    unsafe {
        let sf = state_file();
        if !sf.exists() {
            let mut r = [0i32; 4];
            SystemParametersInfoW(0x0030, 0, r.as_mut_ptr() as *mut c_void, 0); // SPI_GETWORKAREA
            let mut abd: AppBarData = zeroed();
            abd.size = size_of::<AppBarData>() as u32;
            let st = SHAppBarMessage(4, &mut abd); // ABM_GETSTATE
            let _ = std::fs::write(&sf, format!("{} {} {} {} {}", r[0], r[1], r[2], r[3], st));
        }
        if hide_taskbar {
            let mut abd: AppBarData = zeroed();
            abd.size = size_of::<AppBarData>() as u32;
            abd.lparam = 1; // ABS_AUTOHIDE
            SHAppBarMessage(0xA, &mut abd); // ABM_SETSTATE
        }
        let mut r = [0, top, w, (h - bottom).max(top + 1)];
        SystemParametersInfoW(0x002F, 0, r.as_mut_ptr() as *mut c_void, 0x3); // SPI_SETWORKAREA
    }
}

pub fn restore() {
    let sf = state_file();
    let Ok(s) = std::fs::read_to_string(&sf) else { return };
    let n: Vec<i64> = s.split_whitespace().filter_map(|x| x.parse().ok()).collect();
    if n.len() < 5 {
        let _ = std::fs::remove_file(&sf);
        return;
    }
    unsafe {
        let mut abd: AppBarData = zeroed();
        abd.size = size_of::<AppBarData>() as u32;
        abd.lparam = n[4] as isize;
        SHAppBarMessage(0xA, &mut abd);
        let mut r = [n[0] as i32, n[1] as i32, n[2] as i32, n[3] as i32];
        SystemParametersInfoW(0x002F, 0, r.as_mut_ptr() as *mut c_void, 0x3);
    }
    let _ = std::fs::remove_file(&sf);
}

// ---------------------------------------------------------------------------
// Global hotkeys, single instance, autostart
// ---------------------------------------------------------------------------

/// Registers Alt+Space (id 1, falls back to Ctrl+Alt+Space) and Ctrl+Alt+Q (id 2).
pub fn spawn_hotkeys(cb: Box<dyn Fn(u32) + Send>) {
    std::thread::spawn(move || unsafe {
        const NOREPEAT: u32 = 0x4000;
        if RegisterHotKey(0, 1, 0x1 | NOREPEAT, 0x20) == 0 {
            RegisterHotKey(0, 1, 0x1 | 0x2 | NOREPEAT, 0x20);
        }
        RegisterHotKey(0, 2, 0x1 | 0x2 | NOREPEAT, 0x51);
        let mut m: Msg = zeroed();
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            if m.message == 0x0312 {
                cb(m.wparam as u32);
            }
        }
    });
}

pub fn already_running() -> bool {
    unsafe {
        let n = wide("Local\\macshell-single-instance");
        let h = CreateMutexW(std::ptr::null(), 0, n.as_ptr());
        h != 0 && GetLastError() == 183 // ERROR_ALREADY_EXISTS
    }
}

pub fn set_autostart(on: bool) {
    unsafe {
        let hkcu = 0x8000_0001u32 as i32 as isize;
        let sub = wide("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
        let name = wide("macshell");
        if on {
            let exe = std::env::current_exe()
                .ok()
                .map(|p| format!("\"{}\"", p.display()))
                .unwrap_or_default();
            let d = wide(&exe);
            RegSetKeyValueW(hkcu, sub.as_ptr(), name.as_ptr(), 1, d.as_ptr() as *const c_void, (d.len() * 2) as u32);
        } else {
            RegDeleteKeyValueW(hkcu, sub.as_ptr(), name.as_ptr());
        }
    }
}
