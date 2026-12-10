//! Hand-written matchers, no regex crate: what IDs, UPPER-KEBAB IDs, journey names,
//! and hashtags (format-spec §3.4, §11.6).

use std::ops::Range;

/// `[A-Z][A-Z0-9]*-[0-9]+`, such as `CHECKOUT-5`.
pub fn is_what_id(s: &str) -> bool {
    let Some((prefix, num)) = s.rsplit_once('-') else {
        return false;
    };
    is_prefix(prefix) && !num.is_empty() && num.bytes().all(|b| b.is_ascii_digit())
}

/// `[A-Z][A-Z0-9]*` — the part of a what ID before the number.
pub fn is_prefix(s: &str) -> bool {
    let mut b = s.bytes();
    matches!(b.next(), Some(c) if c.is_ascii_uppercase())
        && b.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
}

/// UPPER-KEBAB: `[A-Z][A-Z0-9]*(-[A-Z0-9]+)*`, such as `GROW-ORDERS` or `RULE-VAT`.
pub fn is_upper_kebab(s: &str) -> bool {
    let mut parts = s.split('-');
    let first_ok = parts.next().is_some_and(is_prefix);
    first_ok
        && parts.all(|p| {
            !p.is_empty()
                && p.bytes()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
}

/// Lowercase kebab: `[a-z][a-z0-9-]*`, used for journeys and design names.
pub fn is_lower_kebab(s: &str) -> bool {
    let mut b = s.bytes();
    matches!(b.next(), Some(c) if c.is_ascii_lowercase())
        && b.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// What a hashtag points at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TagKind {
    /// Uppercase with a `-`: must resolve, else `broken-link`.
    Id,
    /// Uppercase without a `-`: a link only if that ID exists.
    SoftId,
    /// `#design/<name>`.
    Design,
    /// Lowercase: a journey.
    Journey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hashtag {
    /// Byte offset of the `#`.
    pub at: usize,
    pub kind: TagKind,
    pub name: String,
}

/// Finds hashtags in `src[range]`. A `#` starts one only at the start of the run or after
/// whitespace, `(` or `[` (format-spec §11.6).
pub fn hashtags(src: &str, range: Range<usize>) -> Vec<Hashtag> {
    let Some(run) = src.get(range.clone()) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut prev: Option<char> = src.get(..range.start).and_then(|s| s.chars().next_back());
    let run_start_prev = prev;
    for (i, c) in run.char_indices() {
        let p = if i == 0 { run_start_prev } else { prev };
        prev = Some(c);
        if c != '#' {
            continue;
        }
        let boundary = i == 0 || p.is_none_or(|p| p.is_whitespace() || p == '(' || p == '[');
        if !boundary {
            continue;
        }
        let rest = run.get(i + 1..).unwrap_or("");
        if let Some(tag) = parse_tag(rest) {
            out.push(Hashtag {
                at: range.start + i,
                kind: tag.0,
                name: tag.1,
            });
        }
    }
    out
}

fn parse_tag(rest: &str) -> Option<(TagKind, String)> {
    if let Some(name) = rest.strip_prefix("design/") {
        let n = take_while(name, |c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        let n = n.trim_end_matches('-');
        return (!n.is_empty()).then(|| (TagKind::Design, n.to_owned()));
    }
    let first = rest.chars().next()?;
    if first.is_ascii_lowercase() {
        let n = take_while(rest, |c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'
        });
        let n = n.trim_end_matches('-');
        return Some((TagKind::Journey, n.to_owned()));
    }
    if first.is_ascii_uppercase() {
        let n = take_while(rest, |c| {
            c.is_ascii_uppercase() || c.is_ascii_digit() || c == '-'
        });
        let n = n.trim_end_matches('-');
        let kind = if n.contains('-') {
            TagKind::Id
        } else {
            TagKind::SoftId
        };
        return Some((kind, n.to_owned()));
    }
    None
}

fn take_while(s: &str, f: impl Fn(char) -> bool) -> &str {
    let end = s
        .char_indices()
        .find(|&(_, c)| !f(c))
        .map_or(s.len(), |(i, _)| i);
    s.get(..end).unwrap_or("")
}

/// Finds `word` in `hay` as a whole word, ignoring case. Returns the byte offset.
pub fn find_word_ci(hay: &str, word: &str) -> Option<usize> {
    if word.is_empty() {
        return None;
    }
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut prev: Option<char> = None;
    for (i, c) in hay.char_indices() {
        let starts_word = prev.is_none_or(|p| !is_word(p));
        prev = Some(c);
        if !starts_word {
            continue;
        }
        let rest = hay.get(i..).unwrap_or("");
        let mut hc = rest.char_indices();
        let mut matched_len = None;
        let mut ok = true;
        for wc in word.chars() {
            match hc.next() {
                Some((_, h)) if h.to_lowercase().eq(wc.to_lowercase()) => {}
                _ => {
                    ok = false;
                    break;
                }
            }
        }
        if ok {
            matched_len = Some(hc.next().map_or(rest.len(), |(j, _)| j));
        }
        if let Some(len) = matched_len {
            let after = rest.get(len..).and_then(|s| s.chars().next());
            if after.is_none_or(|a| !is_word(a)) {
                return Some(i);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_ids() {
        assert!(is_what_id("CHECKOUT-5"));
        assert!(is_what_id("A1-10"));
        assert!(!is_what_id("checkout-5"));
        assert!(!is_what_id("CHECKOUT"));
        assert!(!is_what_id("CHECKOUT-"));
        assert!(!is_what_id("RULE-VAT"));
    }

    #[test]
    fn upper_kebab() {
        assert!(is_upper_kebab("GROW-ORDERS"));
        assert!(is_upper_kebab("CHECKOUT"));
        assert!(!is_upper_kebab("Grow-Orders"));
        assert!(!is_upper_kebab("GROW--ORDERS"));
        assert!(!is_upper_kebab("-X"));
    }

    fn tags(s: &str) -> Vec<(TagKind, String, usize)> {
        hashtags(s, 0..s.len())
            .into_iter()
            .map(|h| (h.kind, h.name, h.at))
            .collect()
    }

    #[test]
    fn hashtag_kinds() {
        assert_eq!(
            tags("see #CHECKOUT-5, #design/coupon-field and #checkout."),
            vec![
                (TagKind::Id, "CHECKOUT-5".into(), 4),
                (TagKind::Design, "coupon-field".into(), 17),
                (TagKind::Journey, "checkout".into(), 42),
            ]
        );
    }

    #[test]
    fn hashtags_need_a_boundary() {
        assert!(tags("docs/billing.md#refunds").is_empty());
        assert!(tags("https://x.io/#top").is_empty());
        assert!(tags("PR #318").is_empty());
        assert_eq!(tags("(#RULE-VAT)").len(), 1);
    }

    #[test]
    fn hashtag_without_dash_is_soft() {
        assert_eq!(
            tags("review PR #N"),
            vec![(TagKind::SoftId, "N".into(), 10)]
        );
    }

    #[test]
    fn hashtag_trailing_dash_is_trimmed() {
        assert_eq!(tags("#RULE-VAT-")[0].1, "RULE-VAT");
    }

    #[test]
    fn whole_word_case_insensitive() {
        let s = "Cache coupon checks in Redis for speed.";
        assert_eq!(find_word_ci(s, "redis"), Some(23));
        assert_eq!(find_word_ci(s, "cache"), Some(0));
        assert_eq!(find_word_ci("Redistribute", "redis"), None);
        assert_eq!(find_word_ci("a table.", "table"), Some(2));
    }
}
