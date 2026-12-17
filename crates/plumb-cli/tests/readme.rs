//! BRAND-4: every picture the README names exists, so its front page never shows a broken
//! image, and it opens with what Plumb is and how to get it. BRAND-3: no picture of a view that is
//! gone stays in docs/screenshots. Pictures are `src="…"`, `srcset="…"` and Markdown `](…)` paths that end in an image
//! or video extension; web addresses are left alone.

use std::path::Path;

const PICTURES: &[&str] = &[".png", ".svg", ".gif", ".jpg", ".jpeg", ".mp4", ".webp"];

/// The text after each `open` up to the next `close`.
fn between<'a>(text: &'a str, open: &str, close: char) -> Vec<&'a str> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(at) = rest.find(open) {
        rest = &rest[at + open.len()..];
        let end = rest.find(close).unwrap_or(rest.len());
        out.push(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

fn pictures(readme: &str) -> Vec<String> {
    let mut found: Vec<&str> = between(readme, "src=\"", '"');
    found.extend(between(readme, "srcset=\"", '"'));
    found.extend(between(readme, "](", ')'));
    found
        .into_iter()
        .map(|p| p.split_whitespace().next().unwrap_or("").to_owned())
        .filter(|p| !p.contains("://"))
        .filter(|p| PICTURES.iter().any(|ext| p.to_lowercase().ends_with(ext)))
        .collect()
}

#[test]
fn every_picture_the_readme_names_exists() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let readme = std::fs::read_to_string(root.join("README.md")).expect("README.md");
    let named = pictures(&readme);
    for shown in ["wordmark.svg", "project.png", "loop.gif"] {
        assert!(
            named.iter().any(|p| p.ends_with(shown)),
            "the README shows {shown}: {named:?}"
        );
    }
    let missing: Vec<&String> = named.iter().filter(|p| !root.join(p).is_file()).collect();
    assert!(
        missing.is_empty(),
        "the README names pictures that don't exist: {missing:?}"
    );
}

/// What comes before the first heading of a section is what people see first.
#[test]
fn the_readme_opens_with_plumb() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let readme = std::fs::read_to_string(root.join("README.md")).expect("README.md");
    let first = readme.split("\n## ").next().unwrap_or("");
    let mut from = 0;
    for part in [
        "design/brand/wordmark.svg",
        "**Plumb is ",
        "install.sh | sh -s -- --app\n",
        "install.sh | sh\n",
        "Plumb-macos.dmg",
        "docs/screenshots/project.png",
    ] {
        let at = first[from..].find(part);
        from += at.unwrap_or_else(|| panic!("the README opens without {part}, in this order"));
    }
}

/// Each picture there is one that `scripts/screenshots.sh` or `scripts/loop.sh` makes.
#[test]
fn no_old_picture_is_left() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dir = std::fs::read_dir(root.join("docs/screenshots")).expect("docs/screenshots");
    let mut there: Vec<String> = dir
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| !n.starts_with('.'))
        .collect();
    there.sort();
    let made = [
        "agents.png",
        "board.png",
        "discuss.png",
        "loop.gif",
        "page.png",
        "project.png",
    ];
    assert_eq!(there, made);
}

#[test]
fn a_missing_picture_is_found() {
    let named = pictures("![x](docs/nope.png) <img src=\"a.svg\"> [link](https://x.org/a.png)");
    assert_eq!(named, vec!["a.svg", "docs/nope.png"]);
}
