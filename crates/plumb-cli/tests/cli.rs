//! Runs the real `plumb` binary (intent/what/cli.md, fix-guide.md).

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo(rel: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel)
}

fn plumb(args: &[&str]) -> (i32, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_plumb"))
        .args(args)
        .output()
        .unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().unwrap_or(-1), text)
}

fn shopfront() -> String {
    repo("examples/shopfront").display().to_string()
}

/// CLI-1, CLI-6, GUIDE-2.
#[test]
fn lint_lists_issues_with_fixes_and_fails_on_errors() {
    let (code, out) = plumb(&["lint", &shopfront()]);
    assert_eq!(code, 1);
    assert!(out.contains("intent/what/checkout.md:27:14  error  clash"));
    assert!(out.contains(
        "    fix: Change one of the two whats, or retire one, so that both can be true."
    ));
    assert!(out.ends_with("9 issues: 2 errors, 7 warnings\n"), "{out}");
}

/// CLI-2: the JSON has the same shape as expected-issues.json.
#[test]
fn lint_json() {
    let (_, out) = plumb(&["lint", &shopfront(), "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["root"], "intent");
    let issues = v["issues"].as_array().unwrap();
    assert_eq!(issues.len(), 9);
    for key in ["code", "severity", "file", "line", "col", "message", "ids"] {
        assert!(issues[0].get(key).is_some(), "missing {key}");
    }
}

/// CLI-6: warnings only → 0; missing folder or bad usage → 2.
#[test]
fn exit_codes() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("warnings-only");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("intent/why")).unwrap();
    std::fs::write(
        dir.join("intent/why/a.md"),
        "---\nid: A\nmetric: m\ntarget: t\n---\n# A\n",
    )
    .unwrap();
    let (code, out) = plumb(&["lint", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("orphan-why"));
    assert_eq!(plumb(&["lint", "/definitely/not/here"]).0, 2);
    assert_eq!(plumb(&["frobnicate"]).0, 2);
}

/// CLI-5.
#[test]
fn status_line() {
    let (code, out) = plumb(&["status", "CHECKOUT-5", &shopfront()]);
    assert_eq!(code, 0);
    assert_eq!(out, "CHECKOUT-5 · built since 2026-12-08 · PR #318\n");
}

/// CLI-4: links in both directions.
#[test]
fn show_lists_links_both_ways() {
    let (_, out) = plumb(&["show", "CHECKOUT-5", &shopfront()]);
    assert!(out.contains("clashes   REFERRAL-2"));
    assert!(out.contains("design    coupon-field"));
    assert!(out.contains("shows     coupon-field"));
}

/// GUIDE-3.
#[test]
fn fix_prints_a_prompt_with_files() {
    let (code, out) = plumb(&["fix", "intent/what/checkout.md:27", &shopfront()]);
    assert_eq!(code, 0);
    assert!(out.starts_with("CHECKOUT-5 clashes with REFERRAL-2"));
    assert!(out.contains("@intent/what/checkout.md @intent/what/referral-credit.md"));
    assert!(out.contains("Rules: edit only files in intent/"));
}

/// GUIDE-6.
#[test]
fn next_id() {
    assert_eq!(
        plumb(&["next-id", "ADDRESS", &shopfront()]).1,
        "ADDRESS-3\n"
    );
}

/// GUIDE-5, on a copy so the fixture keeps its deliberate stale hash.
#[test]
fn rehash_writes_the_new_hash() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rehash");
    let _ = std::fs::remove_dir_all(&dir);
    for f in ["intent/_foundation/rules.md", "docs/billing.md"] {
        std::fs::create_dir_all(dir.join(f).parent().unwrap()).unwrap();
        std::fs::copy(repo("examples/shopfront").join(f), dir.join(f)).unwrap();
    }
    let d = dir.display().to_string();
    let (code, out) = plumb(&["rehash", "RULE-REFUND", &d]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("5d1c0a2 → a879d11"));
    let (_, lint) = plumb(&["lint", &d]);
    assert!(!lint.contains("source-changed"), "{lint}");
}

/// SELF-1: Plumb's own intent has no errors.
#[test]
fn plumb_lints_itself_clean() {
    let (code, out) = plumb(&["lint", &repo("").display().to_string()]);
    assert_eq!(code, 0, "{out}");
}

/// CLI-8: milestones in natural order, no milestone last.
#[test]
fn plan_orders_milestones() {
    let (code, out) = plumb(&["plan", &repo("").display().to_string()]);
    assert_eq!(code, 0);
    let heads: Vec<&str> = out
        .lines()
        .filter(|l| !l.starts_with(' ') && !l.is_empty())
        .map(|l| l.split_whitespace().next().unwrap_or(""))
        .collect();
    // Natural order: M1.5 between M1 and M2, M10 after M9. New milestones don't break this.
    assert_eq!(heads.get(..3), Some(&["M1", "M1.5", "M2"][..]));
    let num = |h: &str| h.trim_start_matches('M').parse::<f64>().unwrap_or(f64::MAX);
    assert!(heads.windows(2).all(|w| num(w[0]) < num(w[1])), "{heads:?}");
    let (_, sf) = plumb(&["plan", &shopfront()]);
    assert!(sf.starts_with("(no milestone)  11 whats · 4 live · 1 built · 4 agreed · 2 idea"));
}
