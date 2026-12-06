//! A click-through layered window, stacked immediately above Explorer's desktop.
use crate::{glow::Glow, store, theme::Theme};
use anyhow::{Context, Result, ensure};
use std::{
    fs, io,
    path::Path,
    process::Command,
    ptr::{null, null_mut},
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::*,
    },
    core::w,
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_SET_VALUE},
};

const CLASS: *const u16 = w!("WTE.DesktopGlow.1");
const READY: *const u16 = w!("WTE desktop glow");
const SETTINGS: &str = "desktop-glow.json";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const LOGIN_NAME: &str = "WTEDesktopGlow";

fn win_ok(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::last_os_error().into())
    }
}

fn set_login(exe: Option<&Path>) -> Result<()> {
    let user = RegKey::predef(HKEY_CURRENT_USER);
    if let Some(exe) = exe {
        let command = format!(r#""{}" --desktop-glow"#, exe.display());
        user.create_subkey(RUN)?.0.set_value(LOGIN_NAME, &command)?;
    } else {
        match user
            .open_subkey_with_flags(RUN, KEY_SET_VALUE)
            .and_then(|key| key.delete_value(LOGIN_NAME))
        {
            Err(e) if e.kind() == io::ErrorKind::NotFound => (),
            result => result?,
        }
    }
    Ok(())
}

fn stop() -> Result<bool> {
    unsafe {
        let hwnd = FindWindowW(CLASS, null());
        if hwnd.is_null() {
            return Ok(false);
        }
        win_ok(SendMessageTimeoutW(hwnd, WM_CLOSE, 0, 0, SMTO_ABORTIFHUNG, 3000, null_mut()) != 0)
            .context("Stop the running desktop glow")?;
        Ok(true)
    }
}

pub fn disable(root: &Path) -> Result<Option<String>> {
    let stopped = stop()?;
    let path = root.join(SETTINGS);
    if !stopped && !path.try_exists()? {
        return Ok(None);
    }
    set_login(None)?;
    match fs::remove_file(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => (),
        result => result?,
    }
    Ok(Some("Desktop glow switched off.".into()))
}

pub fn apply(root: &Path, theme: &Theme) -> Result<Option<String>> {
    if !theme.mouse_glow {
        return disable(root);
    }
    let exe = std::env::current_exe()?;
    stop()?;
    store::atomic_write(&root.join(SETTINGS), &serde_json::to_vec(&theme.glow)?)?;
    let start = || -> Result<()> {
        let mut child = Command::new(&exe).arg("--desktop-glow").spawn()?;
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            let mut pid = 0;
            unsafe {
                let hwnd = FindWindowW(CLASS, READY);
                if !hwnd.is_null() {
                    GetWindowThreadProcessId(hwnd, &mut pid);
                }
            }
            if pid == child.id() {
                break;
            }
            ensure!(
                child.try_wait()?.is_none(),
                "Desktop glow exited during startup."
            );
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                anyhow::bail!("Desktop glow did not start in time.");
            }
            thread::sleep(Duration::from_millis(25));
        }
        set_login(Some(&exe))
    };
    if let Err(error) = start() {
        disable(root).context("Clean up after desktop glow startup failed")?;
        return Err(error);
    }
    Ok(Some(
        "Desktop glow is active and will resume at Windows sign-in.".into(),
    ))
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            0
        }
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    }
}

// UpdateLayeredWindow copies the premultiplied BGRA bitmap once. Mouse movement
// only repositions the window and never decodes or rewrites the wallpaper.
fn upload(hwnd: HWND, glow: Glow) -> Result<()> {
    let radius = i32::from(glow.radius);
    let side = 2 * radius;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: side,
            biHeight: -side,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..Default::default()
        },
        ..Default::default()
    };
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        win_ok(!dc.is_null())?;
        let mut bits = null_mut();
        let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let result = (|| -> Result<()> {
            win_ok(!bitmap.is_null())?;
            let pixels =
                std::slice::from_raw_parts_mut(bits.cast::<[u8; 4]>(), (side * side) as usize);
            let [r, g, b] = glow.color;
            for (i, pixel) in pixels.iter_mut().enumerate() {
                let x = (i as i32 % side - radius) as f32 + 0.5;
                let y = (i as i32 / side - radius) as f32 + 0.5;
                let a = glow.alpha(x.hypot(y) / radius as f32);
                let tint = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
                *pixel = [tint(b), tint(g), tint(r), a];
            }
            let old = SelectObject(dc, bitmap);
            win_ok(!old.is_null())?;
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: 255,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let result = win_ok(
                UpdateLayeredWindow(
                    hwnd,
                    null_mut(),
                    null(),
                    &SIZE { cx: side, cy: side },
                    dc,
                    &POINT::default(),
                    0,
                    &blend,
                    ULW_ALPHA,
                ) != 0,
            );
            SelectObject(dc, old);
            result
        })();
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        DeleteDC(dc);
        result
    }
}

fn desktop_under(point: POINT) -> Option<HWND> {
    unsafe {
        let hit = WindowFromPoint(point);
        let shell = GetShellWindow();
        if !shell.is_null() && hit == shell {
            return Some(shell);
        }
        let root = GetAncestor(hit, GA_ROOT);
        if root.is_null() || shell.is_null() {
            return None;
        }
        if root == shell {
            return Some(root);
        }
        let mut shell_pid = 0;
        let mut pid = 0;
        GetWindowThreadProcessId(shell, &mut shell_pid);
        GetWindowThreadProcessId(root, &mut pid);
        let mut name = [0u16; 32];
        let count = GetClassNameW(root, name.as_mut_ptr(), name.len() as i32);
        (pid == shell_pid
            && name[..count as usize]
                .iter()
                .copied()
                .eq("WorkerW".encode_utf16()))
        .then_some(root)
    }
}

#[derive(Default)]
struct Motion {
    position: Option<[f32; 2]>,
    last_pixel: Option<(i32, i32)>,
}

impl Motion {
    fn tick(&mut self, hwnd: HWND, glow: Glow, seconds: f32) -> Result<()> {
        unsafe {
            let mut cursor = POINT::default();
            let desktop = (GetCursorPos(&mut cursor) != 0)
                .then(|| desktop_under(cursor))
                .flatten();
            let Some(desktop) = desktop else {
                if self.position.take().is_some() {
                    ShowWindow(hwnd, SW_HIDE);
                    self.last_pixel = None;
                }
                return Ok(());
            };
            let target = [cursor.x as f32, cursor.y as f32];
            let center = glow.follow(self.position.unwrap_or(target), target, seconds);
            self.position = Some(center);
            let radius = i32::from(glow.radius);
            let pixel = (
                center[0].round() as i32 - radius,
                center[1].round() as i32 - radius,
            );
            // Some shells draw directly on the desktop root, which has no siblings.
            let above_desktop = if desktop == GetDesktopWindow() {
                if self.last_pixel.is_some() {
                    hwnd
                } else {
                    HWND_BOTTOM
                }
            } else {
                GetWindow(desktop, GW_HWNDPREV)
            };
            if self.last_pixel != Some(pixel) || above_desktop != hwnd {
                let flags = SWP_NOACTIVATE
                    | SWP_NOSIZE
                    | SWP_SHOWWINDOW
                    | if above_desktop == hwnd {
                        SWP_NOZORDER
                    } else {
                        0
                    };
                win_ok(SetWindowPos(hwnd, above_desktop, pixel.0, pixel.1, 0, 0, flags) != 0)?;
                self.last_pixel = Some(pixel);
            }
            Ok(())
        }
    }
}

pub fn run() -> Result<()> {
    let dirs = directories::BaseDirs::new().context("Find local application data")?;
    let path = dirs.data_local_dir().join("WTE").join(SETTINGS);
    let Some(bytes) = store::read_optional(&path)? else {
        return Ok(());
    };
    let glow: Glow = serde_json::from_slice(&bytes)?;
    glow.validate()?;
    unsafe {
        if !FindWindowW(CLASS, null()).is_null() {
            return Ok(());
        }
        let class = WNDCLASSW {
            hInstance: GetModuleHandleW(null()),
            lpszClassName: CLASS,
            lpfnWndProc: Some(window_proc),
            ..Default::default()
        };
        win_ok(RegisterClassW(&class) != 0)?;
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            CLASS,
            null(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            class.hInstance,
            null(),
        );
        win_ok(!hwnd.is_null())?;
        upload(hwnd, glow)?;
        let mut interval = 100;
        win_ok(SetTimer(hwnd, 1, interval, None) != 0)?;
        win_ok(SetWindowTextW(hwnd, READY) != 0)?;
        let mut motion = Motion::default();
        let mut last = Instant::now();
        let mut msg = MSG::default();
        loop {
            let status = GetMessageW(&mut msg, null_mut(), 0, 0);
            win_ok(status >= 0)?;
            if status == 0 {
                break;
            }
            if msg.message == WM_TIMER {
                let now = Instant::now();
                motion.tick(hwnd, glow, (now - last).as_secs_f32())?;
                last = now;
                let next = if motion.position.is_some() { 16 } else { 100 };
                if next != interval {
                    interval = next;
                    win_ok(SetTimer(hwnd, 1, interval, None) != 0)?;
                }
            } else {
                DispatchMessageW(&msg);
            }
        }
    }
    Ok(())
}
