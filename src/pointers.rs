//! Original WTE pointer silhouettes, rendered as translucent tinted glass.
use crate::palette::{mix, readable};
use crate::theme::Rgb;
use image::{Rgba, RgbaImage, imageops};
use std::sync::LazyLock;

pub struct Role {
    pub key: &'static str,
    #[cfg_attr(not(any(windows, test)), allow(dead_code))]
    hotspot: (u16, u16),
}

const fn role(key: &'static str, x: u16, y: u16) -> Role {
    Role {
        key,
        hotspot: (x, y),
    }
}

/// Atlas order. Hotspots are in the artwork's 32-unit coordinate space.
pub const ROLES: [Role; 17] = [
    role("Arrow", 4, 3),
    role("Help", 3, 4),
    role("AppStarting", 3, 4),
    role("Wait", 16, 16),
    role("Crosshair", 16, 16),
    role("IBeam", 16, 16),
    role("NWPen", 4, 28),
    role("No", 16, 16),
    role("SizeNS", 16, 16),
    role("SizeWE", 16, 16),
    role("SizeNWSE", 16, 16),
    role("SizeNESW", 16, 16),
    role("SizeAll", 16, 16),
    role("UpArrow", 16, 3),
    role("Hand", 12, 4),
    role("Pin", 10, 5),
    role("Person", 10, 5),
];
#[cfg(any(windows, test))]
pub const SIZES: [u32; 5] = [32, 48, 64, 96, 128];

static MASK: LazyLock<RgbaImage> = LazyLock::new(|| {
    let mut image = image::load_from_memory(include_bytes!("../assets/cursors/mask.png"))
        .expect("bundled cursor artwork")
        .into_rgba8();
    // Scale coverage, not straight RGB: otherwise transparent pixels bleed into the rim.
    for p in image.pixels_mut() {
        let alpha = u16::from(p[3]);
        for c in &mut p.0[..3] {
            *c = ((u16::from(*c) * alpha + 127) / 255) as u8;
        }
    }
    image
});

pub fn render(index: usize, size: u32, accent: Rgb) -> RgbaImage {
    let cell = MASK.height();
    let tile = imageops::crop_imm(&*MASK, index as u32 * cell, 0, cell, cell);
    let mut image = imageops::resize(&*tile, size, size, imageops::FilterType::Triangle);
    let ink = readable([248, 250, 252], accent);
    for (x, y, pixel) in image.enumerate_pixels_mut() {
        let [rim, green, blue, alpha] = pixel.0;
        if alpha == 0 {
            continue;
        }
        let material = green.saturating_sub(rim);
        let mark = blue.saturating_sub(rim);
        let edge = alpha
            .saturating_sub(rim)
            .saturating_sub(material)
            .saturating_sub(mark);
        let diagonal = (x as f32 * 0.45 + y as f32 * 0.55) / size as f32;
        let sheen = (1.0 - (diagonal - 0.35).abs() / 0.16).max(0.0);
        let tint = mix(
            accent,
            [248, 252, 255],
            0.06 + 0.17 * (1.0 - diagonal).powi(2) + 0.18 * sheen,
        );
        let layers = [
            (edge as f32 * 0.95, [24, 29, 36]),
            (rim as f32 * 0.96, [244, 249, 252]),
            (material as f32 * (0.68 + 0.16 * diagonal), tint),
            (mark as f32, ink),
        ];
        let opacity: f32 = layers.iter().map(|(a, _)| a).sum();
        let rgb: Rgb = std::array::from_fn(|c| {
            (layers
                .iter()
                .map(|(a, rgb)| a * f32::from(rgb[c]))
                .sum::<f32>()
                / opacity)
                .round() as u8
        });
        *pixel = Rgba([rgb[0], rgb[1], rgb[2], opacity.round() as u8]);
    }
    image
}

/// A CUR directory followed by bottom-up 32-bit BGRA DIBs and DWORD-aligned AND masks.
#[cfg(any(windows, test))]
pub fn cursor_file(index: usize, accent: Rgb) -> Vec<u8> {
    let mut dir = vec![0, 0, 2, 0, SIZES.len() as u8, 0];
    let mut images = Vec::new();
    for size in SIZES {
        let start = images.len();
        let image = render(index, size, accent);
        let stride = size.div_ceil(32) * 4;
        for word in [
            40,
            size,
            size * 2,
            (32 << 16) | 1,
            0,
            size * size * 4,
            0,
            0,
            0,
            0,
        ] {
            images.extend(word.to_le_bytes());
        }
        for row in image.rows().rev() {
            for &Rgba([r, g, b, a]) in row {
                images.extend([b, g, r, a]);
            }
        }
        for row in image.rows().rev() {
            let offset = images.len();
            images.resize(offset + stride as usize, 0);
            for (x, p) in row.enumerate() {
                if p[3] == 0 {
                    images[offset + x / 8] |= 0x80 >> (x % 8);
                }
            }
        }
        dir.extend([size as u8, size as u8, 0, 0]);
        for coord in [ROLES[index].hotspot.0, ROLES[index].hotspot.1] {
            dir.extend((((u32::from(coord) * size + 16) / 32) as u16).to_le_bytes());
        }
        dir.extend(((images.len() - start) as u32).to_le_bytes());
        dir.extend(((6 + 16 * SIZES.len() + start) as u32).to_le_bytes());
    }
    dir.extend(images);
    dir
}

#[cfg(any(windows, test))]
#[derive(Default)]
pub struct Scheme {
    pub name: String,
    pub paths: [String; ROLES.len()],
}

#[cfg(any(windows, test))]
impl Scheme {
    pub fn section(&self) -> anyhow::Result<String> {
        use std::fmt::Write;
        let mut section = String::from("[Control Panel\\Cursors]\r\n");
        for (key, value) in self.entries() {
            anyhow::ensure!(
                !value.chars().any(char::is_control),
                "Invalid pointer setting for {key}"
            );
            write!(section, "{key}={value}\r\n")?;
        }
        Ok(section)
    }

    pub fn entries(&self) -> impl Iterator<Item = (&str, &str)> {
        std::iter::once(("DefaultValue", self.name.as_str())).chain(
            ROLES
                .iter()
                .zip(&self.paths)
                .map(|(role, path)| (role.key, path.as_str())),
        )
    }

    pub fn install(
        point: &mut crate::restore::RestorePoint,
        root: &std::path::Path,
        accent: Rgb,
    ) -> anyhow::Result<Self> {
        use anyhow::Context;
        let folder = root.join("cursors").join(format!(
            "glass-v1-{:02x}{:02x}{:02x}",
            accent[0], accent[1], accent[2]
        ));
        let mut scheme = Self {
            name: format!("WTE Glass {}", crate::theme::hex(accent)),
            ..Default::default()
        };
        for (index, role) in ROLES.iter().enumerate() {
            let path = folder.join(format!("{}.cur", role.key));
            point.write(
                crate::restore::Component::Desktop,
                &path,
                &cursor_file(index, accent),
            )?;
            scheme.paths[index] = path
                .to_str()
                .context("Invalid pointer filename")?
                .to_owned();
        }
        Ok(scheme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config,
        restore::RestorePoint,
        theme::{Photo, Theme},
    };
    use anyhow::Result;
    use std::fs;

    #[test]
    fn recoloring_preserves_the_glass_and_all_85_cursor_images() -> Result<()> {
        assert_eq!(MASK.dimensions(), (17 * 128, 128));
        let theme = Theme::preset(Photo::Sienna);
        let dir = tempfile::tempdir()?;
        let mut point = RestorePoint::load(dir.path())?;
        let installed = Scheme::install(&mut point, dir.path(), theme.palette.accent)?;
        let utf16 = config::desktop_theme(&theme, "wallpaper.jpg", &installed)?;
        let ini = String::from_utf16(
            &utf16[2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect::<Vec<_>>(),
        )?;
        for (i, role) in ROLES.iter().enumerate() {
            assert!(ini.contains(&format!("\r\n{}={}\r\n", role.key, installed.paths[i])));
            let bytes = fs::read(&installed.paths[i])?;
            assert_eq!(&bytes[..6], &[0, 0, 2, 0, 5, 0]);
            let mut next = 6 + 16 * SIZES.len();
            for (j, &size) in SIZES.iter().enumerate() {
                let e = &bytes[6 + 16 * j..];
                let dword = |p: &[u8]| u32::from_le_bytes(p[..4].try_into().unwrap());
                assert_eq!([e[0], e[1]], [size as u8; 2]);
                assert_eq!(dword(&e[12..]) as usize, next);
                let dib = &bytes[next..];
                assert_eq!(
                    (dword(dib), dword(&dib[4..]), dword(&dib[8..])),
                    (40, size, 2 * size)
                );
                assert_eq!(
                    dword(&e[8..]),
                    40 + size * (size * 4 + size.div_ceil(32) * 4)
                );
                next += dword(&e[8..]) as usize;
            }
            assert_eq!(next, bytes.len());
            let a = render(i, 32, [21, 52, 89]);
            let b = render(i, 32, [212, 108, 49]);
            assert!(
                a.pixels()
                    .zip(b.pixels())
                    .any(|(p, q)| p != q && (145..225).contains(&p[3]))
            );
            assert!(a.pixels().zip(b.pixels()).all(|(p, q)| p[3] == q[3]));
            assert!(a.pixels().any(|p| p[3] > 225));
            assert!(a.pixels().any(|p| p[3] == 0));
        }
        let mut invalid = Scheme::default();
        invalid.paths[0] = "bad\r\n[Theme]".into();
        assert!(invalid.section().is_err());
        Ok(())
    }

    #[cfg(windows)]
    #[test]
    fn windows_loads_every_role_and_hotspot_at_each_dpi() -> Result<()> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::{
            Graphics::Gdi::DeleteObject,
            UI::WindowsAndMessaging::{
                DestroyCursor, GetIconInfo, ICONINFO, IMAGE_CURSOR, LR_LOADFROMFILE, LoadImageW,
            },
        };
        let dir = tempfile::tempdir()?;
        for (i, role) in ROLES.iter().enumerate() {
            let path = dir.path().join(format!("{}.cur", role.key));
            fs::write(&path, cursor_file(i, [89, 104, 72]))?;
            let name: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
            for size in SIZES {
                unsafe {
                    let cursor = LoadImageW(
                        std::ptr::null_mut(),
                        name.as_ptr(),
                        IMAGE_CURSOR,
                        size as i32,
                        size as i32,
                        LR_LOADFROMFILE,
                    );
                    assert!(
                        !cursor.is_null(),
                        "{} at {}px: {}",
                        role.key,
                        size,
                        std::io::Error::last_os_error()
                    );
                    let mut info = ICONINFO::default();
                    assert_ne!(GetIconInfo(cursor, &mut info), 0);
                    DeleteObject(info.hbmColor);
                    DeleteObject(info.hbmMask);
                    DestroyCursor(cursor);
                    assert_eq!(info.fIcon, 0);
                    assert_eq!(
                        (info.xHotspot, info.yHotspot),
                        (
                            (u32::from(role.hotspot.0) * size + 16) / 32,
                            (u32::from(role.hotspot.1) * size + 16) / 32
                        )
                    );
                }
            }
        }
        Ok(())
    }
}
