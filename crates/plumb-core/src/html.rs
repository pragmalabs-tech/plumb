//! Designs and component pages (format-spec §4).
//!
//! A small tolerant scanner instead of a full HTML parser: designs only need tags,
//! attributes, comments and text, with exact positions. Unclosed or odd markup never stops
//! the scan; it just ends the current token.

use std::ops::Range;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attr {
    pub name: String,
    pub value: String,
    /// Byte offset of the value (inside the quotes).
    pub value_at: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tok {
    Comment {
        text: String,
        at: usize,
    },
    Start {
        name: String,
        at: usize,
        attrs: Vec<Attr>,
    },
    End {
        name: String,
    },
    Text {
        range: Range<usize>,
    },
}

pub fn scan(src: &str) -> Vec<Tok> {
    let b = src.as_bytes();
    let len = b.len();
    let mut out = Vec::new();
    let mut i = 0;
    let find = |from: usize, pat: &str| src.get(from..).and_then(|s| s.find(pat)).map(|j| from + j);
    while i < len {
        let rest = src.get(i..).unwrap_or("");
        if rest.starts_with("<!--") {
            let end = find(i + 4, "-->").unwrap_or(len);
            out.push(Tok::Comment {
                text: src.get(i + 4..end).unwrap_or("").to_owned(),
                at: i,
            });
            i = (end + 3).min(len);
        } else if rest.starts_with("<!") || rest.starts_with("<?") {
            i = find(i, ">").map_or(len, |j| j + 1);
        } else if rest.starts_with("</") {
            let name: String = rest
                .get(2..)
                .unwrap_or("")
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                .collect();
            out.push(Tok::End {
                name: name.to_ascii_lowercase(),
            });
            i = find(i, ">").map_or(len, |j| j + 1);
        } else if rest.starts_with('<') && b.get(i + 1).is_some_and(u8::is_ascii_alphabetic) {
            let (tok, next) = start_tag(src, i);
            let raw_text = match &tok {
                Tok::Start { name, .. } if name == "script" || name == "style" => {
                    Some(name.clone())
                }
                _ => None,
            };
            out.push(tok);
            i = next;
            if let Some(name) = raw_text {
                // Skip script and style bodies: no links inside.
                let close = format!("</{name}");
                let lower = src.get(i..).unwrap_or("").to_ascii_lowercase();
                i = lower.find(&close).map_or(len, |j| i + j);
            }
        } else {
            let end = src
                .get(i + 1..)
                .and_then(|s| s.find('<'))
                .map_or(len, |j| i + 1 + j);
            out.push(Tok::Text { range: i..end });
            i = end;
        }
    }
    out
}

fn start_tag(src: &str, at: usize) -> (Tok, usize) {
    let b = src.as_bytes();
    let len = b.len();
    let mut i = at + 1;
    let name_start = i;
    while b
        .get(i)
        .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'-')
    {
        i += 1;
    }
    let name = src.get(name_start..i).unwrap_or("").to_ascii_lowercase();
    let mut attrs = Vec::new();
    loop {
        while b.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        match b.get(i) {
            None => break,
            Some(b'>') => {
                i += 1;
                break;
            }
            Some(b'/') => {
                i += 1;
                continue;
            }
            _ => {}
        }
        let an_start = i;
        while b
            .get(i)
            .is_some_and(|c| !c.is_ascii_whitespace() && !matches!(c, b'=' | b'>' | b'/'))
        {
            i += 1;
        }
        let aname = src.get(an_start..i).unwrap_or("").to_ascii_lowercase();
        if i == an_start {
            i += 1; // stray character; move on
            continue;
        }
        while b.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1;
        }
        let (value, value_at) = if b.get(i) == Some(&b'=') {
            i += 1;
            while b.get(i).is_some_and(u8::is_ascii_whitespace) {
                i += 1;
            }
            match b.get(i) {
                Some(&q @ (b'"' | b'\'')) => {
                    let vs = i + 1;
                    let ve = src
                        .get(vs..)
                        .and_then(|s| s.find(q as char))
                        .map_or(len, |j| vs + j);
                    i = (ve + 1).min(len);
                    (src.get(vs..ve).unwrap_or("").to_owned(), vs)
                }
                _ => {
                    let vs = i;
                    while b
                        .get(i)
                        .is_some_and(|c| !c.is_ascii_whitespace() && *c != b'>')
                    {
                        i += 1;
                    }
                    (src.get(vs..i).unwrap_or("").to_owned(), vs)
                }
            }
        } else {
            (String::new(), i)
        };
        attrs.push(Attr {
            name: aname,
            value,
            value_at,
        });
    }
    (Tok::Start { name, at, attrs }, i)
}

/// The `<!-- intent: kind · key: value -->` header: the kind and the pairs (format-spec §11.9).
pub fn header(toks: &[Tok]) -> Option<(String, Vec<(String, String)>)> {
    toks.iter().find_map(|t| match t {
        Tok::Comment { text, .. } => {
            let body = text.trim().strip_prefix("intent:")?;
            let mut parts = body.split('·').map(str::trim);
            let kind = parts.next()?.to_owned();
            let pairs = parts
                .filter_map(|p| p.split_once(':'))
                .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
                .collect();
            Some((kind, pairs))
        }
        _ => None,
    })
}

/// The text of the first `<title>`.
pub fn title(src: &str, toks: &[Tok]) -> Option<String> {
    let at = toks
        .iter()
        .position(|t| matches!(t, Tok::Start { name, .. } if name == "title"))?;
    match toks.get(at + 1)? {
        Tok::Text { range } => Some(src.get(range.clone())?.trim().to_owned()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DESIGN: &str = "<!doctype html>\n<!-- intent: design · id: D-COUPON -->\n<head><title>Coupon field</title><script>if (a < b) { x('#NOPE') }</script></head>\n<p>See #checkout</p>\n<section data-state=\"valid\" data-spec='CHECKOUT-5 CHECKOUT-6' hidden>\n  <sf-input value=SPRING10 tone=\"success\"></sf-input>\n</section>\n";

    #[test]
    fn header_and_title() {
        let toks = scan(DESIGN);
        let (kind, pairs) = header(&toks).unwrap();
        assert_eq!(kind, "design");
        assert_eq!(pairs, vec![("id".to_owned(), "D-COUPON".to_owned())]);
        assert_eq!(title(DESIGN, &toks).as_deref(), Some("Coupon field"));
    }

    #[test]
    fn attributes_keep_value_offsets() {
        let toks = scan(DESIGN);
        let section = toks
            .iter()
            .find_map(|t| match t {
                Tok::Start { name, attrs, .. } if name == "section" => Some(attrs.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(section[1].name, "data-spec");
        assert_eq!(&DESIGN[section[1].value_at..][..10], "CHECKOUT-5");
        assert_eq!(section[2].name, "hidden");
    }

    #[test]
    fn script_bodies_are_skipped() {
        let toks = scan(DESIGN);
        let text: String = toks
            .iter()
            .filter_map(|t| match t {
                Tok::Text { range } => Some(&DESIGN[range.clone()]),
                _ => None,
            })
            .collect();
        assert!(text.contains("#checkout"));
        assert!(!text.contains("#NOPE"));
    }

    #[test]
    fn broken_markup_never_panics() {
        for cut in 0..DESIGN.len() {
            if DESIGN.is_char_boundary(cut) {
                let _ = scan(&DESIGN[..cut]);
            }
        }
        let _ = scan("<a b=\"unclosed");
        let _ = scan("<");
        let _ = scan("<!--");
    }
}
