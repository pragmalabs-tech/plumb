//! Runs the real `plumb` binary (intent/features/cli.md, fix-guide.md).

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
    assert!(out.contains("intent/features/checkout.md:27:14  error  clash"));
    assert!(out.contains(
        "    fix: Change one of the two specs, or retire one, so that both can be true."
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
    std::fs::create_dir_all(dir.join("intent/goals")).unwrap();
    std::fs::write(
        dir.join("intent/goals/a.md"),
        "---\nid: A\nmetric: m\ntarget: t\nmission: M\n---\n# A\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("intent/vision.md"),
        "# V\n\nWhy.\n\n## Missions\n\n1. **M** One.\n",
    )
    .unwrap();
    let (code, out) = plumb(&["lint", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("orphan-goal"));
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
    let (code, out) = plumb(&["fix", "intent/features/checkout.md:27", &shopfront()]);
    assert_eq!(code, 0);
    assert!(out.starts_with("CHECKOUT-5 clashes with REFERRAL-2"));
    assert!(out.contains("@intent/features/checkout.md @intent/features/referral-credit.md"));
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
        .filter(|l| !l.starts_with(' ') && l.contains(" specs · "))
        .map(|l| l.split_whitespace().next().unwrap_or(""))
        .collect();
    // Natural order: M1.5 between M1 and M2, M10 after M9. New milestones don't break this.
    assert_eq!(heads.get(..3), Some(&["M1", "M1.5", "M2"][..]));
    let num = |h: &str| h.trim_start_matches('M').parse::<f64>().unwrap_or(f64::MAX);
    assert!(heads.windows(2).all(|w| num(w[0]) < num(w[1])), "{heads:?}");
    let (_, sf) = plumb(&["plan", &shopfront()]);
    assert!(sf.starts_with("(no milestone)  11 specs · 4 live · 1 built · 4 agreed · 2 idea"));
}

/// Copies a folder, so a test can change it.
fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            std::fs::copy(e.path(), &dest).unwrap();
        }
    }
}

/// Every file under `dir`, as (relative path, bytes), sorted.
fn snapshot(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                walk(base, &p, out);
            } else {
                let rel = p.strip_prefix(base).unwrap().display().to_string();
                out.push((rel, std::fs::read(&p).unwrap()));
            }
        }
    }
    let mut out = vec![];
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// Turns the shopfront fixture back into the v0.1 layout, the way it was before NAMING-1.
fn to_v01(dir: &Path) {
    let intent = dir.join("intent");
    std::fs::rename(intent.join("goals"), intent.join("why")).unwrap();
    std::fs::rename(intent.join("features"), intent.join("what")).unwrap();
    for (rel, bytes) in snapshot(&intent) {
        let p = intent.join(&rel);
        let t = String::from_utf8(bytes).unwrap();
        let old = t
            .replace("\ngoals: [", "\nwhy: [")
            .replace("\n## Specs\n", "\n## What\n")
            .replace("\n## Purpose\n", "\n## Why\n")
            .replace("| Spec | Status |", "| What | Status |")
            .replace("data-spec=", "data-what=");
        std::fs::write(p, old).unwrap();
    }
    without_vision(dir);
}

/// Takes the vision out of a copy of shopfront: the fixture as it was before format v0.3.
fn without_vision(dir: &Path) {
    let intent = dir.join("intent");
    std::fs::remove_file(intent.join("vision.md")).unwrap();
    let goals = ["goals", "why"].map(|d| intent.join(d));
    for e in std::fs::read_dir(goals.iter().find(|d| d.is_dir()).unwrap()).unwrap() {
        let p = e.unwrap().path();
        let t = std::fs::read_to_string(&p).unwrap();
        let kept: String = t
            .split_inclusive('\n')
            .filter(|l| !l.starts_with("mission:"))
            .collect();
        std::fs::write(&p, kept).unwrap();
    }
}

/// The fixture's intent with every goal on the mission `plumb migrate` starts with, and
/// without the vision, which migrate writes itself.
fn fixture_after_migrate() -> Vec<(String, Vec<u8>)> {
    snapshot(&repo("examples/shopfront/intent"))
        .into_iter()
        .filter(|(p, _)| p != "vision.md")
        .map(|(p, b)| {
            let Ok(t) = String::from_utf8(b.clone()) else {
                return (p, b);
            };
            let t: String = t
                .split_inclusive('\n')
                .map(|l| {
                    if l.starts_with("mission:") {
                        "mission: MISSION-MAIN\n"
                    } else {
                        l
                    }
                })
                .collect();
            (p, t.into_bytes())
        })
        .collect()
}

/// NAMING-3, NAMING-4: an old-layout repo gets one issue, and `plumb migrate` turns it into
/// the current fixture exactly, touching nothing outside intent/; a second run changes nothing.
#[test]
fn migrate_turns_the_old_layout_into_the_new_one() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("migrate-shopfront");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&repo("examples/shopfront"), &dir);
    to_v01(&dir);
    let d = dir.display().to_string();

    let (code, out) = plumb(&["lint", &d]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("error  old-layout"), "{out}");
    assert!(out.contains("fix: Run `plumb migrate`"), "{out}");
    assert!(out.ends_with("1 issue: 1 error, 0 warnings\n"), "{out}");

    let docs_before = snapshot(&dir.join("docs"));
    let (code, out) = plumb(&["migrate", &d]);
    assert_eq!(code, 0, "{out}");
    let mut after = snapshot(&dir.join("intent"));
    after.retain(|(p, _)| p != "vision.md");
    assert_eq!(after, fixture_after_migrate());
    assert_eq!(snapshot(&dir.join("docs")), docs_before);

    let (code, out) = plumb(&["migrate", &d]);
    assert_eq!(code, 0);
    assert!(out.contains("already in the current format"));
    assert_eq!(plumb(&["lint", &d]).0, 1); // the fixture's own 2 errors
}

/// AGENT-2: --write creates intent/CLAUDE.md in shopfront, a second run changes nothing,
/// nothing outside intent/ changes, and a hand-written intent/CLAUDE.md is left alone.
#[test]
fn agent_rules_write_keeps_one_file_in_intent() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("agent-rules-shopfront");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&repo("examples/shopfront"), &dir);
    let d = dir.display().to_string();
    let before = snapshot(&dir);

    let (code, printed) = plumb(&["agent-rules", &d]);
    assert_eq!(code, 0, "{printed}");
    assert!(
        printed.contains("Rules: edit only files in intent/"),
        "{printed}"
    );

    let (code, out) = plumb(&["agent-rules", &d, "--write"]);
    assert_eq!(code, 0, "{out}");
    let file = dir.join("intent/CLAUDE.md");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), printed);
    let after = snapshot(&dir);
    let added: Vec<&String> = after
        .iter()
        .filter(|f| !before.contains(f))
        .map(|f| &f.0)
        .collect();
    assert_eq!(added, ["intent/CLAUDE.md"]);
    assert_eq!(after.len(), before.len() + 1);

    let (code, out) = plumb(&["agent-rules", &d, "--write"]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("up to date"), "{out}");
    assert_eq!(snapshot(&dir), after);

    std::fs::write(&file, "My own notes.\n").unwrap();
    let (code, out) = plumb(&["agent-rules", &d, "--write"]);
    assert_eq!(code, 2, "{out}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "My own notes.\n");
}

/// AGENT-3: as a Stop hook, `plumb still` blocks once while the issue is reported, lets Claude
/// stop when it is already continuing because of the hook, and is silent once fixed.
#[test]
fn still_blocks_once_while_the_issue_is_reported() {
    use std::io::Write as _;
    use std::process::Stdio;
    let run = |ids: &str, input: &str| {
        let mut child = Command::new(env!("CARGO_BIN_EXE_plumb"))
            .args(["still", "clash", "intent/features/checkout.md", ids])
            .arg(repo("examples/shopfront"))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    let (code, out) = run("CHECKOUT-5,REFERRAL-2", r#"{"stop_hook_active":false}"#);
    assert_eq!(code, 0);
    let v: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["decision"], "block");
    assert!(
        v["reason"]
            .as_str()
            .unwrap()
            .contains("CHECKOUT-5 clashes with REFERRAL-2")
    );
    assert_eq!(
        run("CHECKOUT-5,REFERRAL-2", r#"{"stop_hook_active":true}"#),
        (0, String::new())
    );
    assert_eq!(run("CHECKOUT-5,CHECKOUT-1", "{}"), (0, String::new()));
}

#[test]
fn brief_is_stable_and_only_for_goals() {
    let sf = shopfront();
    let (code, a) = plumb(&["brief", "GROW-ORDERS", &sf]);
    assert_eq!(code, 0, "{a}");
    assert!(
        a.contains("paid orders per week · +9% → +15% by 2027-03-31"),
        "{a}"
    );
    assert!(
        a.contains("Checkout (CHECKOUT)") && a.contains("Referral credit (REFERRAL)"),
        "{a}"
    );
    assert!(a.contains("CHECKOUT-5 clashes with REFERRAL-2"), "{a}");
    assert_eq!(plumb(&["brief", "GROW-ORDERS", &sf]).1, a);
    let (code, out) = plumb(&["brief", "CHECKOUT-5", &sf]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("no goal CHECKOUT-5"), "{out}");
}

/// STEER-2: the diff between two tagged versions of this repo matches a reviewed golden file,
/// and is the same every time. Needs the tags, so CI checks out the whole history.
#[test]
fn diff_matches_golden() {
    let here = repo("").display().to_string();
    let (code, out) = plumb(&["diff", "v0.2.1..v0.2.2", &here]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(plumb(&["diff", "v0.2.1..v0.2.2", &here]).1, out);
    let golden = repo("crates/plumb-cli/tests/snapshots/diff-v0.2.1-v0.2.2.txt");
    if std::env::var_os("PLUMB_BLESS").is_some() {
        std::fs::create_dir_all(golden.parent().unwrap()).unwrap();
        std::fs::write(&golden, &out).unwrap();
    }
    assert_eq!(out, std::fs::read_to_string(&golden).unwrap());
}

#[test]
fn diff_says_what_is_wrong_with_a_version() {
    let here = repo("").display().to_string();
    for (range, says) in [
        ("nope..v0.2.2", "no version called nope"),
        ("v0.1.0..v0.2.0", "old layout"),
        ("v0.2.2", "needs two versions"),
    ] {
        let (code, out) = plumb(&["diff", range, &here]);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains(says), "{out}");
    }
}

/// VISION-3: the 9 issues the fixture always had, plus one that says to run `plumb migrate`.
#[test]
fn no_vision_is_one_issue() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("no-vision");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&repo("examples/shopfront"), &dir);
    without_vision(&dir);
    let (code, out) = plumb(&["lint", &dir.display().to_string()]);
    assert_eq!(code, 1);
    assert!(out.ends_with("10 issues: 3 errors, 7 warnings\n"), "{out}");
    assert_eq!(out.matches("error  no-vision").count(), 1, "{out}");
    assert!(out.contains("fix: Run `plumb migrate`"), "{out}");
}

/// VISION-4: migrate leaves the 9 issues plus `unwritten-vision`, touches only `intent/`, and
/// a second run changes nothing.
#[test]
fn migrate_adds_a_vision() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("migrate-vision");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&repo("examples/shopfront"), &dir);
    without_vision(&dir);
    let d = dir.display().to_string();
    let outside = |dir: &Path| {
        let mut s = snapshot(dir);
        s.retain(|(p, _)| !p.starts_with("intent/"));
        s
    };
    let before = outside(&dir);

    let (code, out) = plumb(&["migrate", &d]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("intent/vision.md"), "{out}");
    let (_, lint) = plumb(&["lint", &d]);
    assert!(
        lint.ends_with("10 issues: 2 errors, 8 warnings\n"),
        "{lint}"
    );
    assert!(lint.contains("warning  unwritten-vision"), "{lint}");
    assert_eq!(outside(&dir), before);

    let once = snapshot(&dir);
    let (_, out) = plumb(&["migrate", &d]);
    assert!(out.contains("Nothing to do"), "{out}");
    assert_eq!(snapshot(&dir), once);
}

/// VISION-1: a mission lists the goals that serve it.
#[test]
fn show_a_mission_lists_its_goals() {
    let (code, out) = plumb(&["show", "MISSION-PAID", &shopfront()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Nothing stands between a full cart and a paid order."));
    assert!(out.contains("serves    GROW-ORDERS"), "{out}");
    assert!(out.contains("serves    FEWER-FAILED"), "{out}");
}

/// CHECKED-3: three built specs, one naming its check; an idea doesn't count.
#[test]
fn plan_counts_unchecked() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("unchecked");
    let _ = std::fs::remove_dir_all(&dir);
    for d in ["intent/features", "intent/_foundation"] {
        std::fs::create_dir_all(dir.join(d)).unwrap();
    }
    std::fs::write(
        dir.join("intent/features/f.md"),
        "---\nid: F\ngoals: [G]\n---\n\n# F\n\n## Specs\n\n- **F-1** A.\n  - Checked by: test a\n- **F-2** B.\n- **F-3** C.\n- **F-4** D.\n",
    )
    .unwrap();
    let rows: String = (1..=3)
        .map(|n| format!("| F-{n} | built | 2026-01-01 | PR #1 |\n"))
        .collect();
    std::fs::write(
        dir.join("intent/_foundation/status.md"),
        format!("# L\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n{rows}"),
    )
    .unwrap();
    let (code, out) = plumb(&["plan", &dir.display().to_string()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.ends_with("\n2 built specs name no check\n"), "{out}");
    let (_, show) = plumb(&["show", "F-1", &dir.display().to_string()]);
    assert!(show.contains("Checked by: test a"), "{show}");
}

/// INBOX-2: an idea that became a feature or was dropped says so, and stops waiting.
#[test]
fn ideas_end() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("ideas");
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&repo("examples/shopfront"), &dir);
    std::fs::create_dir_all(dir.join("intent/ideas")).unwrap();
    for (id, end) in [
        ("IDEA-WAIT", ""),
        ("IDEA-PAY", "became: CHECKOUT\n"),
        ("IDEA-GOLD", "dropped: too few customers want it\n"),
    ] {
        std::fs::write(
            dir.join(format!("intent/ideas/{}.md", id.to_lowercase())),
            format!("---\nid: {id}\ndate: 2026-12-15\n{end}---\n\nWords of {id}.\n"),
        )
        .unwrap();
    }
    let d = dir.display().to_string();
    let (_, lint) = plumb(&["lint", &d]);
    assert!(lint.ends_with("9 issues: 2 errors, 7 warnings\n"), "{lint}");

    let (_, plan) = plumb(&["plan", &d]);
    let waiting = plan.split("Ideas waiting").nth(1).unwrap();
    assert!(waiting.contains("IDEA-WAIT  2026-12-15  Words of IDEA-WAIT."));
    assert!(
        !plan.contains("IDEA-PAY") && !plan.contains("IDEA-GOLD"),
        "{plan}"
    );

    let (_, show) = plumb(&["show", "IDEA-PAY", &d]);
    assert!(show.contains("became CHECKOUT"), "{show}");
    assert!(show.contains("  became    CHECKOUT"), "{show}");
    let (_, show) = plumb(&["show", "CHECKOUT", &d]);
    assert!(show.contains("  became    IDEA-PAY"), "{show}");
    let (_, show) = plumb(&["show", "IDEA-GOLD", &d]);
    assert!(
        show.contains("dropped: too few customers want it"),
        "{show}"
    );
}
