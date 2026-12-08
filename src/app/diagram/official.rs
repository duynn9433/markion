//! Optional rendering through the official Mermaid library.
//!
//! The app shows the built-in render first, then runs an external renderer for
//! visible diagrams and keeps its PNG on disk. Nothing here runs unless the
//! renderer is installed and the preference is on.
//!
//! Renderer contract: `<renderer> <output.png> <light|dark>` with the diagram
//! source on stdin. The PNG has two pixels per presented pixel.

use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use markion::external_command::{
    CommandCancellation, ExternalCommandLimits, ExternalCommandRequest,
    run_external_command_with_stdin,
};
use sha2::{Digest, Sha256};

use super::*;

/// Change when the renderer's output for the same input changes.
const CACHE_VERSION: &str = "mermaid-cli-12.2.0/1";
const SCALE: f32 = 2.0;
const TIMEOUT: Duration = Duration::from_secs(45);

/// The installed renderer, if any. `MARKION_MERMAID_RENDERER` overrides the
/// default location. Tests never pick up a user's installation.
pub(super) fn renderer() -> Option<PathBuf> {
    let path = match std::env::var_os("MARKION_MERMAID_RENDERER") {
        Some(path) => PathBuf::from(path),
        None if cfg!(test) => return None,
        None => PathBuf::from(std::env::var_os("HOME")?).join(".local/opt/markion-mermaid/render"),
    };
    path.is_file().then_some(path)
}

fn theme_name(theme: DiagramTheme) -> &'static str {
    match theme {
        DiagramTheme::Light => "light",
        DiagramTheme::Dark => "dark",
    }
}

fn cache_directory() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".cache")))?;
    Some(base.join("markion/mermaid"))
}

/// Where the render of `source` is kept.
pub(super) fn cached_png(source: &str, theme: DiagramTheme) -> Option<PathBuf> {
    let mut hash = Sha256::new();
    // The renderer's settings file is part of the key, so that changing the
    // style redraws cached diagrams.
    static SETTINGS: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
        renderer()
            .and_then(|path| fs::read(path.with_file_name("shared.mjs")).ok())
            .unwrap_or_default()
    });
    let settings: &[u8] = &SETTINGS;
    for part in [
        CACHE_VERSION.as_bytes(),
        settings,
        theme_name(theme).as_bytes(),
        source.as_bytes(),
    ] {
        hash.update(part);
        hash.update([0]);
    }
    let name: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    Some(cache_directory()?.join(format!("{name}.png")))
}

/// Runs the renderer and leaves its PNG at `output`.
pub(super) fn render_to(
    renderer: &Path,
    source: &str,
    theme: DiagramTheme,
    output: &Path,
) -> Result<(), String> {
    let directory = output.parent().ok_or("cache path has no parent")?;
    fs::create_dir_all(directory).map_err(|error| error.to_string())?;
    let result = run_external_command_with_stdin(
        &ExternalCommandRequest {
            program: renderer.to_path_buf(),
            arguments: vec![output.into(), OsString::from(theme_name(theme))],
            working_directory: directory.to_path_buf(),
        },
        source.as_bytes(),
        ExternalCommandLimits {
            timeout: TIMEOUT,
            max_stdout_bytes: 64 * 1024,
            max_stderr_bytes: 64 * 1024,
        },
        &CommandCancellation::default(),
    )
    .map_err(|error| error.to_string())?;
    if result.success() && output.is_file() {
        Ok(())
    } else {
        Err(format!(
            "{:?} {:?}: {}",
            result.termination,
            result.status_code,
            String::from_utf8_lossy(&result.stderr)
        ))
    }
}

/// Decodes a cached PNG into the premultiplied BGRA raster GPUI presents,
/// downscaled when it would not fit the diagram cache.
pub(super) fn load(
    path: &Path,
    max_raster_bytes: usize,
) -> Option<(Arc<RenderImage>, Size<Pixels>)> {
    let mut reader = image::ImageReader::open(path).ok()?;
    reader.set_format(image::ImageFormat::Png);
    let mut pixels = reader.decode().ok()?.into_rgba8();
    let (full_width, full_height) = pixels.dimensions();
    if full_width == 0 || full_height == 0 {
        return None;
    }
    let presentation = size(
        px(full_width as f32 / SCALE),
        px(full_height as f32 / SCALE),
    );

    let bytes = full_width as f64 * full_height as f64 * 4.0;
    let fit = (max_raster_bytes as f64 / bytes)
        .sqrt()
        .min(DIAGRAM_MAX_RASTER_EDGE as f64 / full_width.max(full_height) as f64);
    if fit < 1.0 {
        pixels = image::imageops::resize(
            &pixels,
            ((full_width as f64 * fit) as u32).max(1),
            ((full_height as f64 * fit) as u32).max(1),
            image::imageops::FilterType::Triangle,
        );
    }

    for pixel in pixels.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let premultiply = |c: u8| ((c as u16 * a as u16 + 127) / 255) as u8;
        pixel.0 = [premultiply(b), premultiply(g), premultiply(r), a];
    }
    Some((
        Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])),
        presentation,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_name_depends_on_source_and_theme() {
        let a = cached_png("graph TD; A-->B", DiagramTheme::Light);
        assert_eq!(a, cached_png("graph TD; A-->B", DiagramTheme::Light));
        assert_ne!(a, cached_png("graph TD; A-->B", DiagramTheme::Dark));
        assert_ne!(a, cached_png("graph TD; A-->C", DiagramTheme::Light));
    }

    #[test]
    fn png_is_premultiplied_bgra_at_half_size_and_fits_the_budget() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("d.png");
        image::RgbaImage::from_pixel(40, 20, image::Rgba([200, 100, 0, 128]))
            .save(&path)
            .unwrap();

        let (image, presented) = load(&path, 1 << 20).unwrap();
        assert_eq!(presented, size(px(20.), px(10.)));
        assert_eq!(&image.as_bytes(0).unwrap()[..4], &[0, 50, 100, 128]);

        let (small, presented) = load(&path, 800).unwrap();
        assert!(small.as_bytes(0).unwrap().len() <= 800);
        assert_eq!(presented, size(px(20.), px(10.)));
    }

    #[test]
    fn unreadable_png_is_ignored() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("d.png");
        fs::write(&path, b"not a png").unwrap();
        assert!(load(&path, 1 << 20).is_none());
    }
}
