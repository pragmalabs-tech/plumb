//! plumb-ui: Plumb's look, reusable by any GPUI app (architecture §7).
//!
//! Rules: no intent types here (a `Pill` takes a tone, not a status), and every primitive
//! appears in the gallery example (`cargo run -p plumb-ui --example gallery`).

pub mod bars;
pub mod board;
pub mod button;
pub mod check;
pub mod chip;
pub mod code;
pub mod diagram;
pub mod graph;
pub mod hover_card;
pub mod menu;
pub mod page;
pub mod panel;
pub mod pill;
pub mod rich_text;
pub mod row;
pub mod segmented;
pub mod select;
pub mod select_text;
pub mod tab_strip;
pub mod text;
pub mod theme;
pub mod tokens;

pub use bars::{status_bar, title_bar, title_bar_control};
pub use button::{Button, ButtonKind};
pub use check::Check;
pub use chip::Chip;
pub use diagram::{Diagram, DiagramEdge, DiagramNode, Flow, Line, NodeShape};
pub use hover_card::HoverCard;
pub use menu::{Menu, MenuItem};
pub use page::{Choice, Went};
pub use panel::PanelHead;
pub use pill::{Pill, legend};
pub use rich_text::{Look, RichText, Span, TextBase};
pub use row::Row;
pub use segmented::{Segment, Segmented};
pub use select::Select;
pub use select_text::{Picked, Selectable};
pub use tab_strip::{TabItem, TabStrip};
pub use text::{caption, dotted_link, id_label, mono, tip};
pub use theme::{Theme, theme};
pub use tokens::{Hue, Tone};

use std::rc::Rc;

use gpui_kit::{App, ClickEvent, Window};

/// A click handler that primitives can clone into several elements.
pub type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
/// A handler that gets the index of the item that was picked.
pub type OnIndex = Rc<dyn Fn(usize, &mut Window, &mut App)>;
/// A right-click: where it happened, in window coordinates, for placing a menu.
pub type OnRightClick = Rc<dyn Fn(gpui_kit::Point<gpui_kit::Pixels>, &mut Window, &mut App)>;
/// A right-click on the item at an index.
pub type OnIndexRightClick =
    Rc<dyn Fn(usize, gpui_kit::Point<gpui_kit::Pixels>, &mut Window, &mut App)>;
