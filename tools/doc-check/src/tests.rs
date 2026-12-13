//! Each check against small documents, including a failing case for each (negative controls).

use super::*;

#[test]
fn slugs_follow_github() {
    assert_eq!(
        slug("P6-004 — Implement join-network operation"),
        "p6-004--implement-join-network-operation"
    );
    assert_eq!(
        slug("CCR-R1: `closing-host` (2026-12-13)"),
        "ccr-r1-closing-host-2026-12-13"
    );
}

#[test]
fn anchors_include_repeats_links_and_explicit_ids() {
    let text = "# A\n## A\n### [B](x.md) c\n<a id=\"p6-012\"></a>\n```\n# not a heading\n```\n";
    let found = anchors(text);
    for expected in ["a", "a-1", "b-c", "p6-012"] {
        assert!(
            found.contains(expected),
            "{expected} missing from {found:?}"
        );
    }
    assert!(!found.contains("not-a-heading"));
}

#[test]
fn links_inside_code_spans_are_ignored() {
    assert_eq!(
        link_targets("see [x](a.md#b) and `[y](c.md)`"),
        vec!["a.md#b"]
    );
}

#[test]
fn table_cells_respect_escaped_pipes() {
    assert_eq!(cell_count("| a | b \\| c | d |"), 3);
    let good = "| a | b |\n| --- | --- |\n| `x \\| y` | z |\n";
    assert!(check_tables("t.md", good).is_empty());
    let bad = "| a | b |\n| --- | --- |\n| `x | y` | z |\n";
    assert_eq!(check_tables("t.md", bad).len(), 1);
}

#[test]
fn broken_links_and_anchors_are_found() {
    let dir = std::env::temp_dir().join(format!("doc-check-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("docs")).unwrap();
    std::fs::write(
        dir.join("docs/a.md"),
        "# Here\n[ok](b.md#there) [gone](c.md) [bad](b.md#nope)\n",
    )
    .unwrap();
    std::fs::write(dir.join("docs/b.md"), "## There\n").unwrap();
    let mut docs = Docs::new();
    let found = check_links(&dir, &dir.join("docs/a.md"), &mut docs);
    std::fs::remove_dir_all(&dir).unwrap();
    let messages: Vec<&str> = found.iter().map(|f| f.message.as_str()).collect();
    assert_eq!(
        messages,
        ["link target missing: c.md", "anchor missing: b.md#nope"]
    );
}

const TODO: &str = "## P1-001 — One\n## P1-002 — Two\n| P1-001 | `[x]` | x |\n";

#[test]
fn every_original_task_has_one_summary_row() {
    let summary =
        "| [P1-001](TODO.md#a) · One | Verified |\n| [P1-002](TODO.md#b) · Two | Open |\n";
    assert!(check_original_tasks(TODO, summary).is_empty());
    let missing =
        "| [P1-001](TODO.md#a) · One | Verified |\n| [P1-001](TODO.md#a) · One | Open |\n";
    let found: Vec<String> = check_original_tasks(TODO, missing)
        .into_iter()
        .map(|f| f.message)
        .collect();
    assert_eq!(
        found,
        ["task P1-001 has two rows", "task P1-002 has no row"]
    );
    let twice = format!("{TODO}## P1-002 — Again\n");
    assert!(
        check_original_tasks(&twice, summary)
            .iter()
            .any(|f| f.message.contains("two headings"))
    );
}

const SPEC: &str = "**X-SAFE-01.** One.\n\n**X-DOC-01.** Two.\n";

fn register(parent_state: &str, child_b: char, evidence: &str, owners: &str) -> String {
    format!(
        "| Task | Outcome | State |\n| --- | --- | --- |\n| T-A | a | [x] |\n| T-B | b | {parent_state} |\n\n\
         - [x] **T-A-01** one\n- [x] **T-B-01** two\n- [{child_b}] **T-B-02** three\n\n\
         | Requirement | Tasks |\n| --- | --- |\n{owners}\n\n\
         | Scenario | Covering tasks |\n| --- | --- |\n| s | T-B-01 through T-B-02 |\n\n\
         | Work | Candidate | Remaining |\n| --- | --- | --- |\n| T-A | `abc` | none |\n\
         | T-B | {evidence} | T-B-02 |\n"
    )
}

const OWNERS: &str = "| X-SAFE-01 | T-A-01 |\n| X-DOC-01 | T-B-01, T-B-02 |";

#[test]
fn a_consistent_register_passes() {
    let todo = register("[-]", ' ', "`def`", OWNERS);
    assert_eq!(check_register("todo", &todo, "spec", SPEC), Vec::new());
}

#[test]
fn register_inconsistencies_are_found() {
    let cases = [
        (
            register("[x]", ' ', "`def`", OWNERS),
            "T-B is [x] but T-B-02 is [ ]",
        ),
        (
            register("[ ]", 'x', "Pending", OWNERS),
            "T-B is [ ] but T-B-01 is [x]",
        ),
        (
            register("[ ]", ' ', "`def`", OWNERS),
            "T-B is [ ] but its evidence row is filled in",
        ),
        (
            register("[x]", 'x', "Pending", OWNERS),
            "T-B is [x] but its evidence row is pending",
        ),
        (
            register("[-]", ' ', "`def`", "| X-SAFE-01 | T-A-01 |"),
            "requirement X-DOC-01 has no owner",
        ),
        (
            register(
                "[-]",
                ' ',
                "`def`",
                &format!("{OWNERS}\n| X-SAFE-01 | T-A-01 |"),
            ),
            "X-SAFE-01 is owned twice",
        ),
        (
            register(
                "[-]",
                ' ',
                "`def`",
                "| X-SAFE-01 | T-A-09 |\n| X-DOC-01 | T-B-01 |",
            ),
            "X-SAFE-01 names unknown task T-A-09",
        ),
        (
            register("[-]", ' ', "`def`", OWNERS)
                .replace("- [x] **T-A-01** one", "- [x] **T-B-01** one"),
            "task T-B-01 is listed twice",
        ),
        (
            register("[-]", ' ', "`def`", OWNERS)
                .replace("| T-A | a | [x] |", "| T-A | a | done |"),
            "register row T-A has no state cell",
        ),
    ];
    for (todo, expected) in cases {
        let found = check_register("todo", &todo, "spec", SPEC);
        assert!(
            found.iter().any(|f| f.message.starts_with(expected)),
            "expected {expected:?} in {found:?}"
        );
    }
}

#[test]
fn ranges_expand_and_unknown_ids_are_reported() {
    let known: BTreeSet<String> = ["T-A-01", "T-A-02", "T-A-03"]
        .into_iter()
        .map(str::to_owned)
        .collect();
    let (found, unknown) = named_tasks("T-A-01 through T-A-03, and C-09-01", &known);
    assert_eq!(found, ["T-A-01", "T-A-02", "T-A-03"]);
    assert_eq!(unknown, ["C-09-01"]);
}
