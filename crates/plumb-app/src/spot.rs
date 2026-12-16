//! Where something is on the screen, so that the steps of a screenshot press it as a person does:
//! with the mouse, where it was drawn. The app itself is built without this.

/// Marks the box it's put in, which must be `relative` or `absolute`.
#[cfg(not(feature = "shot"))]
pub fn spot(_: impl FnOnce() -> String) -> Option<gpui_kit::AnyElement> {
    None
}

#[cfg(feature = "shot")]
pub use marks::{at, forget, spot};

#[cfg(feature = "shot")]
mod marks {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use gpui_kit::*;

    thread_local! {
        static SEEN: RefCell<BTreeMap<String, Bounds<Pixels>>> = RefCell::default();
    }

    pub fn spot(name: impl FnOnce() -> String) -> Option<AnyElement> {
        let name = name();
        let mark = canvas(
            move |b, _, _| SEEN.with_borrow_mut(|s| s.insert(name, b)),
            |_, _, _, _| {},
        );
        Some(mark.absolute().inset_0().into_any_element())
    }

    /// Before a frame is drawn: only what is in it counts.
    pub fn forget() {
        SEEN.with_borrow_mut(BTreeMap::clear);
    }

    pub fn at(name: &str) -> Option<Bounds<Pixels>> {
        SEEN.with_borrow(|s| s.get(name).copied())
    }
}
