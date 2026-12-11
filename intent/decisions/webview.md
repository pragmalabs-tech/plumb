---
id: DEC-WEBVIEW
decided_by: hien
date: 2026-12-11
---

# Render designs inside Plumb with the system web view

How Plumb shows an HTML design so the owner can review it next to its specs.

## Question

Designs open in the system browser, and the Designs view shows a still picture from Quick Look. The architecture says "no web view", because a bundled engine would break the size budget. Should Plumb render designs itself, and how?

## Options

- **System web view (WKWebView) through objc2-web-kit** Live, scrollable pages with scripts, at any width. macOS ships the engine, so the app grows by well under 1 MB; the `objc2` crates are already in the tree. The native view draws above GPUI, so overlays need care. macOS only; Linux keeps the browser.
- **System web view through wry** The same engine, plus Windows and Linux, but more crates than macOS needs.
- **Full-size Quick Look picture in a tab** No new dependency and nothing drawn above GPUI, but static: no scrolling inside the page, no scripts, no widths.
- **Keep the browser** No work, and the owner keeps leaving Plumb to review a design.

## Choice

**System web view through objc2-web-kit**, created only when a Preview tab opens, limited to `intent/designs/` with no network. "No web view" in the architecture now means no bundled engine. The specs are in PREVIEW.
