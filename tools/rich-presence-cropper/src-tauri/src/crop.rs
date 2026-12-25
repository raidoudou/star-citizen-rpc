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

/// The ship images of the RPC, in the repository the tool was built from. Missing elsewhere: then none are offered.
pub const APP_SHIPS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../assets/game/ships");

#[derive(Debug, Serialize)]
pub struct ShipImages {
    pub output: Vec<String>,
    pub app: Vec<String>,
}

/// The images right in a folder; none when it does not exist.
pub fn images_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let paths = entries.flatten().map(|e| e.path());
    paths.filter(|p| p.is_file() && is_image(p)).map(|p| p.to_string_lossy().into_owned()).collect()
}

pub fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.contains(&e.to_ascii_lowercase().as_str()))
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    pub path: String,
    /// Subfolder of the opened folder the image is in, empty at its top level.
    pub sub_dir: String,
    /// Last change of the file (Unix ms): tells a replaced image from one already handled.
    pub modified: u64,
}

fn modified_ms(path: &Path) -> u64 {
    fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis() as u64)
}

#[derive(Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    /// Images to crop, in order.
    pub files: Vec<Source>,
    /// Where the crops go: `output` next to the first opened file or folder.
    pub out_dir: Option<String>,
}

/// Turns dropped or picked paths into the ordered list of images to crop.
/// A folder adds its images, then those of its subfolders; `output` folders are never read back.
pub fn expand(paths: &[PathBuf]) -> Batch {
    let mut files: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut base: Option<PathBuf> = None;
    for p in paths {
        if p.is_dir() {
            base.get_or_insert_with(|| p.clone());
            collect(p, Path::new(""), &mut files);
        } else if p.is_file() && is_image(p) {
            if base.is_none() {
                base = p.parent().map(Path::to_path_buf);
            }
            files.push((p.clone(), PathBuf::new()));
        }
    }
    let mut seen = std::collections::HashSet::new();
    files.retain(|(f, _)| seen.insert(f.clone()));
    Batch {
        files: files
            .iter()
            .map(|(f, sub)| Source {
                path: f.to_string_lossy().into_owned(),
                sub_dir: sub.to_string_lossy().into_owned(),
                modified: modified_ms(f),
            })
            .collect(),
        out_dir: base.map(|b| b.join(OUTPUT_DIR).to_string_lossy().into_owned()),
    }
}

/// Adds the images of `dir`, then of its subfolders. Links to folders are not followed (no loops).
fn collect(dir: &Path, sub: &Path, files: &mut Vec<(PathBuf, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    let mut images = Vec::new();
    let mut folders = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            if !entry.file_name().eq_ignore_ascii_case(OUTPUT_DIR) {
                folders.push(path);
            }
        } else if path.is_file() && is_image(&path) {
            images.push(path);
        }
    }
    images.sort_by_key(|p| natural_key(p));
    folders.sort_by_key(|p| natural_key(p));
    files.extend(images.into_iter().map(|p| (p, sub.to_path_buf())));
    for folder in folders {
        collect(&folder, &sub.join(folder.file_name().unwrap_or_default()), files);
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
    /// Other names the same image is saved under (one image for several ships).
    pub links: Vec<String>,
    pub out_dir: String,
    /// Subfolder of `out_dir` to write to, mirroring the source folder; may be empty.
    pub sub_dir: String,
    /// Side of the exported square.
    pub out_size: u32,
    /// The files to replace: this image saved before, or the one it takes the place of.
    pub previous: Vec<String>,
    /// Saved as an extra image of its names (`stem-2`, `stem-3`…), next to their main image.
    #[serde(default)]
    pub extra: bool,
    /// Extra names (`stem-2`) that are taken even when no such file is in the folder.
    #[serde(default)]
    pub taken: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFile {
    pub path: String,
    pub file_name: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    #[serde(flatten)]
    pub main: SavedFile,
    /// The copies under the other names, in the order asked for.
    pub links: Vec<SavedFile>,
    /// The crop had fewer source pixels than the output: it was enlarged.
    pub upscaled: bool,
}

/// Saves an image exported earlier under other names, as is.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyRequest {
    /// The exported file to copy.
    pub image: String,
    pub file_stem: String,
    pub links: Vec<String>,
    pub out_dir: String,
    pub sub_dir: String,
    pub previous: Vec<String>,
    #[serde(default)]
    pub extra: bool,
    #[serde(default)]
    pub taken: Vec<String>,
}

/// Asks which numbers extra images would get, to show the file names before saving.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraRequest {
    pub stems: Vec<String>,
    pub out_dir: String,
    pub sub_dir: String,
    pub taken: Vec<String>,
    pub previous: Vec<String>,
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
/// Files in `replaced` count as free, unless they were just written (`written`).
fn free_path(dir: &Path, stem: &str, ext: &str, replaced: &[PathBuf], written: &[PathBuf]) -> PathBuf {
    let mut n = 1;
    loop {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}_{n}.{ext}") };
        let candidate = dir.join(name);
        if !candidate.exists() || (replaced.contains(&candidate) && !written.contains(&candidate)) {
            return candidate;
        }
        n += 1;
    }
}

/// Number of the extra image `stem-<n>`: the one this image already has among `previous`,
/// else the first free one from 2. The main image `stem.ext` is never touched.
/// Taken: an image file of that name in `dir` whatever its format, and the names in `taken`
/// (the frontend lists the ones of the batch and of the RPC data, as `output` gets emptied).
fn extra_number(dir: &Path, stem: &str, taken: &[String], previous: &[PathBuf]) -> u32 {
    let own = previous
        .iter()
        .filter(|p| p.parent() == Some(dir))
        .filter_map(|p| p.file_stem()?.to_str()?.strip_prefix(stem)?.strip_prefix('-')?.parse::<u32>().ok())
        .filter(|n| *n >= 2)
        .min();
    own.unwrap_or_else(|| {
        let mut n = 2;
        loop {
            let name = format!("{stem}-{n}");
            if !taken.contains(&name) && !EXTENSIONS.iter().any(|e| dir.join(format!("{name}.{e}")).exists()) {
                return n;
            }
            n += 1;
        }
    })
}

/// Number of the extra image `stem-<n>` that already holds these bytes, in one of the folders.
fn twin_number(dirs: &[&Path], stem: &str, bytes: &[u8]) -> Option<u32> {
    let files = dirs.iter().filter_map(|d| fs::read_dir(d).ok()).flatten().flatten().map(|e| e.path());
    files
        .filter(|p| is_image(p))
        .filter_map(|p| {
            let n = p.file_stem()?.to_str()?.strip_prefix(stem)?.strip_prefix('-')?.parse::<u32>().ok()?;
            (n >= 2 && fs::read(&p).ok()? == bytes).then_some(n)
        })
        .min()
}

/// The number each name would get if saved as an extra image now.
pub fn extra_numbers(req: &ExtraRequest) -> Vec<u32> {
    let dir = Path::new(&req.out_dir).join(&req.sub_dir);
    let previous: Vec<PathBuf> = req.previous.iter().map(PathBuf::from).collect();
    req.stems.iter().map(|stem| extra_number(&dir, stem.trim(), &req.taken, &previous)).collect()
}

/// The names to save under, without repeats; refuses the ones that are not plain file names.
fn stems<'a>(main: &'a str, links: &'a [String]) -> Result<Vec<&'a str>, String> {
    let mut stems: Vec<&str> = Vec::new();
    for stem in std::iter::once(main).chain(links.iter().map(String::as_str)) {
        let stem = stem.trim();
        if stem.is_empty() || stem.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|']) {
            return Err(format!("Nom de fichier invalide : « {stem} »"));
        }
        if !stems.contains(&stem) {
            stems.push(stem);
        }
    }
    Ok(stems)
}

/// Writes the same bytes under each name, then removes the replaced files that are left over.
/// With `extra`, each name is saved as the extra image of the number it gives.
fn write_all(
    dir: &Path,
    stems: &[&str],
    ext: &str,
    bytes: &[u8],
    previous: &[PathBuf],
    extra: Option<&dyn Fn(&str) -> u32>,
) -> Result<Vec<SavedFile>, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Création de {} impossible : {e}", dir.display()))?;
    let mut written: Vec<PathBuf> = Vec::new();
    for stem in stems {
        let path = match extra {
            Some(number) => dir.join(format!("{stem}-{}.{ext}", number(stem))),
            None => free_path(dir, stem, ext, previous, &written),
        };
        fs::write(&path, bytes).map_err(|e| format!("Écriture de {} impossible : {e}", path.display()))?;
        written.push(path);
    }
    // Saved again under another name or format: the old files go.
    for old in previous.iter().filter(|p| !written.contains(p) && p.starts_with(dir)) {
        let _ = fs::remove_file(old);
    }
    Ok(written
        .iter()
        .map(|path| SavedFile {
            file_name: path.file_name().unwrap_or_default().to_string_lossy().into_owned(),
            path: path.to_string_lossy().into_owned(),
        })
        .collect())
}

fn result(mut saved: Vec<SavedFile>, upscaled: bool) -> ExportResult {
    ExportResult { main: saved.remove(0), links: saved, upscaled }
}

pub fn export(req: &ExportRequest) -> Result<ExportResult, String> {
    let stems = stems(&req.file_stem, &req.links)?;
    let img = load(Path::new(&req.source))?;
    let (x, y, side) = clamp_square(img.width(), img.height(), req.x, req.y, req.size);
    let cropped = img.crop_imm(x, y, side, side);
    let out = cropped.resize_exact(req.out_size, req.out_size, FilterType::Lanczos3);

    let png = match req.format {
        Format::Png => true,
        Format::Jpg => false,
        Format::Auto => has_transparency(&cropped),
    };

    // Encoded in memory first, so an error never leaves half a file behind.
    let mut writer = std::io::Cursor::new(Vec::new());
    let encoded = if png {
        out.to_rgba8().write_with_encoder(PngEncoder::new(&mut writer))
    } else {
        flatten_on_black(&out).write_with_encoder(JpegEncoder::new_with_quality(&mut writer, JPEG_QUALITY))
    };
    encoded.map_err(|e| format!("Encodage de {} impossible : {e}", stems[0]))?;

    let dir = Path::new(&req.out_dir).join(&req.sub_dir);
    let ext = if png { "png" } else { "jpg" };
    let previous: Vec<PathBuf> = req.previous.iter().map(PathBuf::from).collect();
    let number = |stem: &str| extra_number(&dir, stem, &req.taken, &previous);
    let extra = req.extra.then_some(&number as &dyn Fn(&str) -> u32);
    let saved = write_all(&dir, &stems, ext, &writer.into_inner(), &previous, extra)?;
    Ok(result(saved, side < req.out_size))
}

/// `app`: the images the RPC has. An extra image already there, or in the output folder,
/// keeps its number instead of being saved twice.
pub fn copy(req: &CopyRequest, app: &Path) -> Result<ExportResult, String> {
    let stems = stems(&req.file_stem, &req.links)?;
    let image = Path::new(&req.image);
    let bytes = fs::read(image).map_err(|e| format!("Lecture de {} impossible : {e}", image.display()))?;
    let ext = image.extension().and_then(|e| e.to_str()).unwrap_or("jpg");
    let dir = Path::new(&req.out_dir).join(&req.sub_dir);
    let previous: Vec<PathBuf> = req.previous.iter().map(PathBuf::from).collect();
    let number = |stem: &str| {
        twin_number(&[&dir, app], stem, &bytes).unwrap_or_else(|| extra_number(&dir, stem, &req.taken, &previous))
    };
    let extra = req.extra.then_some(&number as &dyn Fn(&str) -> u32);
    Ok(result(write_all(&dir, &stems, ext, &bytes, &previous, extra)?, false))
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

    fn request(dir: &Path, src: &Path, stem: &str, format: Format, previous: &[&SavedFile]) -> ExportRequest {
        ExportRequest {
            source: src.to_string_lossy().into(),
            x: 100.0,
            y: 0.0,
            size: 200.0,
            format,
            file_stem: stem.into(),
            links: Vec::new(),
            out_dir: dir.join(OUTPUT_DIR).to_string_lossy().into(),
            sub_dir: String::new(),
            out_size: 64,
            previous: previous.iter().map(|f| f.path.clone()).collect(),
            extra: false,
            taken: Vec::new(),
        }
    }

    #[test]
    fn saves_extra_images_under_the_next_free_number() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("s.png");
        RgbaImage::from_pixel(400, 200, Rgba([1, 1, 1, 255])).save(&src).unwrap();
        let out = dir.path().join(OUTPUT_DIR);
        let extra = |stem: &str, format: Format, previous: &[&SavedFile], taken: &[&str]| {
            let mut req = request(dir.path(), &src, stem, format, previous);
            req.extra = true;
            req.taken = taken.iter().map(|t| t.to_string()).collect();
            req
        };

        // Numbers start at 2, with or without a main image, which is left alone.
        let main = export(&request(dir.path(), &src, "ship", Format::Auto, &[])).unwrap();
        let before = fs::read(&main.main.path).unwrap();
        let a = export(&extra("ship", Format::Auto, &[], &[])).unwrap();
        assert_eq!(a.main.file_name, "ship-2.jpg");
        assert_eq!(export(&extra("other", Format::Auto, &[], &[])).unwrap().main.file_name, "other-2.jpg");

        // A number is taken by a file of any format, or by a name listed as taken.
        let b = export(&extra("ship", Format::Png, &[], &["ship-3", "ship-4"])).unwrap();
        assert_eq!(b.main.file_name, "ship-5.png");
        assert_eq!(export(&extra("ship", Format::Auto, &[], &[])).unwrap().main.file_name, "ship-3.jpg");

        // Saved again: it keeps its number, also in another format or once the folder was emptied.
        let again = export(&extra("ship", Format::Auto, &[&b.main], &["ship-3", "ship-4"])).unwrap();
        assert_eq!(again.main.file_name, "ship-5.jpg");
        assert!(!out.join("ship-5.png").exists());
        fs::remove_file(&again.main.path).unwrap();
        assert_eq!(export(&extra("ship", Format::Auto, &[&again.main], &[])).unwrap().main.file_name, "ship-5.jpg");

        // Each linked name gets its own number; what the panel shows before saving is the same.
        let mut req = extra("ship", Format::Auto, &[], &["ship_gs-2"]);
        req.links = vec!["ship_gs".into(), "ship_px".into()];
        let ask = ExtraRequest {
            stems: vec!["ship".into(), "ship_gs".into(), "ship_px".into()],
            out_dir: req.out_dir.clone(),
            sub_dir: String::new(),
            taken: req.taken.clone(),
            previous: Vec::new(),
        };
        assert_eq!(extra_numbers(&ask), [4, 3, 2]);
        let linked = export(&req).unwrap();
        let names: Vec<_> = linked.links.iter().map(|f| f.file_name.as_str()).collect();
        assert_eq!((linked.main.file_name.as_str(), names), ("ship-4.jpg", vec!["ship_gs-3.jpg", "ship_px-2.jpg"]));

        // Turned back into a main image: the extra file goes, the name follows the usual rule.
        let plain = export(&request(dir.path(), &src, "ship", Format::Auto, &[&a.main])).unwrap();
        assert_eq!(plain.main.file_name, "ship_2.jpg");
        assert!(!out.join("ship-2.jpg").exists());
        assert_eq!(fs::read(&main.main.path).unwrap(), before);

        // A copy of an exported image follows the same numbering.
        let image = dir.path().join("new.jpg");
        fs::write(&image, b"new").unwrap();
        let mut req = CopyRequest {
            image: image.to_string_lossy().into(),
            file_stem: "ship".into(),
            links: Vec::new(),
            out_dir: out.to_string_lossy().into(),
            sub_dir: String::new(),
            previous: Vec::new(),
            extra: true,
            taken: Vec::new(),
        };
        let app = dir.path().join("app");
        assert_eq!(copy(&req, &app).unwrap().main.file_name, "ship-2.jpg");

        // Copied again: the same file, also when only the RPC still has it.
        req.taken = vec!["ship-2".into(), "ship-7".into()];
        assert_eq!(copy(&req, &app).unwrap().main.file_name, "ship-2.jpg");
        fs::remove_file(out.join("ship-2.jpg")).unwrap();
        fs::create_dir(&app).unwrap();
        fs::write(app.join("ship-7.jpg"), b"new").unwrap();
        assert_eq!(copy(&req, &app).unwrap().main.file_name, "ship-7.jpg");
    }

    #[test]
    fn exports_and_picks_format() {
        let dir = tempfile::tempdir().unwrap();
        let opaque = dir.path().join("opaque.png");
        RgbaImage::from_pixel(400, 200, Rgba([200, 10, 10, 255])).save(&opaque).unwrap();
        let clear = dir.path().join("clear.png");
        RgbaImage::from_pixel(400, 200, Rgba([0, 0, 0, 0])).save(&clear).unwrap();

        let a = export(&request(dir.path(), &opaque, "ship", Format::Auto, &[])).unwrap();
        assert_eq!(a.main.file_name, "ship.jpg");
        assert!(a.upscaled == false);
        let img = image::open(&a.main.path).unwrap();
        assert_eq!((img.width(), img.height()), (64, 64));

        let b = export(&request(dir.path(), &clear, "logo", Format::Auto, &[])).unwrap();
        assert_eq!(b.main.file_name, "logo.png");

        // Same name from another image: numbered, not overwritten.
        let c = export(&request(dir.path(), &opaque, "ship", Format::Auto, &[])).unwrap();
        assert_eq!(c.main.file_name, "ship_2.jpg");

        // Saved again under a new name: the previous file is removed.
        let d = export(&request(dir.path(), &opaque, "renamed", Format::Png, &[&c.main])).unwrap();
        assert_eq!(d.main.file_name, "renamed.png");
        assert!(!Path::new(&c.main.path).exists());

        // Saved again under the same name: overwritten in place.
        let e = export(&request(dir.path(), &opaque, "ship", Format::Auto, &[&a.main])).unwrap();
        assert_eq!(e.main.file_name, "ship.jpg");
    }

    #[test]
    fn expand_lists_folder_images_and_output_dir() {
        let dir = tempfile::tempdir().unwrap();
        for n in ["b.jpg", "a.PNG", "notes.txt"] {
            fs::write(dir.path().join(n), b"x").unwrap();
        }
        fs::create_dir(dir.path().join(OUTPUT_DIR)).unwrap();
        let batch = expand(&[dir.path().to_path_buf()]);
        let names: Vec<_> = batch.files.iter().map(|f| Path::new(&f.path).file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["a.PNG", "b.jpg"]);
        assert_eq!(batch.out_dir.unwrap(), dir.path().join(OUTPUT_DIR).to_string_lossy());
    }

    #[test]
    fn expand_reads_subfolders_but_not_output() {
        let dir = tempfile::tempdir().unwrap();
        for n in ["top.png", "ships/b10.jpg", "ships/b2.jpg", "places/moons/ita.png", "output/old.jpg", "ships/Output/old.jpg"] {
            let path = dir.path().join(n);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"x").unwrap();
        }
        let batch = expand(&[dir.path().to_path_buf()]);
        let found: Vec<_> = batch
            .files
            .iter()
            .map(|f| (f.sub_dir.replace('\\', "/"), Path::new(&f.path).file_name().unwrap().to_str().unwrap()))
            .collect();
        let expected = [("", "top.png"), ("places/moons", "ita.png"), ("ships", "b2.jpg"), ("ships", "b10.jpg")];
        assert_eq!(found, expected.map(|(sub, name)| (sub.to_string(), name)));
    }

    #[test]
    fn exports_into_the_same_subfolder() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("s.png");
        RgbaImage::from_pixel(400, 200, Rgba([1, 1, 1, 255])).save(&src).unwrap();
        let mut req = request(dir.path(), &src, "ita", Format::Auto, &[]);
        req.sub_dir = "places/moons".into();
        let first = export(&req).unwrap();
        assert_eq!(Path::new(&first.main.path), dir.path().join("output/places/moons/ita.jpg"));
        // Saving again replaces the file instead of numbering it.
        req.previous = vec![first.main.path.clone()];
        assert_eq!(export(&req).unwrap().main.path, first.main.path);
    }

    #[test]
    fn saves_one_image_under_several_names() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("s.png");
        RgbaImage::from_pixel(400, 200, Rgba([1, 1, 1, 255])).save(&src).unwrap();
        let out = dir.path().join(OUTPUT_DIR);
        let names = |r: &ExportResult| r.links.iter().map(|f| f.file_name.clone()).collect::<Vec<_>>();

        let mut req = request(dir.path(), &src, "ship", Format::Auto, &[]);
        req.links = vec!["ship_gs".into(), "ship".into(), "ship_px".into()];
        let first = export(&req).unwrap();
        assert_eq!(first.main.file_name, "ship.jpg");
        assert_eq!(names(&first), ["ship_gs.jpg", "ship_px.jpg"]);
        // The shape the frontend reads.
        let json = serde_json::to_value(&first).unwrap();
        assert_eq!((&json["fileName"], &json["links"][0]["fileName"]), (&"ship.jpg".into(), &"ship_gs.jpg".into()));
        assert_eq!(fs::read(out.join("ship.jpg")).unwrap(), fs::read(out.join("ship_px.jpg")).unwrap());

        // Saved again with one name less: its file goes, the others are replaced in place.
        req.links = vec!["ship_px".into()];
        req.previous = std::iter::once(&first.main).chain(&first.links).map(|f| f.path.clone()).collect();
        let second = export(&req).unwrap();
        assert_eq!((second.main.file_name.as_str(), names(&second)), ("ship.jpg", vec!["ship_px.jpg".to_string()]));
        assert!(!out.join("ship_gs.jpg").exists());
        assert_eq!(fs::read_dir(&out).unwrap().count(), 2);

        // A bad linked name is refused before anything is written.
        req.links = vec!["a/b".into()];
        assert!(export(&req).is_err());
    }

    #[test]
    fn copies_an_exported_image_under_another_name() {
        let dir = tempfile::tempdir().unwrap();
        let image = dir.path().join("corsair.jpg");
        fs::write(&image, b"corsair").unwrap();
        fs::write(dir.path().join("old.jpg"), b"old").unwrap();
        let mut req = CopyRequest {
            image: image.to_string_lossy().into(),
            file_stem: "corsair_se".into(),
            links: vec!["corsair_px".into()],
            out_dir: dir.path().to_string_lossy().into(),
            sub_dir: String::new(),
            previous: vec![dir.path().join("old.jpg").to_string_lossy().into()],
            extra: false,
            taken: Vec::new(),
        };
        let done = copy(&req, dir.path()).unwrap();
        assert_eq!((done.main.file_name.as_str(), done.links[0].file_name.as_str()), ("corsair_se.jpg", "corsair_px.jpg"));
        assert_eq!(fs::read(&done.main.path).unwrap(), b"corsair");
        assert!(image.exists() && !dir.path().join("old.jpg").exists());

        // An image that is gone changes nothing.
        req.image = dir.path().join("gone.jpg").to_string_lossy().into();
        req.previous = vec![done.main.path.clone()];
        assert!(copy(&req, dir.path()).is_err() && Path::new(&done.main.path).exists());
    }

    #[test]
    fn lists_the_images_of_the_rpc() {
        let ships = images_in(Path::new(APP_SHIPS));
        assert!(ships.iter().any(|p| Path::new(p).file_name().unwrap() == "drak_corsair.jpg"));
        assert!(images_in(Path::new("missing folder")).is_empty());
    }

    #[test]
    fn rejects_bad_names() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("s.png");
        RgbaImage::from_pixel(10, 10, Rgba([1, 1, 1, 255])).save(&src).unwrap();
        assert!(export(&request(dir.path(), &src, "a/b", Format::Auto, &[])).is_err());
        assert!(export(&request(dir.path(), &src, "  ", Format::Auto, &[])).is_err());
    }
}
