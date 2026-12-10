//! Pictures of designs for the Designs view (DESIGNS-8). macOS Quick Look (`qlmanage`, part
//! of the system) renders each design's HTML to a PNG on a background thread. The PNGs live
//! in `~/Library/Caches/Plumb/thumbs/`, keyed by a hash of the file's path and text, so a
//! design is drawn again only after it changes, and nothing is ever written to the repo.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether this platform can make pictures. Elsewhere the card shows its state names.
pub const SUPPORTED: bool = cfg!(target_os = "macos");

/// Side of the square picture, in pixels. Cards show its top part.
const SIZE: u32 = 600;

fn cache_dir() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    Some(home.join("Library/Caches/Plumb/thumbs"))
}

/// Where the picture of `rel` with this `text` is kept. It only exists once made.
pub fn path_for(rel: &str, text: &str) -> Option<PathBuf> {
    let mut h = DefaultHasher::new();
    rel.hash(&mut h);
    text.hash(&mut h);
    SIZE.hash(&mut h);
    Some(cache_dir()?.join(format!("{:016x}.png", h.finish())))
}

/// Makes the picture of the HTML file `abs` at `out`. Blocking: call it off the main thread.
pub fn make(abs: &Path, out: &Path) -> Result<(), String> {
    let dir = out.parent().ok_or("no cache folder")?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    // qlmanage names its output `<file name>.png` in the folder given; use a scratch folder
    // per picture so two designs with one name never collide, then move it into place.
    let scratch = dir.join(format!(
        "tmp-{}",
        out.file_stem().and_then(|s| s.to_str()).unwrap_or("x")
    ));
    std::fs::create_dir_all(&scratch).map_err(|e| e.to_string())?;
    let status = Command::new("qlmanage")
        .arg("-t")
        .arg("-s")
        .arg(SIZE.to_string())
        .arg("-o")
        .arg(&scratch)
        .arg(abs)
        .output()
        .map_err(|e| format!("qlmanage: {e}"))?;
    let name = abs
        .file_name()
        .map(|n| format!("{}.png", n.to_string_lossy()))
        .ok_or("no file name")?;
    let made = scratch.join(name);
    let result = if made.exists() {
        std::fs::rename(&made, out).map_err(|e| e.to_string())
    } else {
        Err(format!(
            "qlmanage made no picture: {}",
            String::from_utf8_lossy(&status.stderr).trim()
        ))
    };
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_changes_with_the_text_only() {
        let a = path_for("intent/designs/a.html", "<p>1</p>");
        assert_eq!(a, path_for("intent/designs/a.html", "<p>1</p>"));
        assert_ne!(a, path_for("intent/designs/a.html", "<p>2</p>"));
        assert_ne!(a, path_for("intent/designs/b.html", "<p>1</p>"));
    }
}
