//! Windows icons for the dock. Shell extraction runs on a blocking worker.
use base64::{engine::general_purpose::STANDARD, Engine};
use std::{
    fs::{self, File},
    io::{Cursor, Read},
    os::windows::ffi::OsStrExt,
    path::{Component, Path, PathBuf},
    ptr::null_mut,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager};
use windows::{
    core::{GUID, PCWSTR},
    Win32::{
        Foundation::{HWND, PROPERTYKEY, SIZE},
        System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED},
        UI::Shell::{
            IShellItem, IShellItem2, IShellItemImageFactory,
            PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow},
            SHCreateItemFromParsingName, SIGDN_NORMALDISPLAY, SIIGBF_ICONONLY,
        },
    },
};
use windows_sys::Win32::{
    Graphics::Gdi::*,
    UI::{
        Shell::SHDefExtractIconW,
        WindowsAndMessaging::{
            DestroyIcon, GetClassLongPtrW, GetIconInfo, SendMessageTimeoutW, GCLP_HICON,
            GCLP_HICONSM, HICON, ICONINFO, ICON_BIG, ICON_SMALL2, SMTO_ABORTIFHUNG, WM_GETICON,
        },
    },
};

const ICON_SIZE: u32 = 96;
const MAX_PNG_BYTES: u64 = 512 * 1024;
// Invalidate older Shell-generated package and shortcut icons in place.
const SHELL_ICON_REVISION: u128 = 1 << 127;
const SMALL_LOGO: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x86d40b4d_9069_443c_819a_2a54090dccec),
    pid: 2,
};
const PACKAGE_FOLDER: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0x9f4c2855_9f79_4b39_a8d0_e1d42de1d5f3),
    pid: 15,
};

pub(crate) struct IconCache(pub(crate) Option<PathBuf>);

impl IconCache {
    pub(crate) fn for_dock(app: &AppHandle) -> Self {
        Self(
            app.path()
                .app_cache_dir()
                .ok()
                .map(|dir| dir.join("dock-icons-v1")),
        )
    }

    fn get(
        &self,
        key: &str,
        stamp: Option<u128>,
        load: impl FnOnce() -> Option<Vec<u8>>,
    ) -> Option<String> {
        let entry = self.0.as_ref().zip(stamp).and_then(|(folder, stamp)| {
            let (_, hash) = key.split_once(':')?;
            Some((folder.join(format!("{hash}.png")), stamp.to_le_bytes()))
        });
        if let Some((path, stamp)) = &entry {
            if let Some(bytes) = read_limited(path) {
                if let Some(image) = bytes
                    .strip_prefix(stamp.as_slice())
                    .filter(|data| valid_png(data))
                {
                    return Some(data_url(image));
                }
            }
        }
        let image = load()?;
        if let Some((path, stamp)) = entry {
            // Write privately and replace the old entry in one step if two docks load it together.
            static NEXT_WRITE: AtomicU64 = AtomicU64::new(0);
            let nonce = NEXT_WRITE.fetch_add(1, Ordering::Relaxed);
            let temp = path.with_extension(format!("{}-{nonce}.tmp", std::process::id()));
            let written = fs::create_dir_all(path.parent()?).and_then(|_| {
                fs::write(&temp, [stamp.as_slice(), image.as_slice()].concat())?;
                fs::rename(&temp, &path)
            });
            if written.is_err() {
                let _ = fs::remove_file(temp);
            }
        }
        Some(data_url(&image))
    }
}

pub(crate) struct ShellIcons;

impl ShellIcons {
    pub(crate) fn enter() -> Option<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .ok()?;
        Some(Self)
    }

    pub(crate) fn executable(&self, file: &Path, cache: &IconCache) -> Option<String> {
        crate::computer::require_fixed_drive(file).ok()?;
        let stamp = file_stamp(file);
        cache.get(&crate::windows_dock::executable_key(file), stamp, || {
            let path = file
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            let mut handle = null_mut();
            let result = unsafe {
                SHDefExtractIconW(path.as_ptr(), 0, 0, &mut handle, null_mut(), ICON_SIZE)
            };
            if handle.is_null() {
                return None;
            }
            let image = if result == 0 {
                icon_bitmap(handle)
            } else {
                None
            };
            unsafe {
                DestroyIcon(handle);
            }
            image
        })
    }

    pub(crate) fn executable_fallback(&self, file: &Path) -> Option<String> {
        crate::computer::require_fixed_drive(file).ok()?;
        self.item(
            &file
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>(),
        )
    }

    pub(crate) fn shortcut(&self, file: &Path, key: &str, cache: &IconCache) -> Option<String> {
        crate::computer::require_fixed_drive(file).ok()?;
        let stamp = file_stamp(file).map(|stamp| stamp ^ SHELL_ICON_REVISION);
        cache.get(key, stamp, || {
            let target: Vec<_> = file.as_os_str().encode_wide().chain(Some(0)).collect();
            // The Shell item parser rejects the verbatim prefix added by canonicalize.
            let verbatim_prefix = (*b"\\\\?\\").map(u16::from);
            self.bitmap(target.strip_prefix(&verbatim_prefix).unwrap_or(&target))
        })
    }

    pub(crate) fn package(&self, id: &str, cache: &IconCache) -> Option<String> {
        if !crate::start_apps::is_packaged_id(id) {
            return None;
        }
        let name = format!(r"shell:AppsFolder\{id}");
        let target = name.encode_utf16().chain(Some(0)).collect::<Vec<_>>();
        let day = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|age| u128::from(age.as_secs() / 86_400) ^ SHELL_ICON_REVISION);
        cache.get(&crate::windows_dock::package_key(id), day, || {
            package_logo(&target).or_else(|| self.bitmap(&target))
        })
    }

    pub(crate) fn window_app_id(
        &self,
        hwnd: windows_sys::Win32::Foundation::HWND,
    ) -> Option<String> {
        let properties: IPropertyStore = unsafe { SHGetPropertyStoreForWindow(HWND(hwnd)) }.ok()?;
        crate::start_apps::declared_app_id(&properties)
    }

    pub(crate) fn package_name(&self, id: &str) -> Option<String> {
        let name: Vec<_> = format!(r"shell:AppsFolder\{id}")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let item: IShellItem =
            unsafe { SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None) }.ok()?;
        let value = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }.ok()?;
        let display = unsafe { value.to_string() }.ok();
        unsafe {
            CoTaskMemFree(Some(value.0.cast()));
        }
        display
    }

    fn item(&self, target: &[u16]) -> Option<String> {
        self.bitmap(target).map(|image| data_url(&image))
    }

    fn bitmap(&self, target: &[u16]) -> Option<Vec<u8>> {
        let factory: IShellItemImageFactory =
            unsafe { SHCreateItemFromParsingName(PCWSTR(target.as_ptr()), None) }.ok()?;
        let size = ICON_SIZE as i32;
        let bitmap = unsafe { factory.GetImage(SIZE { cx: size, cy: size }, SIIGBF_ICONONLY) }
            .ok()?
            .0;
        let image = bitmap_pixels(bitmap).and_then(|(mut pixels, width, height)| {
            strip_shell_icon_frame(&mut pixels, width, height);
            png_bytes(pixels, width, height, true)
        });
        unsafe {
            DeleteObject(bitmap);
        }
        image
    }
}

impl Drop for ShellIcons {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn file_stamp(file: &Path) -> Option<u128> {
    let meta = fs::metadata(file).ok()?;
    let modified = meta.modified().ok()?.duration_since(UNIX_EPOCH).ok()?;
    Some((modified.as_nanos() << 32) ^ u128::from(meta.len()))
}

fn read_limited(path: &Path) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_PNG_BYTES + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    (bytes.len() as u64 <= MAX_PNG_BYTES).then_some(bytes)
}

fn valid_png(bytes: &[u8]) -> bool {
    bytes.ends_with(b"IEND\xaeB\x60\x82")
        && png::Decoder::new(Cursor::new(bytes))
            .read_header_info()
            .is_ok_and(|info| (1..=512).contains(&info.width) && (1..=512).contains(&info.height))
}

fn data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

pub(super) fn cached_png_data_url(bytes: &[u8]) -> Option<String> {
    valid_png(bytes).then(|| data_url(bytes))
}

fn shell_string(item: &IShellItem2, key: &PROPERTYKEY) -> Option<String> {
    let value = unsafe { item.GetString(key) }.ok()?;
    let text = unsafe { value.to_string() }.ok();
    unsafe {
        CoTaskMemFree(Some(value.0.cast()));
    }
    text.filter(|text| !text.is_empty())
}

fn package_logo(target: &[u16]) -> Option<Vec<u8>> {
    let item: IShellItem2 =
        unsafe { SHCreateItemFromParsingName(PCWSTR(target.as_ptr()), None) }.ok()?;
    let folder = PathBuf::from(shell_string(&item, &PACKAGE_FOLDER)?);
    crate::computer::require_fixed_drive(&folder).ok()?;
    let logo = shell_string(&item, &SMALL_LOGO)?;
    let relative_logo = Path::new(&logo);
    if !relative_logo
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return None;
    }
    let logo = folder.join(relative_logo);
    let stem = logo.file_stem()?.to_str()?.to_lowercase();
    let prefix = format!("{stem}.targetsize-");
    let best = fs::read_dir(logo.parent()?)
        .ok()?
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let name = entry.file_name().to_str()?.to_lowercase();
            let size: u32 = name
                .strip_prefix(&prefix)?
                .strip_suffix("_altform-unplated.png")?
                .parse()
                .ok()?;
            Some(((size < ICON_SIZE, size.abs_diff(ICON_SIZE)), entry.path()))
        })
        .min_by_key(|(score, _)| *score)?;
    read_limited(&best.1).filter(|bytes| valid_png(bytes))
}

pub(crate) fn window_icon(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<String> {
    let mut icon = 0;
    unsafe {
        SendMessageTimeoutW(
            hwnd,
            WM_GETICON,
            ICON_BIG as usize,
            0,
            SMTO_ABORTIFHUNG,
            35,
            &mut icon,
        );
        if icon == 0 {
            icon = GetClassLongPtrW(hwnd, GCLP_HICON);
        }
        if icon == 0 {
            SendMessageTimeoutW(
                hwnd,
                WM_GETICON,
                ICON_SMALL2 as usize,
                0,
                SMTO_ABORTIFHUNG,
                35,
                &mut icon,
            );
        }
        if icon == 0 {
            icon = GetClassLongPtrW(hwnd, GCLP_HICONSM);
        }
    }
    if icon == 0 {
        return None;
    }
    icon_bitmap(icon as HICON).map(|bytes| data_url(&bytes))
}

fn icon_bitmap(icon: HICON) -> Option<Vec<u8>> {
    let mut info = ICONINFO::default();
    if unsafe { GetIconInfo(icon, &mut info) } == 0 {
        return None;
    }
    let color = bitmap_pixels(info.hbmColor);
    let result = color.and_then(|(mut pixels, width, height)| {
        if pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0) {
            let (mask, mask_width, mask_height) = bitmap_pixels(info.hbmMask)?;
            if (mask_width, mask_height) != (width, height) {
                return None;
            }
            let (pixels, _) = pixels.as_chunks_mut::<4>();
            let (mask, _) = mask.as_chunks::<4>();
            for (pixel, bit) in pixels.iter_mut().zip(mask) {
                pixel[3] = 255 - bit[0];
            }
        }
        png_bytes(pixels, width, height, false)
    });
    unsafe {
        DeleteObject(info.hbmColor);
        DeleteObject(info.hbmMask);
    }
    result
}

fn bitmap_pixels(bitmap: HBITMAP) -> Option<(Vec<u8>, u32, u32)> {
    unsafe {
        let mut object = BITMAP::default();
        if GetObjectW(
            bitmap,
            std::mem::size_of::<BITMAP>() as i32,
            (&mut object as *mut BITMAP).cast(),
        ) == 0
        {
            return None;
        }
        let (width, height) = (object.bmWidth, object.bmHeight);
        if !(1..=128).contains(&width) || !(1..=128).contains(&height) {
            return None;
        }
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return None;
        }
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        let read = GetDIBits(
            dc,
            bitmap,
            0,
            height as u32,
            pixels.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        DeleteDC(dc);
        if read != height {
            return None;
        }
        Some((pixels, width as u32, height as u32))
    }
}

/// Shell-composited icons can include a light one- or two-pixel square around
/// otherwise transparent artwork. Only remove a nearly continuous translucent
/// border with a clear gap between it and the artwork.
fn strip_shell_icon_frame(pixels: &mut [u8], width: u32, height: u32) {
    if width != height || width < 24 {
        return;
    }

    let side = width as usize;
    let perimeter = |inset: usize| {
        let last = side - 1 - inset;
        (inset..=last).flat_map(move |i| {
            [(i, inset), (i, last), (inset, i), (last, i)].map(|(x, y)| (y * side + x) * 4)
        })
    };
    let is_rim = |inset| {
        let light = perimeter(inset)
            .filter(|&offset| {
                let alpha = pixels[offset + 3];
                (8..=104).contains(&alpha)
                    && pixels[offset..offset + 3]
                        .iter()
                        .all(|&channel| u16::from(channel) * 5 >= u16::from(alpha) * 4)
            })
            .count();
        light * 10 >= (side - 2 * inset) * 4 * 9
    };
    if !is_rim(0) {
        return;
    }
    let thickness = if is_rim(1) { 2 } else { 1 };
    if !perimeter(thickness).all(|offset| pixels[offset + 3] <= 3) {
        return;
    }
    for offset in (0..thickness).flat_map(perimeter) {
        pixels[offset..offset + 4].fill(0);
    }
}

fn png_bytes(mut pixels: Vec<u8>, width: u32, height: u32, premultiplied: bool) -> Option<Vec<u8>> {
    let (rgba, _) = pixels.as_chunks_mut::<4>();
    if !rgba.iter().any(|pixel| pixel[3] != 0) {
        return None;
    }
    for pixel in rgba {
        pixel.swap(0, 2);
        let alpha = u32::from(pixel[3]);
        if premultiplied && alpha != 0 && alpha != 255 {
            for channel in &mut pixel[..3] {
                *channel = (u32::from(*channel) * 255 / alpha).min(255) as u8;
            }
        }
    }
    let mut bytes = Vec::new();
    let mut encoder = png::Encoder::new(&mut bytes, width, height);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .ok()?
        .write_image_data(&pixels)
        .ok()?;
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_frame_removal_keeps_the_profile_badge_and_artwork_pixels() {
        let side = 32;
        let mut clean = vec![0; side * side * 4];
        clean[4 * (10 * side + 10)..4 * (10 * side + 11)].copy_from_slice(&[80, 95, 140, 180]);
        clean[4 * (20 * side + 19)..4 * (20 * side + 20)].copy_from_slice(&[240, 240, 240, 255]);
        for thickness in [1, 2] {
            let mut framed = clean.clone();
            for y in 0..side {
                for x in 0..side {
                    if x.min(y).min(side - 1 - x).min(side - 1 - y) < thickness {
                        let offset = (y * side + x) * 4;
                        framed[offset..offset + 4].copy_from_slice(&[48, 48, 48, 48]);
                    }
                }
            }
            strip_shell_icon_frame(&mut framed, side as u32, side as u32);
            assert_eq!(framed, clean);
        }
    }

    #[test]
    fn shell_frame_removal_leaves_opaque_tiles_and_contiguous_outlines_intact() {
        let side = 32;
        for mut pixels in [vec![255; side * side * 4], vec![48; side * side * 4]] {
            let original = pixels.clone();
            strip_shell_icon_frame(&mut pixels, side as u32, side as u32);
            assert_eq!(pixels, original);
        }
    }

    #[test]
    fn icon_cache_reuses_valid_images_and_replaces_outdated_entries() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder = std::env::temp_dir().join(format!("buzu-icons-test-{nonce}"));
        let cache = IconCache(Some(folder.clone()));
        let first = png_bytes(vec![64, 144, 255, 255], 1, 1, false).unwrap();
        let second = png_bytes(vec![255, 144, 64, 255], 1, 1, false).unwrap();
        let key = "exe:fixture";
        assert_eq!(
            cache.get(key, Some(1), || Some(first.clone())),
            Some(data_url(&first))
        );
        assert_eq!(
            cache.get(key, Some(1), || panic!("cache should be used")),
            Some(data_url(&first))
        );
        assert_eq!(
            cache.get(key, Some(2), || Some(second.clone())),
            Some(data_url(&second))
        );
        let file = folder.join("fixture.png");
        fs::write(
            &file,
            [2u128.to_le_bytes().as_slice(), &second[..second.len() - 6]].concat(),
        )
        .unwrap();
        assert_eq!(
            cache.get(key, Some(2), || Some(second.clone())),
            Some(data_url(&second))
        );
        fs::remove_file(file).unwrap();
        fs::remove_dir(folder).unwrap();
    }
}
