//! BRAND-4: every picture the README names exists, so its front page never shows a broken
//! image. Pictures are `src="…"`, `srcset="…"` and Markdown `](…)` paths that end in an image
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
    assert!(
        named.iter().any(|p| p.ends_with("read.png")),
        "the README shows the Read view: {named:?}"
    );
    let missing: Vec<&String> = named.iter().filter(|p| !root.join(p).is_file()).collect();
    assert!(
        missing.is_empty(),
        "the README names pictures that don't exist: {missing:?}"
    );
}

#[test]
fn a_missing_picture_is_found() {
    let named = pictures("![x](docs/nope.png) <img src=\"a.svg\"> [link](https://x.org/a.png)");
    assert_eq!(named, vec!["a.svg", "docs/nope.png"]);
}
