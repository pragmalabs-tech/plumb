//! Syntax colours for code in rendered text (code blocks in Read), from the same
//! tree-sitter highlighter and theme the Source editor uses, so both views colour code alike.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::Rope;
use gpui_kit::component::highlighter::{Language, SyntaxHighlighter};
use gpui_kit::{App, Global, Hsla, SharedString};

/// Colours for byte ranges of a piece of code.
pub type Colors = Rc<Vec<(Range<usize>, Hsla)>>;

#[derive(Default)]
struct Cache(HashMap<(SharedString, SharedString), Colors>);

impl Global for Cache {}

/// The highlighter's name for a fence language if Plumb can colour it (`sh` → `bash`),
/// else `None`.
pub fn known_language(lang: &str) -> Option<SharedString> {
    let lang = match lang {
        "rs" => "rust",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" => "typescript",
        "yml" => "yaml",
        "py" => "python",
        "shell" | "zsh" | "console" | "shellsession" => "bash",
        "md" => "markdown",
        "htm" | "xhtml" => "html",
        l => l,
    };
    match Language::from_str(lang) {
        Language::Plain => None,
        l => Some(l.name().into()),
    }
}

/// The syntax colours for `text` in `lang`, cached by language and text. Empty when the
/// language is unknown.
pub fn colors(lang: &str, text: &str, cx: &mut App) -> Colors {
    let Some(name) = known_language(lang) else {
        return Rc::default();
    };
    let key = (name.clone(), SharedString::from(text.to_owned()));
    if let Some(c) = cx.try_global::<Cache>().and_then(|c| c.0.get(&key)) {
        return c.clone();
    }
    let mut h = SyntaxHighlighter::new(&name);
    h.update(None, &Rope::from_str(text), None);
    let theme = cx.theme().highlight_theme.clone();
    let out: Colors = Rc::new(
        h.styles(&(0..text.len()), &*theme)
            .into_iter()
            .filter_map(|(r, s)| Some((r, s.color?)))
            .collect(),
    );
    cx.default_global::<Cache>().0.insert(key, out.clone());
    out
}
