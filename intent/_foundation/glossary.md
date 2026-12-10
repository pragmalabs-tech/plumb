# Glossary

## Terms

- **Goal** A result the business wants, with a number.
- **Feature** A file that groups specs and says which goals they serve.
- **Spec** One thing that should be true for a user, with a way to check it.
- **Rule** Something every spec must respect, often taken from a doc outside `intent/`.
- **Ledger** The one table that holds every spec's status and its evidence.
- **Issue** A problem the parser found, with a code, a position and a message that says what to do.
- **Context** The spec, node or issue the person is looking at, which Insert and Fix with Claude use.
- **Dock** The right-hand panel with the current view's tab and the Terminal tab.

## How words

Words that describe how Plumb is built, not what a person gets. A spec containing one is reported, unless it sits under `## Notes`.

- HashMap, Vec, struct, trait, mutex, thread, async, crate, regex, GPUI, pulldown-cmark, saphyr, html5ever, alacritty, serde
