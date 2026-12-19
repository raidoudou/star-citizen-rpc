//! Listing source images and exporting square crops. No Tauri here, so it is testable.

use std::fs;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage};
use serde::{Deserialize, Serialize};

/// Extensions the tool opens (what the `image` features in Cargo.toml can decode).
pub const EXTENSIONS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp"];

/// Name of the folder the crops are written to, next to the source images.
pub const OUTPUT_DIR: &str = "output";

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    /// Images to crop, in order.
    pub files: Vec<String>,
    /// Where the crops go: `output` next to the first opened file or folder.
    pub out_dir: Option<String>,
}

/// Turns dropped or picked paths into the ordered list of images to crop.
/// A folder adds its images (not its subfolders); the `output` folder is never read back.
pub fn expand(paths: &[PathBuf]) -> Batch {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut base: Option<PathBuf> = None;
    for p in paths {
        if p.is_dir() {
            base.get_or_insert_with(|| p.clone());
            let Ok(entries) = fs::read_dir(p) else { continue };
            let mut found: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|f| f.is_file() && is_image(f))
                .collect();
            found.sort_by_key(|f| natural_key(f));
            files.extend(found);
        } else if p.is_file() && is_image(p) {
            if base.is_none() {
                base = p.parent().map(Path::to_path_buf);
            }
            files.push(p.clone());
        }
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|f| seen.insert(f.clone()));
    Batch {
        files: files.iter().map(|f| f.to_string_lossy().into_owned()).collect(),
        out_dir: base.map(|b| b.join(OUTPUT_DIR).to_string_lossy().into_owned()),
    }
}

/// Sort key that puts `img2` before `img10`.
fn natural_key(path: &Path) -> Vec<(String, u64)> {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let mut key = Vec::new();
    let mut text = String::new();
    let mut digits = String::new();
    for c in name.chars() {
        if c.is_ascii_digit() {
            digits.push(c);
        } else {
            if !digits.is_empty() {
                key.push((std::mem::take(&mut text), digits.parse().unwrap_or(u64::MAX)));
                digits.clear();
            }
            text.push(c);
        }
    }
    key.push((text, digits.parse().unwrap_or(0)));
    key
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    /// PNG when the crop has transparent pixels, JPG otherwise.
    Auto,
    Jpg,
    Png,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportRequest {
    pub source: String,
    /// Crop square, in pixels of the image as displayed (EXIF orientation applied).
    pub x: f64,
    pub y: f64,
    pub size: f64,
    pub format: Format,
    /// File name without extension, already cleaned by the frontend.
    pub file_stem: String,
    pub out_dir: String,
    /// Side of the exported square.
    pub out_size: u32,
    /// The file this image was saved as before (going back and saving again): replaced.
    pub previous: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub file_name: String,
    /// The crop had fewer source pixels than the output: it was enlarged.
    pub upscaled: bool,
}

pub const JPEG_QUALITY: u8 = 90;

pub fn load(path: &Path) -> Result<DynamicImage, String> {
    let reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| format!("Lecture de {} impossible : {e}", path.display()))?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("Format non reconnu ({}) : {e}", path.display()))?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut img = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("Décodage de {} impossible : {e}", path.display()))?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// Clamps the requested square inside the image; returns (x, y, side) in whole pixels.
pub fn clamp_square(w: u32, h: u32, x: f64, y: f64, size: f64) -> (u32, u32, u32) {
    let max = w.min(h).max(1);
    let side = (size.round().max(1.0) as u32).min(max);
    let x = (x.round().max(0.0) as u32).min(w - side);
    let y = (y.round().max(0.0) as u32).min(h - side);
    (x, y, side)
}

fn has_transparency(img: &DynamicImage) -> bool {
    img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 255)
}

/// JPG has no alpha: transparent areas become black instead of leftover colour values.
fn flatten_on_black(img: &DynamicImage) -> RgbImage {
    let rgba = img.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let k = |c: u8| ((c as u16 * a as u16 + 127) / 255) as u8;
        Rgb([k(r), k(g), k(b)])
    })
}

/// `stem.ext`, or `stem_2.ext`, `stem_3.ext`… when taken by another image of the batch.
fn free_path(dir: &Path, stem: &str, ext: &str, previous: Option<&Path>) -> PathBuf {
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}_{n}.{ext}") };
        let candidate = dir.join(name);
        if !candidate.exists() || previous == Some(candidate.as_path()) {
            return candidate;
        }
        n += 1;
    }
}

pub fn export(req: &ExportRequest) -> Result<ExportResult, String> {
    let stem = req.file_stem.trim();
    if stem.is_empty() || stem.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
        return Err(format!("Nom de fichier invalide : « {stem} »"));
    }
    let img = load(Path::new(&req.source))?;
    let (x, y, side) = clamp_square(img.width(), img.height(), req.x, req.y, req.size);
    let cropped = img.crop_imm(x, y, side, side);
    let out = cropped.resize_exact(req.out_size, req.out_size, FilterType::Lanczos3);

    let png = match req.format {
        Format::Png => true,
        Format::Jpg => false,
        Format::Auto => has_transparency(&cropped),
    };
    let ext = if png { "png" } else { "jpg" };

    let dir = PathBuf::from(&req.out_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("Création de {} impossible : {e}", dir.display()))?;
    let previous = req.previous.as_deref().map(Path::new);
    let path = free_path(&dir, stem, ext, previous);

    let file = fs::File::create(&path).map_err(|e| format!("Écriture de {} impossible : {e}", path.display()))?;
    let mut writer = std::io::BufWriter::new(file);
    let written = if png {
        out.to_rgba8().write_with_encoder(PngEncoder::new(&mut writer))
    } else {
        flatten_on_black(&out).write_with_encoder(JpegEncoder::new_with_quality(&mut writer, JPEG_QUALITY))
    };
    written.map_err(|e| format!("Encodage de {} impossible : {e}", path.display()))?;
    drop(writer);

    // Saved again under another name or format: the old file goes.
    if let Some(prev) = previous {
        if prev != path && prev.starts_with(&dir) {
            let _ = fs::remove_file(prev);
        }
    }

    Ok(ExportResult {
        file_name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        upscaled: side < req.out_size,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    #[test]
    fn clamp_keeps_the_square_inside() {
        assert_eq!(clamp_square(2000, 1000, 1500.0, -20.0, 1400.0), (1000, 0, 1000));
        assert_eq!(clamp_square(800, 600, 100.4, 50.6, 300.0), (100, 51, 300));
    }

    #[test]
    fn natural_order() {
        let mut v: Vec<PathBuf> = ["b10.png", "b2.png", "a.png"].iter().map(PathBuf::from).collect();
        v.sort_by_key(|p| natural_key(p));
        assert_eq!(v, ["a.png", "b2.png", "b10.png"].iter().map(PathBuf::from).collect::<Vec<_>>());
    }

    fn request(dir: &Path, src: &Path, stem: &str, format: Format, previous: Option<String>) -> ExportRequest {
        ExportRequest {
            source: src.to_string_lossy().into(),
            x: 100.0,
            y: 0.0,
            size: 200.0,
            format,
            file_stem: stem.into(),
            out_dir: dir.join(OUTPUT_DIR).to_string_lossy().into(),
            out_size: 64,
            previous,
        }
    }

    #[test]
    fn exports_and_picks_format() {
        let dir = tempfile::tempdir().unwrap();
        let opaque = dir.path().join("opaque.png");
        RgbaImage::from_pixel(400, 200, Rgba([200, 10, 10, 255])).save(&opaque).unwrap();
        let clear = dir.path().join("clear.png");
        RgbaImage::from_pixel(400, 200, Rgba([0, 0, 0, 0])).save(&clear).unwrap();

        let a = export(&request(dir.path(), &opaque, "ship", Format::Auto, None)).unwrap();
        assert_eq!(a.file_name, "ship.jpg");
        assert!(a.upscaled == false);
        let img = image::open(&a.path).unwrap();
        assert_eq!((img.width(), img.height()), (64, 64));

        let b = export(&request(dir.path(), &clear, "logo", Format::Auto, None)).unwrap();
        assert_eq!(b.file_name, "logo.png");

        // Same name from another image: numbered, not overwritten.
        let c = export(&request(dir.path(), &opaque, "ship", Format::Auto, None)).unwrap();
        assert_eq!(c.file_name, "ship_2.jpg");

        // Saved again under a new name: the previous file is removed.
        let d = export(&request(dir.path(), &opaque, "renamed", Format::Png, Some(c.path.clone()))).unwrap();
        assert_eq!(d.file_name, "renamed.png");
        assert!(!Path::new(&c.path).exists());

        // Saved again under the same name: overwritten in place.
        let e = export(&request(dir.path(), &opaque, "ship", Format::Auto, Some(a.path.clone()))).unwrap();
        assert_eq!(e.file_name, "ship.jpg");
    }

    #[test]
    fn expand_lists_folder_images_and_output_dir() {
        let dir = tempfile::tempdir().unwrap();
        for n in ["b.jpg", "a.PNG", "notes.txt"] {
            fs::write(dir.path().join(n), b"x").unwrap();
        }
        fs::create_dir(dir.path().join(OUTPUT_DIR)).unwrap();
        let batch = expand(&[dir.path().to_path_buf()]);
        let names: Vec<_> = batch.files.iter().map(|f| Path::new(f).file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["a.PNG", "b.jpg"]);
        assert_eq!(batch.out_dir.unwrap(), dir.path().join(OUTPUT_DIR).to_string_lossy());
    }

    #[test]
    fn rejects_bad_names() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("s.png");
        RgbaImage::from_pixel(10, 10, Rgba([1, 1, 1, 255])).save(&src).unwrap();
        assert!(export(&request(dir.path(), &src, "a/b", Format::Auto, None)).is_err());
        assert!(export(&request(dir.path(), &src, "  ", Format::Auto, None)).is_err());
    }
}
