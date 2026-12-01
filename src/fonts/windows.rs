//! Per-user font registration, GDI font metrics and verified on-demand downloads.
use super::{Face, Font, RELEASE};
use crate::restore::{Change, RestorePoint};
use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{self, ErrorKind, Read, Write},
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        process::CommandExt,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    ptr::null_mut,
};
use windows_sys::Win32::{
    Graphics::Gdi::{
        AddFontResourceW, DEFAULT_CHARSET, EnumFontFamiliesExW, GetDC, LOGFONTW, ReleaseDC,
        RemoveFontResourceW, TEXTMETRICW,
    },
    System::SystemInformation::GetSystemDirectoryW,
    UI::WindowsAndMessaging::{
        HWND_BROADCAST, NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS, SPI_SETNONCLIENTMETRICS,
        SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SendNotifyMessageW, SystemParametersInfoW,
        WM_FONTCHANGE,
    },
};
use winreg::{
    RegKey,
    enums::{HKEY_CURRENT_USER, KEY_READ, KEY_WRITE},
};

const FONT_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

fn wide(s: &OsStr) -> Vec<u16> {
    s.encode_wide().chain([0]).collect()
}

fn face_name(name: &str) -> Result<[u16; 32]> {
    let mut out = [0; 32];
    let name = wide(name.as_ref());
    ensure!(
        name.len() <= out.len(),
        "Font name is too long for a Windows menu"
    );
    out[..name.len()].copy_from_slice(&name);
    Ok(out)
}

pub fn installed(font: &Font) -> bool {
    unsafe extern "system" fn found(
        _: *const LOGFONTW,
        _: *const TEXTMETRICW,
        _: u32,
        flag: isize,
    ) -> i32 {
        unsafe {
            *(flag as *mut bool) = true;
        }
        0
    }
    let Ok(name) = face_name(&font.classic_family) else {
        return false;
    };
    let query = LOGFONTW {
        lfFaceName: name,
        lfCharSet: DEFAULT_CHARSET,
        ..Default::default()
    };
    let mut present = false;
    unsafe {
        let dc = GetDC(null_mut());
        if !dc.is_null() {
            EnumFontFamiliesExW(
                dc,
                &query,
                Some(found),
                (&mut present as *mut bool) as isize,
                0,
            );
            ReleaseDC(null_mut(), dc);
        }
    }
    present
}

fn font_dir() -> Result<PathBuf> {
    Ok(directories::BaseDirs::new()
        .context("Locate Local AppData")?
        .data_local_dir()
        .join("Microsoft/Windows/Fonts"))
}

fn system_curl() -> Result<PathBuf> {
    let mut buf = [0; 32768];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    ensure!(
        n > 0 && n < buf.len(),
        "Locate the Windows system directory"
    );
    Ok(PathBuf::from(OsString::from_wide(&buf[..n])).join("curl.exe"))
}

fn hex_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn verify(bytes: &[u8], digest: &str) -> Result<()> {
    ensure!(
        hex_digest(&Sha256::digest(bytes)) == digest,
        "Font did not match the catalog SHA-256 checksum"
    );
    Ok(())
}

fn cache_path(root: &Path, face: &Face) -> PathBuf {
    root.join("font-downloads").join(RELEASE).join(&face.sha256)
}

fn ensure_cached(root: &Path, font: &Font, requested: &[&Face]) -> Result<()> {
    let mut missing = Vec::new();
    for face in requested {
        if !crate::store::read_optional(&cache_path(root, face))?
            .is_some_and(|bytes| verify(&bytes, &face.sha256).is_ok())
        {
            missing.push(*face);
        }
    }
    if missing.is_empty() {
        return Ok(());
    }
    let temp = tempfile::NamedTempFile::new_in(root)?.into_temp_path();
    let url = format!(
        "https://github.com/ryanoasis/nerd-fonts/releases/download/{RELEASE}/{}.tar.xz",
        font.pack
    );
    let output = Command::new(system_curl()?)
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "10",
            "--max-time",
            "300",
            "--max-filesize",
        ])
        .arg(font.bytes.to_string())
        .arg("--output")
        .arg(&*temp)
        .arg(url)
        .stdin(Stdio::null())
        .creation_flags(0x08000000)
        .output()
        .context("Start the Windows HTTPS client (System32/curl.exe)")?;
    ensure!(
        output.status.success(),
        "Download {}: {}",
        font.label,
        String::from_utf8_lossy(&output.stderr).trim()
    );
    let mut file = fs::File::open(&temp)?;
    ensure!(
        file.metadata()?.len() == font.bytes,
        "Incomplete font download"
    );
    let mut digest = Sha256::new();
    let mut block = [0u8; 65536];
    loop {
        let n = file.read(&mut block)?;
        if n == 0 {
            break;
        }
        digest.update(&block[..n]);
    }
    ensure!(
        hex_digest(&digest.finalize()) == font.sha256,
        "Font archive did not match the published SHA-256 checksum"
    );
    use std::io::Seek;
    file.rewind()?;
    let decoder = lzma_rust2::XzReader::new(io::BufReader::new(file), false);
    let mut archive = tar::Archive::new(decoder);
    for entry in archive.entries()? {
        let entry = entry?;
        let member = entry.path()?;
        let Some(index) = missing
            .iter()
            .position(|f| member.file_name() == Some(f.file.as_ref()))
        else {
            continue;
        };
        let face = missing.swap_remove(index);
        ensure!(
            entry.header().entry_type().is_file() && entry.size() == face.bytes,
            "Unexpected font archive entry for {}",
            face.file
        );
        let mut bytes = Vec::with_capacity(face.bytes as usize);
        entry.take(face.bytes).read_to_end(&mut bytes)?;
        verify(&bytes, &face.sha256)?;
        crate::store::atomic_write(&cache_path(root, face), &bytes)?;
        if missing.is_empty() {
            return Ok(());
        }
    }
    anyhow::bail!("Missing expected font files in the {} archive", font.label)
}

fn registered(key: &RegKey, name: &str) -> Result<Option<PathBuf>> {
    match key.get_value::<OsString, _>(name) {
        Ok(p) => Ok(Some(p.into())),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn notify() {
    unsafe {
        SendNotifyMessageW(HWND_BROADCAST, WM_FONTCHANGE, 0, 0);
    }
}

pub fn install(root: &Path, point: &mut RestorePoint, font: &Font) -> Result<String> {
    let prefix = format!("WTE-{}-", font.pack);
    let existing = installed(font);
    let managed = point
        .changes
        .iter()
        .any(|c| matches!(c, Change::Font { filename, .. } if filename.starts_with(&prefix)));
    if existing && !managed {
        return Ok(format!(
            "{} is already available for this account.",
            font.family
        ));
    }
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey_with_flags(FONT_KEY, KEY_READ | KEY_WRITE)?;
    let dir = font_dir()?;
    let mut ready = Vec::new();
    // Finish all downloads before changing registrations or application settings.
    for face in &font.faces {
        let filename = format!("{prefix}{}", face.file);
        let path = dir.join(&filename);
        let kind = if face.file.ends_with(".otf") {
            "OpenType"
        } else {
            "TrueType"
        };
        let name = format!("{} ({kind})", face.full);
        let owned = point
            .changes
            .iter()
            .any(|c| matches!(c, Change::Font { filename: file, .. } if file == &filename));
        let registration = registered(&key, &name)?;
        if let Some(existing_path) = &registration {
            if existing_path != &path {
                ensure!(
                    owned || existing,
                    "Another registration exists for {name}. Check Windows Fonts settings."
                );
                continue;
            }
            ensure!(
                owned,
                "An existing registration uses {}. WTE left it in place.",
                path.display()
            );
        }
        if let Some(bytes) = crate::store::read_optional(&path)? {
            ensure!(owned, "A file already exists at {}", path.display());
            verify(&bytes, &face.sha256)?;
            if registration.is_some() && existing {
                continue;
            }
        }
        ready.push((filename, name, face, owned));
    }
    ensure_cached(
        root,
        font,
        &ready
            .iter()
            .map(|(_, _, face, _)| *face)
            .collect::<Vec<_>>(),
    )?;
    fs::create_dir_all(&dir)?;
    for (filename, registration, face, owned) in ready {
        let path = dir.join(&filename);
        if !owned {
            point.remember(Change::Font {
                filename,
                registration: registration.clone(),
                sha256: face.sha256.clone(),
            })?;
        }
        if let Some(bytes) = crate::store::read_optional(&path)? {
            verify(&bytes, &face.sha256)?;
        } else {
            let bytes = fs::read(cache_path(root, face))?;
            verify(&bytes, &face.sha256)?;
            let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
            temp.write_all(&bytes)?;
            temp.persist_noclobber(&path)?;
        }
        // The user Fonts key makes the installation persistent. GDI adds it to this session.
        ensure!(
            unsafe { AddFontResourceW(wide(path.as_os_str()).as_ptr()) } > 0,
            "Windows could not load {}. Check your organization’s font policy.",
            path.display()
        );
        if let Err(e) = key.set_value(&registration, &path.as_os_str()) {
            unsafe {
                RemoveFontResourceW(wide(path.as_os_str()).as_ptr());
            }
            return Err(e.into());
        }
    }
    notify();
    ensure!(
        installed(font),
        "Windows did not report {} as available. Check Fonts in Windows Settings.",
        font.family
    );
    Ok(format!(
        "{} is installed for this Windows account.",
        font.family
    ))
}

pub fn uninstall(filename: &str, registration: &str, digest: &str) -> Result<()> {
    ensure!(
        filename.starts_with("WTE-")
            && (filename.ends_with(".ttf") || filename.ends_with(".otf"))
            && Path::new(filename).file_name() == Some(OsStr::new(filename)),
        "Invalid saved font filename"
    );
    let path = font_dir()?.join(filename);
    let bytes = crate::store::read_optional(&path)?;
    if let Some(bytes) = &bytes {
        verify(bytes, digest).context("The installed font file changed since installation")?;
    }
    match RegKey::predef(HKEY_CURRENT_USER).open_subkey_with_flags(FONT_KEY, KEY_READ | KEY_WRITE) {
        Ok(key) => {
            if registered(&key, registration)?.as_ref() == Some(&path) {
                key.delete_value(registration)?;
            }
        }
        Err(e) if e.kind() == ErrorKind::NotFound => (),
        Err(e) => return Err(e.into()),
    }
    if bytes.is_some() {
        unsafe {
            RemoveFontResourceW(wide(path.as_os_str()).as_ptr());
        }
        fs::remove_file(&path)
            .with_context(|| format!("Close apps using {} and retry Restore", path.display()))?;
    }
    notify();
    Ok(())
}

fn metrics() -> Result<NONCLIENTMETRICSW> {
    let mut m = NONCLIENTMETRICSW {
        cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
        ..Default::default()
    };
    if unsafe {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            m.cbSize,
            (&mut m as *mut NONCLIENTMETRICSW).cast(),
            0,
        )
    } == 0
    {
        return Err(io::Error::last_os_error()).context("Read Windows text settings");
    }
    Ok(m)
}
fn text_styles(m: &mut NONCLIENTMETRICSW) -> [&mut LOGFONTW; 5] {
    [
        &mut m.lfCaptionFont,
        &mut m.lfSmCaptionFont,
        &mut m.lfMenuFont,
        &mut m.lfStatusFont,
        &mut m.lfMessageFont,
    ]
}
pub fn apply_text(point: &mut RestorePoint, family: &str) -> Result<String> {
    let current = text_styles(&mut metrics()?).map(|f| {
        let end = f
            .lfFaceName
            .iter()
            .position(|c| *c == 0)
            .unwrap_or(f.lfFaceName.len());
        String::from_utf16_lossy(&f.lfFaceName[..end])
    });
    if !current.iter().all(|s| s == family) {
        if !point
            .changes
            .iter()
            .any(|c| matches!(c, Change::WindowsText { .. }))
        {
            point.remember(Change::WindowsText { faces: current })?;
        }
        set_text_faces(&std::array::from_fn(|_| family.to_owned()))?;
    }
    Ok("Set the font for classic Windows menus, captions, status bars and dialogs.".into())
}
pub fn set_text_faces(faces: &[String; 5]) -> Result<()> {
    let mut m = metrics()?;
    for (style, family) in text_styles(&mut m).into_iter().zip(faces) {
        style.lfFaceName = face_name(family)?;
    }
    if unsafe {
        SystemParametersInfoW(
            SPI_SETNONCLIENTMETRICS,
            m.cbSize,
            (&mut m as *mut NONCLIENTMETRICSW).cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    } == 0
    {
        return Err(io::Error::last_os_error()).context("Apply Windows text settings");
    }
    Ok(())
}
