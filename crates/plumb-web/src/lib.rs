//! The system web view, for design previews (DEC-WEBVIEW, PREVIEW-1..8).
//!
//! On macOS a [`WebView`] is a WKWebView added on top of the app window's view. It reads only
//! the folder it was made for, reaches no network, and sends links that leave that folder to
//! the system browser (PREVIEW-6). Elsewhere [`available`] is false and [`WebView::new`]
//! gives `None`, so the app keeps opening designs in the browser (PREVIEW-8).
//!
//! It knows nothing of intent files or of GPUI: the app gives it a window, a folder, a file
//! and a frame in window points (top-left origin).

#[cfg(not(target_os = "macos"))]
use std::path::Path;

#[cfg(not(target_os = "macos"))]
use raw_window_handle::HasWindowHandle;

/// A rectangle in window points, from the window's top-left corner.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Called once with a value, or `None` when there is none.
pub type Done<T> = Box<dyn FnOnce(Option<T>)>;

/// Whether this platform has the web view.
pub fn available() -> bool {
    cfg!(target_os = "macos")
}

/// The content rule list that blocks every load except files under `folder_url`: the
/// network and the rest of the disk (PREVIEW-6). `folder_url` is a `file://` URL ending in
/// `/`.
pub fn rules(folder_url: &str) -> String {
    let mut re = String::from("^");
    for c in folder_url.chars() {
        if ".*+?^$()[]{}|\\".contains(c) {
            re.push('\\');
        }
        re.push(c);
    }
    let json = re.replace('\\', "\\\\").replace('"', "\\\"");
    format!(
        "[{{\"trigger\":{{\"url-filter\":\".*\"}},\"action\":{{\"type\":\"block\"}}}},\
         {{\"trigger\":{{\"url-filter\":\"{json}\"}},\"action\":{{\"type\":\"ignore-previous-rules\"}}}}]"
    )
}

/// Whether a navigation to `url` stays in the preview: only files under `folder_url`.
/// Anything else is opened in the system browser instead.
pub fn stays(url: &str, folder_url: &str) -> bool {
    url.starts_with(folder_url) || url == "about:blank"
}

#[cfg(target_os = "macos")]
mod mac;
#[cfg(target_os = "macos")]
pub use mac::WebView;

/// Where there is no web view, none can be made.
#[cfg(not(target_os = "macos"))]
pub enum WebView {}

#[cfg(not(target_os = "macos"))]
impl WebView {
    pub fn new(_window: &impl HasWindowHandle, _folder: &Path) -> Option<Self> {
        None
    }
    pub fn load(&self, _file: &Path) {
        match *self {}
    }
    pub fn reload(&self) {
        match *self {}
    }
    pub fn set_frame(&self, _frame: Frame) {
        match *self {}
    }
    pub fn set_visible(&self, _visible: bool) {
        match *self {}
    }
    pub fn eval(&self, _js: &str, _done: Option<Done<String>>) {
        match *self {}
    }
    pub fn snapshot(&self, _done: Done<Vec<u8>>) {
        match *self {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_let_only_the_folder_through() {
        let r = rules("file:///Users/a/shop%20front/intent/designs/");
        assert!(r.contains(r#"{"url-filter":".*"},"action":{"type":"block"}"#));
        assert!(r.contains(
            r#""url-filter":"^file:///Users/a/shop%20front/intent/designs/"},"action":{"type":"ignore-previous-rules"}"#
        ));
        let dots = rules("file:///a.b/");
        assert!(dots.contains(r#"^file:///a\\.b/"#), "{dots}");
    }

    #[test]
    fn only_files_in_the_folder_stay() {
        let f = "file:///r/intent/designs/";
        assert!(stays("file:///r/intent/designs/coupon-field.html", f));
        assert!(stays("file:///r/intent/designs/system/button.html#x", f));
        assert!(!stays("file:///r/intent/goals/a.md", f));
        assert!(!stays("https://example.com/", f));
    }
}
