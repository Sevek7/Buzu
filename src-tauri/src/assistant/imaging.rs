//! Pictures for the quick file commands, through the Windows Imaging Component
//! (WIC, part of Windows): open any picture Windows can read, turn it upright
//! from its camera orientation, shrink it and save JPEG or PNG copies, and lay
//! pictures out as PDF pages. Originals are only read. The PDF writer is pure.

/// Picture types the commands accept (Windows decides what it can open).
pub(crate) const PICTURES: [&str; 14] = [
    "jpg", "jpeg", "jpe", "jfif", "png", "bmp", "gif", "tif", "tiff", "webp", "heic", "heif",
    "avif", "jxr",
];
const MAX_PICTURE_BYTES: u64 = 200 * 1024 * 1024;
const MAX_PIXELS: u64 = 120_000_000;

pub(crate) fn is_picture(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PICTURES.contains(&e.to_ascii_lowercase().as_str()))
}

/// How much to shrink: the longest side in pixels or a percentage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) enum Shrink {
    LongSide(u32),
    Percent(u32),
}
impl Shrink {
    pub(crate) const DEFAULT: Self = Self::LongSide(1920);
    /// "1280", "1280px", "50%", "half", or nothing for the default.
    pub(crate) fn parse(text: &str) -> Self {
        let text = text.to_lowercase();
        if text.contains("half") || text.contains("نص") {
            return Self::Percent(50);
        }
        let digits: String = text
            .chars()
            .skip_while(|c| !c.is_ascii_digit())
            .take_while(|c| c.is_ascii_digit())
            .collect();
        match digits.parse::<u32>() {
            Ok(n) if text.contains('%') && (5..=95).contains(&n) => Self::Percent(n),
            Ok(n) if (160..=8000).contains(&n) => Self::LongSide(n),
            _ => Self::DEFAULT,
        }
    }
    /// New size for a `width`×`height` picture; never larger than it was.
    pub(crate) fn size(self, width: u32, height: u32) -> (u32, u32) {
        let (w, h) = (f64::from(width.max(1)), f64::from(height.max(1)));
        let scale = match self {
            Self::LongSide(side) => (f64::from(side) / w.max(h)).min(1.0),
            Self::Percent(p) => f64::from(p) / 100.0,
        };
        (
            ((w * scale).round() as u32).max(1),
            ((h * scale).round() as u32).max(1),
        )
    }
    pub(crate) fn describe(self) -> String {
        match self {
            Self::LongSide(side) => format!("at most {side} px"),
            Self::Percent(p) => format!("{p}% size"),
        }
    }
}

/// One PDF page holding a JPEG picture.
pub(crate) struct Page {
    pub width: u32,
    pub height: u32,
    pub gray: bool,
    pub jpeg: Vec<u8>,
}

/// A4 pages (portrait or landscape to match each picture), pictures centred
/// and fitted inside a small margin.
pub(crate) fn pdf(pages: &[Page]) -> Vec<u8> {
    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = vec![];
    let count = pages.len();
    // Objects: 1 catalog, 2 pages, then per page: page, content, image.
    let object = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", offsets.len()).as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    object(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    let kids: Vec<String> = (0..count).map(|i| format!("{} 0 R", 3 + i * 3)).collect();
    object(
        &mut out,
        &mut offsets,
        format!(
            "<< /Type /Pages /Count {count} /Kids [{}] >>",
            kids.join(" ")
        )
        .as_bytes(),
    );
    for (i, page) in pages.iter().enumerate() {
        let (pw, ph) = if page.width > page.height {
            (842.0, 595.0)
        } else {
            (595.0, 842.0)
        };
        let margin = 24.0;
        let scale = ((pw - 2.0 * margin) / f64::from(page.width))
            .min((ph - 2.0 * margin) / f64::from(page.height));
        let (w, h) = (
            f64::from(page.width) * scale,
            f64::from(page.height) * scale,
        );
        let (x, y) = ((pw - w) / 2.0, (ph - h) / 2.0);
        let (page_id, content_id, image_id) = (3 + i * 3, 4 + i * 3, 5 + i * 3);
        object(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw} {ph}] /Resources << /XObject << /Im{i} {image_id} 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .as_bytes(),
        );
        debug_assert_eq!(offsets.len(), page_id);
        let draw = format!("q {w:.2} 0 0 {h:.2} {x:.2} {y:.2} cm /Im{i} Do Q");
        object(
            &mut out,
            &mut offsets,
            format!("<< /Length {} >>\nstream\n{draw}\nendstream", draw.len()).as_bytes(),
        );
        let mut image = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /{} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            page.width,
            page.height,
            if page.gray { "DeviceGray" } else { "DeviceRGB" },
            page.jpeg.len()
        )
        .into_bytes();
        image.extend_from_slice(&page.jpeg);
        image.extend_from_slice(b"\nendstream");
        object(&mut out, &mut offsets, &image);
    }
    let xref = out.len();
    out.extend_from_slice(
        format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).as_bytes(),
    );
    for offset in &offsets {
        out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn file_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(windows)]
mod wic {
    use super::{file_name, Page, Shrink, MAX_PICTURE_BYTES, MAX_PIXELS};
    use std::path::Path;
    use windows::{
        core::{Interface, HSTRING, PWSTR},
        Win32::{
            Foundation::GENERIC_READ,
            Graphics::Imaging::*,
            System::{
                Com::{
                    CoCreateInstance, CoInitializeEx, CoUninitialize, IStream,
                    StructuredStorage::{PROPBAG2, PROPVARIANT},
                    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, STATFLAG_NONAME, STATSTG,
                    STREAM_SEEK_SET,
                },
                Variant::VARIANT,
            },
            UI::Shell::SHCreateMemStream,
        },
    };

    pub(crate) struct Com(bool);
    impl Com {
        pub(crate) fn enter() -> Self {
            Self(unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok())
        }
    }
    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                unsafe { CoUninitialize() };
            }
        }
    }

    pub(crate) struct Picture {
        pub source: IWICBitmapSource,
        pub width: u32,
        pub height: u32,
        pub alpha: bool,
        pub png: bool,
    }

    fn factory() -> Result<IWICImagingFactory, String> {
        unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER) }
            .map_err(|_| "Windows picture support isn't available".to_string())
    }

    fn orientation(frame: &IWICBitmapFrameDecode) -> u16 {
        (|| -> windows::core::Result<u16> {
            let reader = unsafe { frame.GetMetadataQueryReader() }?;
            for query in ["/app1/ifd/{ushort=274}", "/ifd/{ushort=274}"] {
                let mut value = PROPVARIANT::default();
                if unsafe { reader.GetMetadataByName(&HSTRING::from(query), &mut value) }.is_ok() {
                    if let Ok(v) = u16::try_from(&value) {
                        return Ok(v);
                    }
                }
            }
            Ok(1)
        })()
        .unwrap_or(1)
    }

    pub(crate) fn open(f: &IWICImagingFactory, path: &Path) -> Result<Picture, String> {
        let unreadable = || format!("Windows couldn't open the picture “{}”", file_name(path));
        if std::fs::metadata(path).map(|m| m.len()).unwrap_or(u64::MAX) > MAX_PICTURE_BYTES {
            return Err(format!("“{}” is too large (over 200 MB)", file_name(path)));
        }
        unsafe {
            let decoder = f
                .CreateDecoderFromFilename(
                    &HSTRING::from(path.as_os_str()),
                    None,
                    GENERIC_READ,
                    WICDecodeMetadataCacheOnDemand,
                )
                .map_err(|_| unreadable())?;
            let png = decoder.GetContainerFormat().ok() == Some(GUID_ContainerFormatPng);
            let frame = decoder.GetFrame(0).map_err(|_| unreadable())?;
            let alpha = frame
                .GetPixelFormat()
                .ok()
                .and_then(|format| f.CreateComponentInfo(&format).ok())
                .and_then(|info| info.cast::<IWICPixelFormatInfo2>().ok())
                .and_then(|info| info.SupportsTransparency().ok())
                .is_some_and(|b| b.as_bool());
            let transform = match orientation(&frame) {
                2 => WICBitmapTransformFlipHorizontal,
                3 => WICBitmapTransformRotate180,
                4 => WICBitmapTransformFlipVertical,
                5 => WICBitmapTransformOptions(
                    WICBitmapTransformRotate90.0 | WICBitmapTransformFlipHorizontal.0,
                ),
                6 => WICBitmapTransformRotate90,
                7 => WICBitmapTransformOptions(
                    WICBitmapTransformRotate270.0 | WICBitmapTransformFlipHorizontal.0,
                ),
                8 => WICBitmapTransformRotate270,
                _ => WICBitmapTransformRotate0,
            };
            let source: IWICBitmapSource = if transform == WICBitmapTransformRotate0 {
                frame.cast().map_err(|_| unreadable())?
            } else {
                let rotator = f.CreateBitmapFlipRotator().map_err(|_| unreadable())?;
                rotator
                    .Initialize(&frame, transform)
                    .map_err(|_| unreadable())?;
                rotator.cast().map_err(|_| unreadable())?
            };
            let (mut width, mut height) = (0, 0);
            source
                .GetSize(&mut width, &mut height)
                .map_err(|_| unreadable())?;
            if width == 0 || height == 0 || u64::from(width) * u64::from(height) > MAX_PIXELS {
                return Err(format!("“{}” is too large to work with", file_name(path)));
            }
            Ok(Picture {
                source,
                width,
                height,
                alpha,
                png,
            })
        }
    }

    fn scaled(
        f: &IWICImagingFactory,
        picture: &Picture,
        width: u32,
        height: u32,
    ) -> Result<IWICBitmapSource, String> {
        if (width, height) == (picture.width, picture.height) {
            return Ok(picture.source.clone());
        }
        unsafe {
            let scaler = f.CreateBitmapScaler().map_err(|e| e.message())?;
            scaler
                .Initialize(
                    &picture.source,
                    width,
                    height,
                    WICBitmapInterpolationModeHighQualityCubic,
                )
                .map_err(|e| e.message())?;
            scaler.cast().map_err(|e| e.message())
        }
    }

    /// Encodes as JPEG (quality 0–1) or PNG into memory.
    fn encode(
        f: &IWICImagingFactory,
        source: &IWICBitmapSource,
        png: bool,
        quality: f32,
        gray: bool,
    ) -> Result<Vec<u8>, String> {
        let failed = |_| "Windows couldn't save the picture".to_string();
        unsafe {
            let format = if png {
                GUID_WICPixelFormat32bppBGRA
            } else if gray {
                GUID_WICPixelFormat8bppGray
            } else {
                GUID_WICPixelFormat24bppBGR
            };
            let converter = f.CreateFormatConverter().map_err(failed)?;
            converter
                .Initialize(
                    source,
                    &format,
                    WICBitmapDitherTypeNone,
                    None,
                    0.0,
                    WICBitmapPaletteTypeCustom,
                )
                .map_err(failed)?;
            let stream: IStream = SHCreateMemStream(None).ok_or("Out of memory")?;
            let container = if png {
                GUID_ContainerFormatPng
            } else {
                GUID_ContainerFormatJpeg
            };
            let encoder = f
                .CreateEncoder(&container, std::ptr::null())
                .map_err(failed)?;
            encoder
                .Initialize(&stream, WICBitmapEncoderNoCache)
                .map_err(failed)?;
            let (mut frame, mut bag) = (None, None);
            encoder
                .CreateNewFrame(&mut frame, &mut bag)
                .map_err(failed)?;
            let frame = frame.ok_or("Windows couldn't save the picture")?;
            if let (false, Some(bag)) = (png, bag.as_ref()) {
                let mut name: Vec<u16> = "ImageQuality".encode_utf16().chain([0]).collect();
                let option = PROPBAG2 {
                    pstrName: PWSTR(name.as_mut_ptr()),
                    ..Default::default()
                };
                let value = VARIANT::from(quality.clamp(0.05, 1.0));
                let _ = bag.Write(1, &option, &value);
            }
            frame.Initialize(bag.as_ref()).map_err(failed)?;
            let (mut width, mut height) = (0, 0);
            converter.GetSize(&mut width, &mut height).map_err(failed)?;
            frame.SetSize(width, height).map_err(failed)?;
            let mut pixel = format;
            frame.SetPixelFormat(&mut pixel).map_err(failed)?;
            frame
                .WriteSource(&converter, std::ptr::null())
                .map_err(failed)?;
            frame.Commit().map_err(failed)?;
            encoder.Commit().map_err(failed)?;
            let mut stat = STATSTG::default();
            stream.Stat(&mut stat, STATFLAG_NONAME).map_err(failed)?;
            let size = usize::try_from(stat.cbSize).map_err(|_| "The picture is too large")?;
            stream.Seek(0, STREAM_SEEK_SET, None).map_err(failed)?;
            let mut bytes = vec![0u8; size];
            let mut read = 0u32;
            stream
                .Read(bytes.as_mut_ptr().cast(), size as u32, Some(&mut read))
                .ok()
                .map_err(failed)?;
            bytes.truncate(read as usize);
            Ok(bytes)
        }
    }

    pub(crate) fn new_factory() -> Result<IWICImagingFactory, String> {
        factory()
    }

    /// A smaller copy: PNG stays PNG (and pictures with transparency become
    /// PNG); everything else is saved as JPEG.
    pub(crate) fn shrink(
        f: &IWICImagingFactory,
        path: &Path,
        size: Shrink,
    ) -> Result<(Vec<u8>, bool), String> {
        let picture = open(f, path)?;
        let (width, height) = size.size(picture.width, picture.height);
        let png = picture.png || picture.alpha;
        let source = scaled(f, &picture, width, height)?;
        Ok((encode(f, &source, png, 0.82, false)?, png))
    }

    /// One PDF page per picture, at most 2,400 px on the long side.
    pub(crate) fn page(f: &IWICImagingFactory, path: &Path) -> Result<Page, String> {
        let picture = open(f, path)?;
        let (width, height) = Shrink::LongSide(2400).size(picture.width, picture.height);
        let source = scaled(f, &picture, width, height)?;
        Ok(Page {
            width,
            height,
            gray: false,
            jpeg: encode(f, &source, false, 0.9, false)?,
        })
    }
}

#[cfg(windows)]
pub(crate) use wic::{new_factory, page, shrink, Com};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrink_sizes_never_grow() {
        assert_eq!(Shrink::parse(""), Shrink::DEFAULT);
        assert_eq!(Shrink::parse("1280px"), Shrink::LongSide(1280));
        assert_eq!(Shrink::parse("to 50%"), Shrink::Percent(50));
        assert_eq!(Shrink::parse("half size"), Shrink::Percent(50));
        assert_eq!(Shrink::parse("3"), Shrink::DEFAULT);
        assert_eq!(Shrink::LongSide(1920).size(4000, 3000), (1920, 1440));
        assert_eq!(Shrink::LongSide(1920).size(800, 600), (800, 600));
        assert_eq!(Shrink::Percent(50).size(1001, 3), (501, 2));
    }

    #[test]
    fn pdf_has_one_page_per_picture_and_a_valid_xref() {
        let jpeg = vec![0xFF, 0xD8, 0xFF, 0xD9];
        let pages = [
            Page {
                width: 300,
                height: 200,
                gray: false,
                jpeg: jpeg.clone(),
            },
            Page {
                width: 100,
                height: 400,
                gray: true,
                jpeg,
            },
        ];
        let bytes = pdf(&pages);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("/Count 2 /Kids [3 0 R 6 0 R]"));
        assert!(text.contains("/MediaBox [0 0 842 595]"));
        assert!(text.contains("/MediaBox [0 0 595 842]"));
        assert!(text.contains("/ColorSpace /DeviceGray"));
        // Every xref entry points at its "N 0 obj" header (byte offsets).
        let xref = bytes.windows(6).rposition(|w| w == b"\nxref\n").unwrap() + 1;
        let tail = String::from_utf8(bytes[xref..].to_vec()).unwrap();
        let entries: Vec<usize> = tail
            .lines()
            .skip(3)
            .take(8)
            .map(|l| l[..10].parse().unwrap())
            .collect();
        for (i, offset) in entries.iter().enumerate() {
            assert!(bytes[*offset..].starts_with(format!("{} 0 obj", i + 1).as_bytes()));
        }
        let start: usize = tail.lines().rev().nth(1).unwrap().parse().unwrap();
        assert_eq!(start, xref);
    }

    #[test]
    fn recognises_pictures() {
        assert!(is_picture(std::path::Path::new("C:\\a\\Photo.JPG")));
        assert!(is_picture(std::path::Path::new("x.webp")));
        assert!(!is_picture(std::path::Path::new("x.pdf")));
    }
}
