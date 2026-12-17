//! Windows native platform backend (Win32 GDI/User32 capture & clipboard, DPAPI secrets, Explorer).

use crate::{
    CaptureBackend, CapturedFrame, ClipboardBackend, CredentialStoreBackend, MonitorInfo,
    PlatformError, SystemShellBackend,
};
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Prevents child processes (PowerShell, curl, etc.) from flashing a console window on Windows.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub struct WindowsBackend;

// ---------------------------------------------------------------------------
// Win32 FFI (user32, gdi32, kernel32)
// ---------------------------------------------------------------------------

const SM_CXSCREEN: i32 = 0;
const SM_CYSCREEN: i32 = 1;
const SM_XVIRTUALSCREEN: i32 = 76;
const SM_YVIRTUALSCREEN: i32 = 77;
const SM_CXVIRTUALSCREEN: i32 = 78;
const SM_CYVIRTUALSCREEN: i32 = 79;

const MONITORINFOF_PRIMARY: u32 = 1;
const SRCCOPY: u32 = 0x00CC_0020;
const CAPTUREBLT: u32 = 0x4000_0000;
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct MonitorInfoExW {
    cb_size: u32,
    rc_monitor: Rect,
    rc_work: Rect,
    dw_flags: u32,
    sz_device: [u16; 32],
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BitmapInfoHeader {
    bi_size: u32,
    bi_width: i32,
    bi_height: i32,
    bi_planes: u16,
    bi_bit_count: u16,
    bi_compression: u32,
    bi_size_image: u32,
    bi_x_pels_per_meter: i32,
    bi_y_pels_per_meter: i32,
    bi_clr_used: u32,
    bi_clr_important: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct BitmapInfo {
    bmi_header: BitmapInfoHeader,
    bmi_colors: [u32; 1],
}

type MonitorEnumProc = unsafe extern "system" fn(
    hmonitor: *mut c_void,
    hdc: *mut c_void,
    lprect: *mut Rect,
    dwdata: isize,
) -> i32;

#[link(name = "user32")]
unsafe extern "system" {
    fn GetSystemMetrics(n_index: i32) -> i32;
    fn GetDC(hwnd: *mut c_void) -> *mut c_void;
    fn ReleaseDC(hwnd: *mut c_void, hdc: *mut c_void) -> i32;
    fn EnumDisplayMonitors(
        hdc: *mut c_void,
        lprc_clip: *const Rect,
        lpfn_enum: MonitorEnumProc,
        dw_data: isize,
    ) -> i32;
    fn GetMonitorInfoW(hmonitor: *mut c_void, lpmi: *mut MonitorInfoExW) -> i32;
    fn GetForegroundWindow() -> *mut c_void;
    fn GetWindowRect(hwnd: *mut c_void, lp_rect: *mut Rect) -> i32;
    fn OpenClipboard(hwnd_new_owner: *mut c_void) -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(u_format: u32, h_mem: *mut c_void) -> *mut c_void;
    fn CloseClipboard() -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
    fn CreateCompatibleBitmap(hdc: *mut c_void, cx: i32, cy: i32) -> *mut c_void;
    fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
    fn BitBlt(
        hdc: *mut c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        hdc_src: *mut c_void,
        x1: i32,
        y1: i32,
        rop: u32,
    ) -> i32;
    fn GetDIBits(
        hdc: *mut c_void,
        hbm: *mut c_void,
        start: u32,
        c_lines: u32,
        lpv_bits: *mut c_void,
        lpbmi: *mut BitmapInfo,
        usage: u32,
    ) -> i32;
    fn DeleteObject(ho: *mut c_void) -> i32;
    fn DeleteDC(hdc: *mut c_void) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalAlloc(u_flags: u32, dw_bytes: usize) -> *mut c_void;
    fn GlobalLock(h_mem: *mut c_void) -> *mut c_void;
    fn GlobalUnlock(h_mem: *mut c_void) -> i32;
    fn GlobalFree(h_mem: *mut c_void) -> *mut c_void;
}

unsafe extern "system" fn enum_monitor_cb(
    hmonitor: *mut c_void,
    _hdc: *mut c_void,
    _lprect: *mut Rect,
    dw_data: isize,
) -> i32 {
    let list = unsafe { &mut *(dw_data as *mut Vec<MonitorInfo>) };
    let mut info = MonitorInfoExW {
        cb_size: std::mem::size_of::<MonitorInfoExW>() as u32,
        rc_monitor: Rect::default(),
        rc_work: Rect::default(),
        dw_flags: 0,
        sz_device: [0u16; 32],
    };
    if unsafe { GetMonitorInfoW(hmonitor, &mut info) } != 0 {
        let len = info
            .sz_device
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(info.sz_device.len());
        let name = String::from_utf16_lossy(&info.sz_device[..len]);
        let width = (info.rc_monitor.right - info.rc_monitor.left).max(1) as u32;
        let height = (info.rc_monitor.bottom - info.rc_monitor.top).max(1) as u32;
        let primary = (info.dw_flags & MONITORINFOF_PRIMARY) != 0;
        list.push(MonitorInfo {
            id: name.clone(),
            name,
            x: info.rc_monitor.left,
            y: info.rc_monitor.top,
            width,
            height,
            scale: 1.0,
            primary,
        });
    }
    1
}

/// Captures a desktop rectangle `(x, y, w, h)` in physical pixels via Win32 GDI `BitBlt`.
/// Zero child processes, zero console flashes, and respects the host process's DPI awareness.
fn gdi_capture_rect(x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError> {
    let w = w.max(1);
    let h = h.max(1);
    let byte_len = (w as usize)
        .checked_mul(h as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| PlatformError::Io("capture dimensions overflow".to_owned()))?;

    unsafe {
        let screen_dc = GetDC(std::ptr::null_mut());
        if screen_dc.is_null() {
            return Err(PlatformError::Unavailable("GetDC(NULL) failed".to_owned()));
        }
        let mem_dc = CreateCompatibleDC(screen_dc);
        if mem_dc.is_null() {
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return Err(PlatformError::Unavailable("CreateCompatibleDC failed".to_owned()));
        }
        let bmp = CreateCompatibleBitmap(screen_dc, w as i32, h as i32);
        if bmp.is_null() {
            DeleteDC(mem_dc);
            ReleaseDC(std::ptr::null_mut(), screen_dc);
            return Err(PlatformError::Unavailable("CreateCompatibleBitmap failed".to_owned()));
        }

        let old_obj = SelectObject(mem_dc, bmp);
        let blt_ok = BitBlt(
            mem_dc,
            0,
            0,
            w as i32,
            h as i32,
            screen_dc,
            x,
            y,
            SRCCOPY | CAPTUREBLT,
        );

        let mut buf = vec![0u8; byte_len];
        let mut bmi = BitmapInfo {
            bmi_header: BitmapInfoHeader {
                bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                bi_width: w as i32,
                // Negative height requests top-down DIB rows so row 0 is the top edge.
                bi_height: -(h as i32),
                bi_planes: 1,
                bi_bit_count: 32,
                bi_compression: BI_RGB,
                ..Default::default()
            },
            bmi_colors: [0],
        };

        let lines = if blt_ok != 0 {
            GetDIBits(
                mem_dc,
                bmp,
                0,
                h,
                buf.as_mut_ptr() as *mut c_void,
                &mut bmi,
                DIB_RGB_COLORS,
            )
        } else {
            0
        };

        SelectObject(mem_dc, old_obj);
        DeleteObject(bmp);
        DeleteDC(mem_dc);
        ReleaseDC(std::ptr::null_mut(), screen_dc);

        if blt_ok == 0 || lines == 0 {
            return Err(PlatformError::Io("Win32 GDI BitBlt/GetDIBits failed".to_owned()));
        }

        // Convert BGRA (with undefined GDI alpha byte) -> opaque RGBA8.
        for chunk in buf.chunks_exact_mut(4) {
            chunk.swap(0, 2);
            chunk[3] = 255;
        }

        Ok(CapturedFrame {
            width: w,
            height: h,
            rgba: buf,
        })
    }
}

fn run_ps(script: &str) -> Result<std::process::Output, PlatformError> {
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-WindowStyle",
            "Hidden",
            "-Command",
            script,
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| PlatformError::Unavailable(e.to_string()))
}

impl CaptureBackend for WindowsBackend {
    fn list_monitors(&self) -> Result<Vec<MonitorInfo>, PlatformError> {
        let mut monitors = Vec::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                enum_monitor_cb,
                (&mut monitors as *mut Vec<MonitorInfo>) as isize,
            );
        }
        if !monitors.is_empty() {
            return Ok(monitors);
        }
        let w = unsafe { GetSystemMetrics(SM_CXSCREEN) }.max(1) as u32;
        let h = unsafe { GetSystemMetrics(SM_CYSCREEN) }.max(1) as u32;
        Ok(vec![MonitorInfo {
            id: "DISPLAY1".to_owned(),
            name: "Primary Display".to_owned(),
            x: 0,
            y: 0,
            width: w,
            height: h,
            scale: 1.0,
            primary: true,
        }])
    }

    fn capture_screen(&self) -> Result<CapturedFrame, PlatformError> {
        let (x, y, w, h) = unsafe {
            let vx = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let vy = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let vw = GetSystemMetrics(SM_CXVIRTUALSCREEN);
            let vh = GetSystemMetrics(SM_CYVIRTUALSCREEN);
            if vw > 0 && vh > 0 {
                (vx, vy, vw as u32, vh as u32)
            } else {
                (
                    0,
                    0,
                    GetSystemMetrics(SM_CXSCREEN).max(1) as u32,
                    GetSystemMetrics(SM_CYSCREEN).max(1) as u32,
                )
            }
        };
        gdi_capture_rect(x, y, w, h)
            .or_else(|_| crate::headless::HeadlessBackend.capture_screen())
    }

    fn capture_region(&self, x: i32, y: i32, w: u32, h: u32) -> Result<CapturedFrame, PlatformError> {
        gdi_capture_rect(x, y, w, h)
            .or_else(|_| crate::headless::HeadlessBackend.capture_region(x, y, w, h))
    }

    fn capture_active_window(&self) -> Result<CapturedFrame, PlatformError> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if !hwnd.is_null() {
                let mut r = Rect::default();
                if GetWindowRect(hwnd, &mut r) != 0 {
                    let w = r.right - r.left;
                    let h = r.bottom - r.top;
                    if w > 0 && h > 0 {
                        if let Ok(frame) = gdi_capture_rect(r.left, r.top, w as u32, h as u32) {
                            return Ok(frame);
                        }
                    }
                }
            }
        }
        self.capture_screen()
    }
}

fn set_clipboard_bytes(format: u32, data: &[u8]) -> Result<(), PlatformError> {
    unsafe {
        let hmem = GlobalAlloc(GMEM_MOVEABLE, data.len());
        if hmem.is_null() {
            return Err(PlatformError::Io("GlobalAlloc failed".to_owned()));
        }
        let ptr = GlobalLock(hmem) as *mut u8;
        if ptr.is_null() {
            GlobalFree(hmem);
            return Err(PlatformError::Io("GlobalLock failed".to_owned()));
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        GlobalUnlock(hmem);

        if OpenClipboard(std::ptr::null_mut()) == 0 {
            GlobalFree(hmem);
            return Err(PlatformError::Unavailable("OpenClipboard failed".to_owned()));
        }
        EmptyClipboard();
        let res = SetClipboardData(format, hmem);
        CloseClipboard();
        if res.is_null() {
            GlobalFree(hmem);
            return Err(PlatformError::Io("SetClipboardData failed".to_owned()));
        }
        Ok(())
    }
}

impl ClipboardBackend for WindowsBackend {
    fn set_text(&self, text: &str) -> Result<(), PlatformError> {
        let mut utf16: Vec<u16> = text.encode_utf16().collect();
        utf16.push(0);
        let bytes = unsafe {
            std::slice::from_raw_parts(utf16.as_ptr() as *const u8, utf16.len() * 2)
        };
        set_clipboard_bytes(CF_UNICODETEXT, bytes)
    }

    fn set_image_png(&self, png_bytes: &[u8]) -> Result<(), PlatformError> {
        let img = image::load_from_memory(png_bytes)
            .map_err(|e| PlatformError::Io(e.to_string()))?
            .to_rgba8();
        let w = img.width();
        let h = img.height();
        let header_size = std::mem::size_of::<BitmapInfoHeader>();
        let pixel_bytes = (w as usize) * (h as usize) * 4;
        let mut dib = vec![0u8; header_size + pixel_bytes];

        let header = BitmapInfoHeader {
            bi_size: header_size as u32,
            bi_width: w as i32,
            // Positive height = standard bottom-up DIB for broad Windows clipboard compatibility.
            bi_height: h as i32,
            bi_planes: 1,
            bi_bit_count: 32,
            bi_compression: BI_RGB,
            bi_size_image: pixel_bytes as u32,
            ..Default::default()
        };
        unsafe {
            std::ptr::copy_nonoverlapping(
                (&header as *const BitmapInfoHeader) as *const u8,
                dib.as_mut_ptr(),
                header_size,
            );
        }

        let src = img.as_raw();
        let row_bytes = (w as usize) * 4;
        for y in 0..h as usize {
            let src_row = &src[y * row_bytes..(y + 1) * row_bytes];
            let dst_y = (h as usize) - 1 - y;
            let dst_row = &mut dib[header_size + dst_y * row_bytes..header_size + (dst_y + 1) * row_bytes];
            for (s, d) in src_row.chunks_exact(4).zip(dst_row.chunks_exact_mut(4)) {
                d[0] = s[2]; // B
                d[1] = s[1]; // G
                d[2] = s[0]; // R
                d[3] = s[3]; // A
            }
        }

        set_clipboard_bytes(CF_DIB, &dib)
    }
}

impl SystemShellBackend for WindowsBackend {
    fn reveal_in_file_manager(&self, path: &Path) -> Result<(), PlatformError> {
        Command::new("explorer")
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| PlatformError::Io(e.to_string()))?;
        Ok(())
    }

    fn notify(&self, _title: &str, _body: &str) -> Result<(), PlatformError> {
        Ok(())
    }
}

impl CredentialStoreBackend for WindowsBackend {
    fn set_secret(&self, key: &str, secret: &str) -> Result<(), PlatformError> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("XerahS")
            .join("secrets");
        let _ = std::fs::create_dir_all(&dir);
        let safe_key: String = key
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let file = dir.join(format!("{safe_key}.dpapi"));
        let path_str = file.display().to_string().replace('\'', "''");
        let sec_str = secret.replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Security; \
             $bytes = [System.Text.Encoding]::UTF8.GetBytes('{sec_str}'); \
             $enc = [System.Security.Cryptography.ProtectedData]::Protect($bytes, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser); \
             [System.IO.File]::WriteAllBytes('{path_str}', $enc)"
        );
        let out = run_ps(&script)?;
        if out.status.success() {
            Ok(())
        } else {
            Err(PlatformError::PermissionDenied("DPAPI protect failed".to_owned()))
        }
    }

    fn get_secret(&self, key: &str) -> Result<Option<String>, PlatformError> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("XerahS")
            .join("secrets");
        let safe_key: String = key
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let file = dir.join(format!("{safe_key}.dpapi"));
        if !file.exists() {
            return Ok(None);
        }
        let path_str = file.display().to_string().replace('\'', "''");
        let script = format!(
            "Add-Type -AssemblyName System.Security; \
             $enc = [System.IO.File]::ReadAllBytes('{path_str}'); \
             $dec = [System.Security.Cryptography.ProtectedData]::Unprotect($enc, $null, [System.Security.Cryptography.DataProtectionScope]::CurrentUser); \
             [System.Text.Encoding]::UTF8.GetString($dec)"
        );
        let out = run_ps(&script)?;
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim_end().to_owned();
            Ok((!s.is_empty()).then_some(s))
        } else {
            Ok(None)
        }
    }

    fn delete_secret(&self, key: &str) -> Result<(), PlatformError> {
        let dir = std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("XerahS")
            .join("secrets");
        let safe_key: String = key
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        let _ = std::fs::remove_file(dir.join(format!("{safe_key}.dpapi")));
        Ok(())
    }
}
