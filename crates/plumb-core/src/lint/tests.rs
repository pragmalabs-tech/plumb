//! One test group per lint code. Each starts from a small clean repo in memory and
//! changes one thing.

use crate::model::Code;
use crate::workspace::Workspace;

const STATUSES: &str = "# Statuses\n\n## Statuses\n\n- **idea** Proposed.\n- **agreed** Approved.\n  - Evidence: review PR #N\n- **built** Merged.\n  - Evidence: PR #N (a merged PR)\n- **live** Deployed.\n  - Evidence: deploy #N\n- **retired** Gone.\n  - Evidence: PR #N\n";
const GLOSSARY: &str = "# Glossary\n\n## How words\n\nWords about how.\n\n- Redis, cache, table\n";
const JOURNEYS: &str = "# Journeys\n\n- **checkout** Cart to paid.\n";
const RULES: &str = "# Rules\n\n## Rules\n\n- **RULE-VAT** Prices include VAT.\n";
const VISION: &str =
    "# Vision\n\nPeople buy with ease.\n\n## Missions\n\n1. **MISSION-PAID** Carts get paid.\n";
const WHY: &str =
    "---\nid: GROW\nmetric: orders\ntarget: +10%\nmission: MISSION-PAID\n---\n\n# Grow\n";
const LEDGER_HEAD: &str = "# Ledger\n\n| Spec | Status | Since | Evidence |\n|---|---|---|---|\n";

/// A clean repo, with the feature file's `## What` body and the ledger rows given.
fn repo(whats: &str, rows: &str, extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let feature = format!(
        "---\nid: F\ngoals: [GROW]\njourney: checkout\n---\n\n# F\n\nOne line.\n\n## Specs\n\n{whats}"
    );
    let mut files = vec![
        (
            "intent/_foundation/statuses.md".to_owned(),
            STATUSES.to_owned(),
        ),
        (
            "intent/_foundation/glossary.md".to_owned(),
            GLOSSARY.to_owned(),
        ),
        (
            "intent/_foundation/journeys.md".to_owned(),
            JOURNEYS.to_owned(),
        ),
        ("intent/_foundation/rules.md".to_owned(), RULES.to_owned()),
        (
            "intent/_foundation/status.md".to_owned(),
            format!("{LEDGER_HEAD}{rows}"),
        ),
        ("intent/vision.md".to_owned(), VISION.to_owned()),
        ("intent/goals/grow.md".to_owned(), WHY.to_owned()),
        ("intent/features/f.md".to_owned(), feature),
    ];
    for (p, t) in extra {
        if let Some(f) = files.iter_mut().find(|(fp, _)| fp == p) {
            f.1 = (*t).to_owned();
        } else {
            files.push(((*p).to_owned(), (*t).to_owned()));
        }
    }
    files
}

const OK_WHAT: &str = "- **F-1** A customer can pay.\n  - Done when: they get a receipt.\n";

/// `(code, file, line, col)` for every issue that isn't ignored.
fn issues(files: &[(String, String)]) -> Vec<(Code, String, u32, u32)> {
    let pairs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let ws = Workspace::in_memory(&pairs);
    ws.graph()
        .issues
        .iter()
        .filter(|i| !i.ignored)
        .map(|i| (i.code, i.file.to_string(), i.pos.line, i.pos.col))
        .collect()
}

fn codes(files: &[(String, String)]) -> Vec<Code> {
    issues(files).into_iter().map(|i| i.0).collect()
}

#[test]
fn clean_repo_has_no_issues() {
    assert_eq!(issues(&repo(OK_WHAT, "", &[])), vec![]);
}

mod parse {
    use super::*;

    #[test]
    fn invalid_yaml() {
        let bad = [("intent/goals/grow.md", "---\nid: [GROW\n---\n# G\n")];
        assert!(codes(&repo(OK_WHAT, "", &bad)).contains(&Code::Parse));
    }

    #[test]
    fn missing_required_key() {
        let bad = [(
            "intent/goals/grow.md",
            "---\nid: GROW\nmetric: m\n---\n# G\n",
        )];
        let got = issues(&repo(OK_WHAT, "", &bad));
        assert!(
            got.contains(&(Code::Parse, "intent/goals/grow.md".into(), 1, 1)),
            "{got:?}"
        );
    }

    #[test]
    fn malformed_bold_id() {
        let got = issues(&repo("- **F_1** Bad.\n  - Done when: x.\n", "", &[]));
        assert_eq!(
            got,
            vec![(Code::Parse, "intent/features/f.md".into(), 13, 5)]
        );
    }

    #[test]
    fn no_frontmatter() {
        let bad = [(
            "intent/features/g.md",
            "# G\n\n## Specs\n\n- **G-1** X.\n  - Done when: y.\n",
        )];
        assert!(codes(&repo(OK_WHAT, "", &bad)).contains(&Code::Parse));
    }
}

mod duplicate_id {
    use super::*;

    #[test]
    fn active_and_retired_share_an_id() {
        let whats =
            format!("{OK_WHAT}\n## Retired\n\n- **F-1** Old.\n  - Retired: 2026-01-01, merged.\n");
        let got = issues(&repo(&whats, "", &[]));
        assert_eq!(
            got,
            vec![(Code::DuplicateId, "intent/features/f.md".into(), 18, 1)]
        );
    }

    #[test]
    fn across_files() {
        let other = [(
            "intent/features/g.md",
            "---\nid: G\ngoals: [GROW]\n---\n# G\n\n## Specs\n\n- **F-1** Again.\n  - Done when: x.\n",
        )];
        assert_eq!(codes(&repo(OK_WHAT, "", &other)), vec![Code::DuplicateId]);
    }
}

mod broken_link {
    use super::*;

    #[test]
    fn field_to_missing_id() {
        let got = issues(&repo(&format!("{OK_WHAT}  - Needs: F-9\n"), "", &[]));
        assert_eq!(
            got,
            vec![(Code::BrokenLink, "intent/features/f.md".into(), 15, 12)]
        );
    }

    #[test]
    fn missing_design_journey_and_file() {
        let whats = format!(
            "{OK_WHAT}  - Design: nope\n\nSee #nojourney, #design/gone and [x](../../docs/none.md).\n"
        );
        let got = codes(&repo(&whats, "", &[]));
        assert_eq!(
            got.iter().filter(|c| **c == Code::BrokenLink).count(),
            4,
            "{got:?}"
        );
    }

    #[test]
    fn design_attribute_to_missing_what() {
        let design =
            "<!-- intent: design -->\n<section data-state=\"a\" data-spec=\"F-1 F-7\"></section>\n";
        let got = issues(&repo(OK_WHAT, "", &[("intent/designs/d.html", design)]));
        assert_eq!(
            got,
            vec![(Code::BrokenLink, "intent/designs/d.html".into(), 2, 40)]
        );
    }

    #[test]
    fn soft_hashtags_and_code_are_not_links() {
        let whats = format!("{OK_WHAT}\nReview PR #N, `#F-99` and #F resolve quietly.\n");
        assert_eq!(codes(&repo(&whats, "", &[])), vec![]);
    }

    #[test]
    fn existing_links_resolve() {
        let whats = format!(
            "{OK_WHAT}\nSee #F-1, #RULE-VAT, #checkout, #GROW and [doc](../../docs/a.md).\n"
        );
        let got = codes(&repo(&whats, "", &[("docs/a.md", "# A\n")]));
        assert_eq!(got, vec![]);
    }
}

mod clash {
    use super::*;

    const WHATS: &str = "- **F-1** One coupon.\n  - Done when: x.\n  - Clashes: F-2\n  - Checked by: test one\n- **F-2** Two coupons.\n  - Done when: y.\n  - Checked by: test two\n";

    #[test]
    fn both_agreed() {
        let rows =
            "| F-1 | built | 2026-01-01 | PR #3 |\n| F-2 | agreed | 2026-01-01 | review PR #2 |\n";
        let got = issues(&repo(WHATS, rows, &[]));
        assert_eq!(
            got,
            vec![(Code::Clash, "intent/features/f.md".into(), 15, 14)]
        );
    }

    #[test]
    fn one_is_an_idea() {
        let rows = "| F-1 | agreed | 2026-01-01 | review PR #2 |\n";
        assert_eq!(codes(&repo(WHATS, rows, &[])), vec![]);
    }
}

mod missing_done_when {
    use super::*;

    #[test]
    fn active_what() {
        let got = issues(&repo("- **F-1** No check.\n", "", &[]));
        assert_eq!(
            got,
            vec![(Code::MissingDoneWhen, "intent/features/f.md".into(), 13, 1)]
        );
    }

    #[test]
    fn retired_what_is_fine() {
        let whats = format!("{OK_WHAT}\n## Retired\n\n- **F-0** Old.\n  - Retired: 2026-01-01.\n");
        assert_eq!(codes(&repo(&whats, "", &[])), vec![]);
    }
}

mod needs_design {
    use super::*;

    const SEEN: &str =
        "- **F-1** A banner shows.\n  - Done when: it shows.\n  - Seen by: customer\n";

    #[test]
    fn customer_without_design() {
        let got = issues(&repo(SEEN, "", &[]));
        assert_eq!(
            got,
            vec![(Code::NeedsDesign, "intent/features/f.md".into(), 13, 1)]
        );
    }

    #[test]
    fn a_design_state_names_it() {
        let design = "<section data-state=\"a\" data-spec=\"F-1\"></section>";
        assert_eq!(
            codes(&repo(SEEN, "", &[("intent/designs/d.html", design)])),
            vec![]
        );
    }

    #[test]
    fn a_new_design_clears_it() {
        let (name, html) = crate::patch::new_design("F-1", "A <banner> shows.");
        assert_eq!(name, "f-1.html");
        assert!(html.contains("A &lt;banner&gt; shows."));
        let path = format!("intent/designs/{name}");
        assert_eq!(
            codes(&repo(SEEN, "", &[(path.as_str(), html.as_str())])),
            vec![]
        );
    }

    #[test]
    fn staff_needs_none() {
        let staff = SEEN.replace("customer", "staff");
        assert_eq!(codes(&repo(&staff, "", &[])), vec![]);
    }
}

mod says_how {
    use super::*;

    #[test]
    fn first_word_in_list_order() {
        // "Cache" appears first in the text, but Redis comes first in the list.
        let got = issues(&repo(
            "- **F-1** Cache coupon checks in Redis.\n  - Done when: fast.\n",
            "",
            &[],
        ));
        assert_eq!(
            got,
            vec![(Code::SaysHow, "intent/features/f.md".into(), 13, 34)]
        );
    }

    #[test]
    fn done_when_is_checked_separately() {
        let got = codes(&repo(
            "- **F-1** Fast checks.\n  - Done when: the table holds 1 row.\n",
            "",
            &[],
        ));
        assert_eq!(got, vec![Code::SaysHow]);
    }

    // WORDING-1: a glossary with no `## How words` falls back to the starter list.
    #[test]
    fn starter_list_without_how_words() {
        let bare = (
            "intent/_foundation/glossary.md",
            "# Glossary\n\n## Terms\n\n- **Coupon** A code.\n",
        );
        let got = issues(&repo(
            "- **F-1** Cache coupon checks in Redis.\n  - Done when: a customer sees the discount.\n",
            "",
            &[bare],
        ));
        assert_eq!(
            got,
            vec![(Code::SaysHow, "intent/features/f.md".into(), 13, 34)]
        );
    }

    #[test]
    fn starter_list_without_glossary() {
        let mut files = repo(
            "- **F-1** Store orders in a database.\n  - Done when: it works.\n",
            "",
            &[],
        );
        files.retain(|(p, _)| p != "intent/_foundation/glossary.md");
        assert_eq!(codes(&files), vec![Code::SaysHow]);
    }

    #[test]
    fn own_list_replaces_starter_list() {
        // "database" is a starter word, but this repo's list only has Redis, cache, table.
        let got = codes(&repo(
            "- **F-1** Store orders in a database.\n  - Done when: it works.\n",
            "",
            &[],
        ));
        assert_eq!(got, vec![]);
    }

    #[test]
    fn empty_how_words_section_reports_nothing() {
        let empty = (
            "intent/_foundation/glossary.md",
            "# Glossary\n\n## How words\n\nNone here.\n",
        );
        let got = codes(&repo(
            "- **F-1** Cache coupon checks in Redis.\n  - Done when: it works.\n",
            "",
            &[empty],
        ));
        assert_eq!(got, vec![]);
    }

    #[test]
    fn whole_words_and_notes_are_fine() {
        let whats = "- **F-1** Results are redistributable.\n  - Done when: it works.\n\n## Notes\n\nWe use Redis.\n";
        assert_eq!(codes(&repo(whats, "", &[])), vec![]);
    }
}

mod orphans {
    use super::*;

    #[test]
    fn design_nothing_links() {
        let got = issues(&repo(
            OK_WHAT,
            "",
            &[("intent/designs/old.html", "<p>old</p>")],
        ));
        assert_eq!(
            got,
            vec![(Code::OrphanDesign, "intent/designs/old.html".into(), 1, 1)]
        );
    }

    #[test]
    fn design_linked_by_a_what() {
        let whats = format!("{OK_WHAT}  - Design: old\n");
        assert_eq!(
            codes(&repo(
                &whats,
                "",
                &[("intent/designs/old.html", "<p>old</p>")]
            )),
            vec![]
        );
    }

    #[test]
    fn component_pages_are_not_orphans() {
        let page = "<!-- intent: component · tag: sf-x -->\n<section data-state=\"a\"></section>";
        assert_eq!(
            codes(&repo(
                OK_WHAT,
                "",
                &[("intent/designs/system/x.html", page)]
            )),
            vec![]
        );
    }

    #[test]
    fn why_no_feature_serves() {
        let other = [(
            "intent/goals/lonely.md",
            "---\nid: LONELY\nmetric: m\ntarget: t\nmission: MISSION-PAID\n---\n# L\n",
        )];
        let whats = format!("{OK_WHAT}\nSee #LONELY.\n");
        let got = issues(&repo(&whats, "", &other));
        assert_eq!(
            got,
            vec![(Code::OrphanGoal, "intent/goals/lonely.md".into(), 1, 1)]
        );
    }
}

mod source_changed {
    use super::*;

    const DOC: &str = "# Billing\n\n## Refunds\n\n14 days.\n\n## Invoices\n\nVAT.\n";

    fn rules(hash: &str) -> String {
        format!(
            "# Rules\n\n## Rules\n\n- **RULE-VAT** Prices include VAT.\n  - Source: docs/billing.md#refunds\n{hash}"
        )
    }

    fn now() -> String {
        crate::foundation::short_hash(crate::foundation::source_section(DOC, "refunds").unwrap())
    }

    #[test]
    fn hash_differs() {
        let r = rules("  - Source hash: 0000000\n");
        let got = issues(&repo(
            OK_WHAT,
            "",
            &[
                ("intent/_foundation/rules.md", &r),
                ("docs/billing.md", DOC),
            ],
        ));
        assert_eq!(
            got,
            vec![(
                Code::SourceChanged,
                "intent/_foundation/rules.md".into(),
                7,
                5
            )]
        );
    }

    #[test]
    fn hash_matches() {
        let r = rules(&format!("  - Source hash: {}\n", now()));
        assert_eq!(
            codes(&repo(
                OK_WHAT,
                "",
                &[
                    ("intent/_foundation/rules.md", &r),
                    ("docs/billing.md", DOC)
                ]
            )),
            vec![]
        );
    }

    #[test]
    fn no_hash_yet() {
        let r = rules("");
        assert_eq!(
            codes(&repo(
                OK_WHAT,
                "",
                &[
                    ("intent/_foundation/rules.md", &r),
                    ("docs/billing.md", DOC)
                ]
            )),
            vec![Code::SourceChanged]
        );
    }

    #[test]
    fn missing_doc_or_heading_is_a_broken_link() {
        let r = rules(&format!("  - Source hash: {}\n", now()));
        assert_eq!(
            codes(&repo(OK_WHAT, "", &[("intent/_foundation/rules.md", &r)])),
            vec![Code::BrokenLink]
        );
        let r = r.replace("#refunds", "#nope");
        assert_eq!(
            codes(&repo(
                OK_WHAT,
                "",
                &[
                    ("intent/_foundation/rules.md", &r),
                    ("docs/billing.md", DOC)
                ]
            )),
            vec![Code::BrokenLink]
        );
    }
}

mod ledger {
    use super::*;

    fn with(row: &str) -> Vec<Code> {
        let checked = format!("{OK_WHAT}  - Checked by: test pays\n");
        codes(&repo(&checked, row, &[]))
    }

    #[test]
    fn evidence_that_fits() {
        assert_eq!(
            with("| F-1 | agreed | 2026-01-01 | review PR #301 |\n"),
            vec![]
        );
        assert_eq!(
            with("| F-1 | built | 2026-01-01 | review PR #1, PR #2 |\n"),
            vec![]
        );
        assert_eq!(with("| F-1 | live | 2026-01-01 | deploy #84 |\n"), vec![]);
    }

    #[test]
    fn no_evidence() {
        let got = issues(&repo(OK_WHAT, "| F-1 | live | 2026-01-01 | |\n", &[]));
        assert_eq!(
            got,
            vec![(
                Code::NoEvidence,
                "intent/_foundation/status.md".into(),
                5,
                1
            )]
        );
    }

    #[test]
    fn evidence_that_doesnt_fit_or_isnt_known() {
        assert_eq!(
            with("| F-1 | live | 2026-01-01 | PR #3 |\n"),
            vec![Code::NoEvidence]
        );
        assert_eq!(
            with("| F-1 | built | 2026-01-01 | trust me |\n"),
            vec![Code::NoEvidence]
        );
    }

    #[test]
    fn unknown_status_and_unknown_id() {
        assert_eq!(
            with("| F-1 | shipped | 2026-01-01 | PR #3 |\n"),
            vec![Code::UnknownStatus]
        );
        assert_eq!(
            with("| F-9 | built | 2026-01-01 | PR #3 |\n"),
            vec![Code::UnknownStatus]
        );
    }

    #[test]
    fn evidence_patterns() {
        use crate::lint::evidence_matches as m;
        assert!(m("review PR #N", "review PR #301"));
        assert!(m("PR #N", "pr #3"));
        assert!(!m("PR #N", "review PR #301"));
        assert!(!m("deploy #N", "deploy #"));
        assert!(!m("deploy #N", "deploy #8x"));
    }
}

mod retired_linked {
    use super::*;

    #[test]
    fn needs_a_retired_what() {
        let whats = format!(
            "{OK_WHAT}  - Needs: F-0\n\n## Retired\n\n- **F-0** Old.\n  - Retired: 2026-01-01.\n"
        );
        let got = issues(&repo(&whats, "", &[]));
        assert_eq!(
            got,
            vec![(Code::RetiredLinked, "intent/features/f.md".into(), 15, 12)]
        );
    }
}

mod ignore {
    use super::*;

    #[test]
    fn comment_on_the_line_above_silences_it() {
        let whats = "<!-- intent: ignore missing-done-when -->\n- **F-1** No check.\n";
        let files = repo(whats, "", &[]);
        assert_eq!(codes(&files), vec![]);
        let pairs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let ws = Workspace::in_memory(&pairs);
        assert_eq!(ws.graph().issues.len(), 1);
        assert!(ws.graph().issues[0].ignored);
        assert_eq!(ws.graph().error_count(), 0);
    }

    #[test]
    fn other_codes_still_fire() {
        let whats = "<!-- intent: ignore says-how -->\n- **F-1** No check.\n";
        assert_eq!(codes(&repo(whats, "", &[])), vec![Code::MissingDoneWhen]);
    }
}

mod needs_later {
    use super::*;
    use crate::lint::milestone_cmp;
    use std::cmp::Ordering::*;

    #[test]
    fn natural_order() {
        assert_eq!(milestone_cmp("M1", "M2"), Less);
        assert_eq!(milestone_cmp("M1", "M1.5"), Less);
        assert_eq!(milestone_cmp("M1.5", "M2"), Less);
        assert_eq!(milestone_cmp("M10", "M9"), Greater);
        assert_eq!(milestone_cmp("v1.2", "v1.10"), Less);
        assert_eq!(milestone_cmp("m1", "M1"), Equal);
    }

    fn feature(milestone: &str, whats: &str) -> String {
        format!(
            "---\nid: G\ngoals: [GROW]\nmilestone: {milestone}\n---\n\n# G\n\n## Specs\n\n{whats}"
        )
    }

    #[test]
    fn a_what_needs_one_from_a_later_milestone() {
        let f1 = feature(
            "M1",
            "- **G-1** Early.\n  - Done when: x.\n  - Needs: G-2\n- **G-2** Late.\n  - Done when: y.\n  - Milestone: M3\n",
        );
        let got = issues(&repo(OK_WHAT, "", &[("intent/features/g.md", &f1)]));
        assert_eq!(
            got,
            vec![(Code::NeedsLater, "intent/features/g.md".into(), 13, 12)]
        );
    }

    #[test]
    fn same_or_earlier_or_unknown_is_fine() {
        let f1 = feature(
            "M2",
            "- **G-1** A.\n  - Done when: x.\n  - Needs: G-2, F-1\n- **G-2** B.\n  - Done when: y.\n  - Milestone: M1.5\n",
        );
        assert_eq!(
            codes(&repo(OK_WHAT, "", &[("intent/features/g.md", &f1)])),
            vec![]
        );
    }
}

mod evidence_forms {
    use super::*;
    use crate::lint::evidence_matches;

    #[test]
    fn sha_and_alternatives() {
        assert!(evidence_matches("commit SHA", "commit dff9d53"));
        assert!(evidence_matches("commit SHA", "Commit DFF9D53A1B"));
        assert!(!evidence_matches("commit SHA", "commit dff9"));
        assert!(!evidence_matches("commit SHA", "commit xyz1234"));
        assert!(evidence_matches("PR #N or commit SHA", "PR #12"));
        assert!(evidence_matches("PR #N or commit SHA", "commit 720e845"));
        assert!(!evidence_matches("PR #N or commit SHA", "deploy #3"));
        assert!(evidence_matches("review PR #N", "review PR #301"));
    }

    #[test]
    fn statuses_md_can_allow_commits() {
        let st = STATUSES.replace(
            "Evidence: PR #N (a merged PR)",
            "Evidence: PR #N or commit SHA (a merged PR or a commit)",
        );
        let ok = "| F-1 | built | 2026-01-01 | commit dff9d53 |\n";
        assert_eq!(
            codes(&repo(
                OK_WHAT,
                ok,
                &[("intent/_foundation/statuses.md", &st)]
            )),
            vec![]
        );
        // The test repo's own statuses.md wins over the built-in default, so it is refused there.
        assert_eq!(codes(&repo(OK_WHAT, ok, &[])), vec![Code::NoEvidence]);
    }

    #[test]
    fn built_in_default_allows_commits() {
        let none = "# Statuses\n";
        let ok = "| F-1 | built | 2026-01-01 | commit dff9d53 |\n";
        assert_eq!(
            codes(&repo(
                OK_WHAT,
                ok,
                &[("intent/_foundation/statuses.md", none)]
            )),
            vec![]
        );
    }

    #[test]
    fn intent_toml_wins() {
        let ok = "| F-1 | built | 2026-01-01 | commit dff9d53 |\n";
        let toml = "[evidence]\nbuilt = \"PR #N or commit SHA\"\n";
        assert_eq!(codes(&repo(OK_WHAT, ok, &[("intent.toml", toml)])), vec![]);
    }
}

mod unfollowed_rule {
    use super::*;

    const ON: &str = "[lint]\nunfollowed-rule = \"warning\"\n";

    #[test]
    fn off_by_default() {
        assert_eq!(codes(&repo(OK_WHAT, "", &[])), vec![]);
    }

    #[test]
    fn reported_when_on() {
        let got = issues(&repo(OK_WHAT, "", &[("intent.toml", ON)]));
        assert_eq!(
            got,
            vec![(
                Code::UnfollowedRule,
                "intent/_foundation/rules.md".into(),
                5,
                1
            )]
        );
    }

    #[test]
    fn a_follower_clears_it() {
        let w = "- **F-1** A customer can pay.\n  - Done when: they get a receipt.\n  - Follows: RULE-VAT\n";
        assert_eq!(codes(&repo(w, "", &[("intent.toml", ON)])), vec![]);
    }

    #[test]
    fn levels_can_silence_or_raise_any_code() {
        let off = "[lint]\nsays-how = \"off\"\n";
        let how = "- **F-1** Cache it in Redis.\n  - Done when: it is fast.\n";
        assert_eq!(codes(&repo(how, "", &[])), vec![Code::SaysHow]);
        assert_eq!(codes(&repo(how, "", &[("intent.toml", off)])), vec![]);
        let up = "[lint]\nsays-how = \"error\"\n";
        let ws = Workspace::in_memory(
            &[("intent.toml", up)]
                .iter()
                .copied()
                .chain(
                    repo(how, "", &[])
                        .iter()
                        .map(|(p, t)| (p.as_str(), t.as_str())),
                )
                .collect::<Vec<_>>(),
        );
        assert_eq!(ws.graph().error_count(), 1);
    }
}

mod decisions {
    use super::*;
    use crate::model::{EdgeKind, NodeData};

    const DECIDED: &str = "---\nid: DEC-NAMES\ndecided_by: hien\ndate: 2026-12-10\n---\n\n# Names\n\n## Question\n\nWhat do we call the levels?\n\n## Options\n\n- **Goal · Feature · Spec** Business words.\n- **Why · What** The old words.\n- **Epic · Story** Tracker words.\n\n## Choice\n\nGoal · Feature · Spec.\n";

    fn spec_decided_by(id: &str) -> String {
        format!("{OK_WHAT}  - Decided by: {id}\n")
    }

    #[test]
    fn a_decision_reads_its_question_options_and_choice() {
        let files = repo(
            &spec_decided_by("DEC-NAMES"),
            "",
            &[("intent/decisions/names.md", DECIDED)],
        );
        assert_eq!(codes(&files), vec![]);
        let pairs: Vec<(&str, &str)> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let ws = Workspace::in_memory(&pairs);
        let g = ws.graph();
        let n = g.node("DEC-NAMES").expect("decision node");
        let NodeData::Decision(d) = &n.data else {
            panic!("not a decision")
        };
        assert_eq!(d.question.as_deref(), Some("What do we call the levels?"));
        assert_eq!(d.options.len(), 3);
        assert_eq!(d.choice.as_deref(), Some("Goal · Feature · Spec."));
        assert_eq!(d.decided_by.as_deref(), Some("hien"));
        assert_eq!(d.date.as_deref(), Some("2026-12-10"));
        assert!(
            g.edges
                .iter()
                .any(|e| e.kind == EdgeKind::Decided && &*e.from == "F-1" && &*e.to == "DEC-NAMES")
        );
    }

    #[test]
    fn no_choice_is_open_and_a_choice_clears_it() {
        let open = DECIDED.replace("## Choice\n\nGoal · Feature · Spec.\n", "## Choice\n");
        let files = repo(
            &spec_decided_by("DEC-NAMES"),
            "",
            &[("intent/decisions/names.md", &open)],
        );
        assert_eq!(
            issues(&files),
            vec![(Code::OpenDecision, "intent/decisions/names.md".into(), 1, 1)]
        );
    }

    #[test]
    fn a_missing_decision_is_a_broken_link() {
        let files = repo(&spec_decided_by("DEC-NOPE"), "", &[]);
        assert_eq!(codes(&files), vec![Code::BrokenLink]);
    }
}

/// FORMAT-4: rows are added as a spec moves on; the last one is its status.
#[test]
fn last_ledger_row_wins() {
    let rows =
        "| F-1 | agreed | 2026-01-01 | review PR #2 |\n| F-1 | built | 2026-01-05 | PR #3 |\n";
    let files = repo(OK_WHAT, rows, &[]);
    let pairs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let ws = Workspace::in_memory(&pairs);
    let Some(crate::model::NodeData::Spec(s)) = ws.graph().node("F-1").map(|n| &n.data) else {
        panic!("no F-1")
    };
    assert_eq!(&*s.status, "built");
    assert_eq!(s.status_since.as_deref(), Some("2026-01-05"));
    assert_eq!(s.evidence, ["PR #3"]);
}

mod vision {
    use super::*;

    fn goal(id: &str, mission: &str) -> String {
        format!("---\nid: {id}\nmetric: m\ntarget: t\n{mission}---\n\n# {id}\n")
    }

    /// VISION-2: a goal with no mission, and one naming a mission that doesn't exist, are one
    /// error each; a mission no goal serves is one warning.
    #[test]
    fn goals_name_a_mission() {
        let files = repo(OK_WHAT, "", &[]);
        assert_eq!(issues(&files), vec![]);

        let none = goal("GROW", "");
        let files = repo(OK_WHAT, "", &[("intent/goals/grow.md", &none)]);
        assert_eq!(
            issues(&files),
            vec![
                (Code::NoMission, "intent/goals/grow.md".into(), 1, 1),
                (Code::OrphanMission, "intent/vision.md".into(), 7, 1),
            ]
        );

        let wrong = goal("GROW", "mission: MISSION-X\n");
        let files = repo(OK_WHAT, "", &[("intent/goals/grow.md", &wrong)]);
        assert_eq!(
            issues(&files),
            vec![
                (Code::BrokenLink, "intent/goals/grow.md".into(), 5, 10),
                (Code::OrphanMission, "intent/vision.md".into(), 7, 1),
            ]
        );
    }

    /// A goal isn't a mission, and two missions mean two goals.
    #[test]
    fn a_mission_is_one_mission() {
        for m in ["mission: GROW\n", "mission: [MISSION-PAID, MISSION-B]\n"] {
            let g = goal("GROW", m);
            let files = repo(OK_WHAT, "", &[("intent/goals/grow.md", &g)]);
            let found = issues(&files);
            assert_eq!(found.len(), 2, "{m}: {found:?}");
        }
    }

    #[test]
    fn a_vision_nobody_wrote_is_a_warning() {
        let marked = format!("{}\n\n{VISION}", crate::file::UNWRITTEN);
        for v in [
            marked.as_str(),
            "## Missions\n\n1. **MISSION-PAID** Paid.\n",
        ] {
            let files = repo(OK_WHAT, "", &[("intent/vision.md", v)]);
            assert_eq!(
                issues(&files),
                vec![(Code::UnwrittenVision, "intent/vision.md".into(), 1, 1)]
            );
        }
    }
}

mod checks {
    use super::*;
    use crate::model::{Check, CheckKind, NodeData};

    const AGREED: &str = "| F-1 | agreed | 2026-01-01 | review PR #2 |\n";

    fn with(check: &str) -> String {
        format!("{OK_WHAT}  - Checked by: {check}\n")
    }

    /// CHECKED-1: the four forms are read; anything else is one error at that line.
    #[test]
    fn checked_by_is_read() {
        for (text, kind, value) in [
            ("test pays_once", CheckKind::Test, "pays_once"),
            ("command `make test`", CheckKind::Command, "make test"),
            ("shot board", CheckKind::Shot, "board"),
            ("hand: hien", CheckKind::Hand, "hien"),
        ] {
            let files = repo(&with(text), AGREED, &[]);
            assert_eq!(issues(&files), vec![], "{text}");
            let pairs: Vec<_> = files
                .iter()
                .map(|(p, t)| (p.as_str(), t.as_str()))
                .collect();
            let ws = Workspace::in_memory(&pairs);
            let Some(NodeData::Spec(s)) = ws.graph().node("F-1").map(|n| &n.data) else {
                panic!("no F-1")
            };
            let want = Check {
                kind,
                value: value.into(),
            };
            assert_eq!(s.checks, [want], "{text}");
        }
        for bad in [
            "looks right",
            "test",
            "test two words",
            "hand hien",
            "hand:",
            "Test x",
        ] {
            assert_eq!(
                issues(&repo(&with(bad), AGREED, &[])),
                vec![(Code::BadCheck, "intent/features/f.md".into(), 15, 17)],
                "{bad}"
            );
        }
    }

    /// CHECKED-2: only a spec that is agreed and not yet built needs its check named.
    #[test]
    fn agreed_needs_a_check() {
        assert_eq!(
            issues(&repo(OK_WHAT, AGREED, &[])),
            vec![(Code::NoCheck, "intent/features/f.md".into(), 13, 1)]
        );
        assert_eq!(issues(&repo(OK_WHAT, "", &[])), vec![]);
        let built = format!("{AGREED}| F-1 | built | 2026-01-02 | PR #3 |\n");
        assert_eq!(issues(&repo(OK_WHAT, &built, &[])), vec![]);
    }
}

mod ideas {
    use super::*;
    use crate::model::{NodeData, Stage};

    const IDEA: &str = "intent/ideas/gift.md";
    const SAID: &str = "let people pay with #gift cards,   maybe?\n\n- my mom asked\n- #42 too";

    fn idea(front: &str) -> String {
        format!("---\nid: IDEA-GIFT\ndate: 2026-12-15\n{front}---\n\n{SAID}\n")
    }

    /// INBOX-1: an idea needs no goal, keeps its words, and waits in the Idea stage.
    #[test]
    fn ideas_are_read() {
        let text = idea("");
        let files = repo(OK_WHAT, "", &[(IDEA, &text)]);
        assert_eq!(issues(&files), vec![]);
        let pairs: Vec<_> = files
            .iter()
            .map(|(p, t)| (p.as_str(), t.as_str()))
            .collect();
        let ws = Workspace::in_memory(&pairs);
        let Some(NodeData::Idea(i)) = ws.graph().node("IDEA-GIFT").map(|n| &n.data) else {
            panic!("no idea")
        };
        assert_eq!(i.said, SAID);
        assert_eq!(i.stage, Some(Stage::Idea));
        let json = serde_json::to_value(ws.graph().node("IDEA-GIFT").unwrap()).unwrap();
        assert_eq!(json["stage"], "idea");
        assert_eq!(json["said"], SAID);

        assert_eq!(
            issues(&repo(OK_WHAT, "", &[(IDEA, &idea("goal: GROW\n"))])),
            vec![]
        );
        for bad in ["goal: NOPE\n", "goal: F\n"] {
            assert_eq!(
                issues(&repo(OK_WHAT, "", &[(IDEA, &idea(bad))])),
                vec![(Code::BrokenLink, IDEA.into(), 4, 7)],
                "{bad}"
            );
        }
        assert_eq!(
            codes(&repo(OK_WHAT, "", &[(IDEA, "just words\n")])),
            vec![Code::Parse]
        );
    }
}

/// RUN-7, the file half: what an agent file says, and one issue for each thing it can't say.
#[test]
fn agent_files_are_read() {
    use crate::model::NodeData;
    const A: &str = "intent/agents/b.md";
    let file = |front: &str| format!("---\nid: B\njob: builder\n{front}---\n\n# B\n\nBe brief.\n");
    let ok = file("model: opus\ntools: [Read, Bash]\nwrites: [~/.cargo]\ntime: 45m\n");
    let files = repo(OK_WHAT, "", &[(A, &ok)]);
    assert_eq!(issues(&files), vec![]);
    let pairs: Vec<_> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    let ws = Workspace::in_memory(&pairs);
    let Some(NodeData::Agent(a)) = ws.graph().node("B").map(|n| &n.data) else {
        panic!("no agent")
    };
    assert_eq!(a.tools.as_deref().unwrap(), ["Read", "Bash"]);
    assert_eq!((a.seconds, a.says.as_str()), (Some(2700), "Be brief."));
    assert_eq!((&a.skills, a.servers.len()), (&None, 0));
    let more = file("skills: []\nservers: [docs]\n");
    let ws = Workspace::in_memory(&[(A, &more)]);
    let Some(NodeData::Agent(a)) = ws.graph().node("B").map(|n| &n.data) else {
        panic!("no agent")
    };
    assert_eq!(a.skills, Some(vec![]));
    assert_eq!(a.servers, ["docs"]);
    for (bad, col) in [
        // What an agent must never do is Plumb's own, not something a file can say (AGENTS-1).
        ("never: [push]\n", 8),
        ("tols: [Read]\n", 7),
        ("tools: [Read, Telnet]\n", 15),
        ("time: soon\n", 7),
    ] {
        assert_eq!(
            issues(&repo(OK_WHAT, "", &[(A, &file(bad))])),
            vec![(Code::BadAgent, A.into(), 4, col)],
            "{bad}"
        );
    }
}
