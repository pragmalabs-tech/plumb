//! WKWebView through objc2-web-kit (DEC-WEBVIEW).

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send};
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSView, NSWorkspace};
use objc2_foundation::{
    NSDictionary, NSError, NSNumber, NSObject, NSObjectNSKeyValueCoding, NSObjectProtocol, NSPoint,
    NSRect, NSSize, NSString, NSURL,
};
use objc2_web_kit::{
    WKContentRuleList, WKContentRuleListStore, WKNavigation, WKNavigationAction,
    WKNavigationActionPolicy, WKNavigationDelegate, WKWebView, WKWebViewConfiguration,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use crate::{Done, Frame};

struct Ivars {
    folder_url: String,
    /// A scroll position to restore when the next load finishes (PREVIEW-3).
    restore: Cell<Option<f64>>,
}

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "PlumbWebNavigation"]
    #[ivars = Ivars]
    struct Navigation;

    unsafe impl NSObjectProtocol for Navigation {}

    unsafe impl WKNavigationDelegate for Navigation {
        #[unsafe(method(webView:decidePolicyForNavigationAction:decisionHandler:))]
        fn decide(
            &self,
            _web: &WKWebView,
            action: &WKNavigationAction,
            handler: &block2::DynBlock<dyn Fn(WKNavigationActionPolicy)>,
        ) {
            let url = unsafe { action.request().URL() };
            let text = url
                .as_ref()
                .and_then(|u| u.absoluteString())
                .map(|s| s.to_string())
                .unwrap_or_default();
            if crate::stays(&text, &self.ivars().folder_url) {
                handler.call((WKNavigationActionPolicy::Allow,));
                return;
            }
            // PREVIEW-6: anything outside the designs folder goes to the system browser, and
            // the preview stays as it was. Only for a link the person clicked in the page.
            let main = unsafe { action.targetFrame() }.is_some_and(|f| unsafe { f.isMainFrame() });
            if main && let Some(url) = url {
                NSWorkspace::sharedWorkspace().openURL(&url);
            }
            handler.call((WKNavigationActionPolicy::Cancel,));
        }

        #[unsafe(method(webView:didFinishNavigation:))]
        fn finished(&self, web: &WKWebView, _navigation: Option<&WKNavigation>) {
            if let Some(y) = self.ivars().restore.take() {
                let js = NSString::from_str(&format!("window.scrollTo(0, {y})"));
                unsafe { web.evaluateJavaScript_completionHandler(&js, None) };
            }
        }
    }
);

impl Navigation {
    fn new(mtm: MainThreadMarker, folder_url: String) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars {
            folder_url,
            restore: Cell::new(None),
        });
        unsafe { msg_send![super(this), init] }
    }
}

/// What waits for the content rules: the page is loaded only once the network is blocked.
#[derive(Default)]
struct Gate {
    ready: Cell<bool>,
    pending: RefCell<Option<PathBuf>>,
}

/// A web view on top of an app window, limited to one folder (PREVIEW-1, PREVIEW-6).
pub struct WebView {
    web: Retained<WKWebView>,
    /// The app's view (GPUI's), whose coordinates frames are given in.
    app: Retained<NSView>,
    nav: Retained<Navigation>,
    folder: PathBuf,
    gate: Rc<Gate>,
}

fn file_url(path: &Path, dir: bool) -> Retained<NSURL> {
    let s = NSString::from_str(&path.to_string_lossy());
    NSURL::fileURLWithPath_isDirectory(&s, dir)
}

fn load_now(web: &WKWebView, file: &Path, folder: &Path) {
    unsafe {
        web.loadFileURL_allowingReadAccessToURL(&file_url(file, false), &file_url(folder, true))
    };
}

impl WebView {
    /// A hidden web view over `window`, reading only `folder`. `None` when the window is not
    /// an AppKit window or this isn't the main thread.
    pub fn new(window: &impl HasWindowHandle, folder: &Path) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        // SAFETY: the handle's view is the app window's live NSView, used on the main thread.
        let app: Retained<NSView> =
            unsafe { Retained::retain(handle.ns_view.as_ptr().cast::<NSView>()) }?;
        // The app's view hosts a Metal layer, and AppKit doesn't support subviews in a
        // layer-hosting view (GPUI stops presenting frames). The web view goes beside it, in
        // the view that holds it, and above it.
        let host = unsafe { app.superview() }?;
        let folder = folder.canonicalize().ok()?;
        let folder_url = file_url(&folder, true).absoluteString()?.to_string();

        let config = unsafe { WKWebViewConfiguration::new(mtm) };
        // A design's `<script type="module">` is a file URL like the page, and WebKit loads it
        // only with file access from file URLs. Reads stay inside the folder: the read-access
        // URL and the content rules below both limit them.
        unsafe {
            config.preferences().setValue_forKey(
                Some(&NSNumber::new_bool(true)),
                &NSString::from_str("allowFileAccessFromFileURLs"),
            )
        };
        let frame = NSRect::new(NSPoint::new(0., 0.), NSSize::new(1., 1.));
        let web = unsafe {
            WKWebView::initWithFrame_configuration(WKWebView::alloc(mtm), frame, &config)
        };
        let nav = Navigation::new(mtm, folder_url.clone());
        unsafe { web.setNavigationDelegate(Some(ProtocolObject::from_ref(&*nav))) };
        web.setHidden(true);
        host.addSubview(&web);

        // PREVIEW-6: no network and no file outside the folder, before anything loads.
        let gate = Rc::new(Gate::default());
        let store = unsafe { WKContentRuleListStore::defaultStore(mtm) }?;
        let done = {
            let gate = gate.clone();
            let web = web.clone();
            let folder = folder.clone();
            RcBlock::new(move |list: *mut WKContentRuleList, err: *mut NSError| {
                // SAFETY: WebKit passes a live rule list or null.
                match unsafe { list.as_ref() } {
                    Some(list) => {
                        unsafe {
                            web.configuration()
                                .userContentController()
                                .addContentRuleList(list)
                        };
                        gate.ready.set(true);
                        if let Some(file) = gate.pending.borrow_mut().take() {
                            load_now(&web, &file, &folder);
                        }
                    }
                    None => {
                        let why = unsafe { err.as_ref() }
                            .map(|e| e.localizedDescription().to_string())
                            .unwrap_or_default();
                        eprintln!(
                            "plumb: the preview's content rules failed, so it stays empty: {why}"
                        );
                    }
                }
            })
        };
        let rules = NSString::from_str(&crate::rules(&folder_url));
        unsafe {
            store.compileContentRuleListForIdentifier_encodedContentRuleList_completionHandler(
                Some(&NSString::from_str("plumb-preview")),
                Some(&rules),
                Some(&done),
            )
        };
        Some(Self {
            web,
            app,
            nav,
            folder,
            gate,
        })
    }

    /// Shows `file`, a file under the folder.
    pub fn load(&self, file: &Path) {
        let file = file.canonicalize().unwrap_or_else(|_| file.to_owned());
        if self.gate.ready.get() {
            load_now(&self.web, &file, &self.folder);
        } else {
            *self.gate.pending.borrow_mut() = Some(file);
        }
    }

    /// Loads the page again and returns to where it was scrolled (PREVIEW-3).
    pub fn reload(&self) {
        let nav = self.nav.clone();
        let web = self.web.clone();
        self.eval(
            "String(window.scrollY)",
            Some(Box::new(move |y: Option<String>| {
                nav.ivars().restore.set(y.and_then(|y| y.parse().ok()));
                // From origin: a plain reload can keep the old stylesheet from the cache.
                unsafe { web.reloadFromOrigin() };
            })),
        );
    }

    /// Places the view, in window points from the top-left corner.
    pub fn set_frame(&self, f: Frame) {
        // The app's view is not flipped: its origin is the bottom-left corner.
        let height = self.app.bounds().size.height;
        let rect = NSRect::new(NSPoint::new(f.x, height - f.y - f.h), NSSize::new(f.w, f.h));
        let rect = match unsafe { self.web.superview() } {
            Some(host) => self.app.convertRect_toView(rect, Some(&host)),
            None => rect,
        };
        if self.web.frame() != rect {
            self.web.setFrame(rect);
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if self.web.isHidden() == visible {
            self.web.setHidden(!visible);
        }
    }

    /// Runs `js` in the page; `done` gets its result when it is a string.
    pub fn eval(&self, js: &str, done: Option<Done<String>>) {
        let js = NSString::from_str(js);
        let Some(done) = done else {
            unsafe { self.web.evaluateJavaScript_completionHandler(&js, None) };
            return;
        };
        let done = Cell::new(Some(done));
        let block = RcBlock::new(move |value: *mut AnyObject, _err: *mut NSError| {
            // SAFETY: WebKit passes a live object or null.
            let text = unsafe { value.as_ref() }
                .and_then(|v| v.downcast_ref::<NSString>())
                .map(|s| s.to_string());
            if let Some(done) = done.take() {
                done(text);
            }
        });
        unsafe {
            self.web
                .evaluateJavaScript_completionHandler(&js, Some(&block))
        };
    }

    /// The page as it is drawn now, as PNG bytes, for screenshots and for drawing under
    /// overlays (PREVIEW-7).
    pub fn snapshot(&self, done: Done<Vec<u8>>) {
        let done = Cell::new(Some(done));
        let block = RcBlock::new(move |image: *mut NSImage, _err: *mut NSError| {
            // SAFETY: WebKit passes a live image or null.
            let png = unsafe { image.as_ref() }
                .and_then(|i| i.TIFFRepresentation())
                .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
                .and_then(|rep| unsafe {
                    rep.representationUsingType_properties(
                        NSBitmapImageFileType::PNG,
                        &NSDictionary::new(),
                    )
                })
                .map(|data| data.to_vec());
            if let Some(done) = done.take() {
                done(png);
            }
        });
        unsafe {
            self.web
                .takeSnapshotWithConfiguration_completionHandler(None, &block)
        };
    }
}

impl Drop for WebView {
    fn drop(&mut self) {
        self.web.removeFromSuperview();
    }
}
