---
id: PREVIEW
goals: [STEER-BY-SPECS, FEELS-NATIVE]
journey: read
owner: hien
---

# Review a design inside Plumb

An HTML design opens in a tab, rendered by the system's own web engine, next to the specs it shows. The owner reviews what a spec looks like without leaving Plumb, and Source is one key away.

## Purpose

Today a design opens in the system browser. The browser knows nothing about specs, so the owner reads the spec in Plumb, switches app, finds the state, and switches back. Once there, they stop reading the intent. The Designs view shows a picture of each design, but a picture cannot be scrolled, sized or clicked, and components that need scripts don't show. macOS already ships a web engine (WebKit), so rendering in Plumb adds almost nothing to the app's size.

## Specs

- **PREVIEW-1** Opening an HTML design shows it rendered in a Preview tab, with its scripts and the design system's styles, instead of sending it to the system browser.
  - Done when: on examples/shopfront, clicking `intent/designs/coupon-field.html` in the project panel opens a tab named coupon-field whose screenshot shows the three states drawn with the sf-input, sf-button and sf-message components; the release Plumb.app grows by less than 1 MB; and the first frame with no Preview tab open is unchanged (the web engine starts only when a Preview opens).
  - Follows: RULE-READ-FIRST, RULE-BUDGETS, RULE-QUIET-LOOK
  - Needs: SHELL-1, DESIGNS-1
  - Decided by: DEC-WEBVIEW
- **PREVIEW-2** ⌘/ switches a Preview tab to Source and back, as it does for Markdown.
  - Done when: in a Preview tab of coupon-field, ⌘/ shows its HTML in Source at the top, and ⌘/ again shows the rendered page at the same scroll position.
  - Follows: RULE-READ-FIRST, RULE-SAME-LOOK
  - Needs: PREVIEW-1
- **PREVIEW-3** A Preview reloads when its file, or a file in `designs/system/` it uses, changes on disk, and keeps its scroll position.
  - Done when: with coupon-field scrolled to its last state, changing a label in coupon-field.html from another editor shows the new label within 500 ms with the same state in view; changing `designs/system/tokens.css` reloads it too.
  - Follows: RULE-BUDGETS
  - Needs: PREVIEW-1
- **PREVIEW-4** A bar above the page lists the design's states; clicking one scrolls to it and shows the specs and rules it proves, as links.
  - Done when: on coupon-field the bar reads empty · valid · invalid; clicking invalid scrolls its `data-state` section to the top and lists CHECKOUT-6 and RULE-COPY, each opening its target on click and showing its hover card.
  - Follows: RULE-ONE-ENGINE, RULE-SAME-LOOK
  - Needs: PREVIEW-1
- **PREVIEW-5** Width buttons show the page at Desktop (1280), Tablet (768) and Mobile (375) wide, centred in the tab.
  - Done when: clicking Mobile on coupon-field gives a screenshot whose page area is 375 points wide, the choice is kept per tab, and Fit returns to the tab's width.
  - Needs: PREVIEW-1
- **PREVIEW-6** A design can read only files under `intent/designs/` and reach no network; a link to anything else opens in the system browser.
  - Done when: in a fixture design, an image from `https://` and a `fetch` of a file outside `intent/designs/` both fail and the page still renders; clicking an `https://` link opens the system browser and leaves the tab as it was.
  - Follows: RULE-LOCAL-WRITES
  - Needs: PREVIEW-1
- **PREVIEW-7** Hover cards, menus, quick open and dialogs always draw above a Preview, never under it.
  - Done when: a screenshot run that opens quick open (⌘P) and then a hover card over a Preview tab shows both whole.
  - Follows: RULE-QUIET-LOOK
  - Needs: PREVIEW-1
- **PREVIEW-8** Where the web engine isn't available (Linux), a design opens in the system browser, as before.
  - Done when: the Linux build compiles, and clicking a design there opens it in the browser; the Designs view's double-click keeps opening the browser on every platform.
  - Checked by: command `cargo test -p plumb-web`
  - Checked by: hand: hien
  - Follows: RULE-ONE-RESULT
  - Needs: PREVIEW-1

## Not doing

- Editing a design visually. Designs change in Source, in the person's editor, or with Claude.
- Showing how a design changed between two refs. It belongs with `plumb diff` (STEER-2), after Phase 2.
- Rendering any web page that isn't a design under `intent/designs/`. URLs keep opening in the browser.
- Bundling a browser engine. Only the one the system ships.

## Notes

This reverses a line in DESIGNS (Not doing: "Rendering HTML inside Plumb") and the architecture's "no web view" principle. DEC-WEBVIEW records why. The proposal is a WKWebView added as a child of Plumb's window and kept at the tab's bounds, through `objc2-web-kit` (the `objc2` crates are already in the tree) rather than `wry`, which brings more than macOS needs. A native view draws above GPUI's own layer, so PREVIEW-7 means hiding the view, or showing a still of it, while an overlay is open.

Today, clicking a design in the project panel and in a link's hover card opens the browser (v1-scope "Project panel"). After PREVIEW-1 they open a Preview tab; the Designs card's double-click stays as it is, so the browser is one click away.
