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

mod ignored_tests {
    //! CCF-INTEGRATION-04: the ignored-test rule, each case with a failing control.

    use crate::ignored::*;

    // `IGNORE` stands for the attribute, so no line of this file starts with it.
    const SOURCE: &str = "#[test]\nIGNORE = \"needs a private bus: run with dbus-run-session\"]\n\
                          fn parent_over_a_private_bus() {}\n\n#[test]\n\
                          IGNORE = \"run by parent_over_a_private_bus\"]\nfn scenario_one() {}\n\
                          fn helper() { let _ = \"IGNORE] fn not_a_test()\"; }\n";

    fn source(text: &str) -> String {
        text.replace("IGNORE", "#[ignore")
    }

    fn lib_tests() -> Vec<IgnoredTest> {
        parse_ignored(
            "apps/daemon/src/area/bus_tests.rs",
            &source(SOURCE),
            "blueroute-daemon",
            &Target::Source("area::bus_tests".to_owned()),
        )
    }

    fn integration(name: &str, reason: &str) -> Vec<IgnoredTest> {
        let text = source(&format!(
            "#[test]\nIGNORE = \"{reason}\"]\nasync fn {name}() {{}}\n"
        ));
        parse_ignored(
            "crates/blueroute-client/tests/watcher.rs",
            &text,
            "blueroute-client",
            &Target::Integration("watcher".to_owned()),
        )
    }

    #[test]
    fn attributes_inside_strings_are_not_tests_and_reasons_are_kept() {
        let tests = lib_tests();
        let names: Vec<&str> = tests.iter().map(|test| test.name.as_str()).collect();
        assert_eq!(names, ["parent_over_a_private_bus", "scenario_one"]);
        assert_eq!(tests[1].reason, "run by parent_over_a_private_bus");
        assert_eq!(tests[0].line, 2);
    }

    #[test]
    fn an_exact_lib_run_under_a_bus_covers_the_parent_and_its_scenario() {
        let ci = "        run: dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- \
                  --ignored --exact area::bus_tests::parent_over_a_private_bus\n";
        assert_eq!(check_ignored(&lib_tests(), &parse_invocations(ci)), []);
    }

    #[test]
    fn a_test_no_ci_line_runs_is_reported() {
        let ci = "        run: dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- \
                  --ignored --exact area::bus_tests::another\n";
        let findings = check_ignored(&lib_tests(), &parse_invocations(ci));
        assert_eq!(findings.len(), 2, "{findings:?}");
        assert!(
            findings[0]
                .message
                .contains("`parent_over_a_private_bus` is run by no")
        );
        // The stale exact name runs nothing, which is the silent skip this check exists for.
        assert!(findings[1].message.contains("selects no ignored test"));
        assert_eq!(findings[1].line, 1);
    }

    #[test]
    fn a_bus_test_run_without_a_private_bus_is_reported() {
        let ci = "        run: cargo test -p blueroute-daemon --lib --locked -- --ignored \
                  --exact area::bus_tests::parent_over_a_private_bus\n";
        let findings = check_ignored(&lib_tests(), &parse_invocations(ci));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(findings[0].message.contains("without dbus-run-session"));
    }

    #[test]
    fn a_scenario_whose_parent_is_missing_is_reported() {
        let mut tests = lib_tests();
        tests.remove(0);
        let ci = "        run: dbus-run-session -- cargo test -p blueroute-daemon --lib --locked -- \
                  --ignored scenario_one\n";
        let findings = check_ignored(&tests, &parse_invocations(ci));
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(
            findings[0]
                .message
                .contains("not an ignored test in this file")
        );
    }

    #[test]
    fn package_target_and_filter_must_all_match() {
        let tests = integration(
            "tui_watcher_sees_owner_change",
            "needs a private D-Bus session",
        );
        let covered = |ci: &str| check_ignored(&tests, &parse_invocations(ci)).is_empty();
        assert!(covered(
            "dbus-run-session -- cargo test -p blueroute-client --test watcher --locked -- --ignored"
        ));
        assert!(covered(
            "dbus-run-session -- cargo test -p blueroute-client --test watcher --locked \
             tui_watcher_sees_owner_change -- --ignored --exact"
        ));
        assert!(covered(
            "dbus-run-session -- cargo test -p blueroute-client --test watcher -- --ignored owner"
        ));
        // Another package, another test file, the library, an inexact name or a test without
        // `--ignored` does not run it.
        for ci in [
            "dbus-run-session -- cargo test -p blueroute-daemon --test watcher -- --ignored",
            "dbus-run-session -- cargo test -p blueroute-client --test owner_watch -- --ignored",
            "dbus-run-session -- cargo test -p blueroute-client --lib -- --ignored",
            "dbus-run-session -- cargo test -p blueroute-client --test watcher -- --ignored \
             --exact tui_watcher",
            "dbus-run-session -- cargo test -p blueroute-client --test watcher",
        ] {
            assert!(!covered(ci), "{ci}");
        }
    }

    #[test]
    fn a_redirected_probe_line_is_parsed_up_to_the_redirection() {
        let ci = "          if cargo test -p blueroute-protocol --test ci_failure_probe --locked -- \
                  --ignored --exact deliberate_ci_failure_probe >\"$log\" 2>&1; then\n";
        let found = parse_invocations(ci);
        assert_eq!(found.len(), 1);
        assert_eq!(
            found[0].filter.as_deref(),
            Some("deliberate_ci_failure_probe")
        );
        assert_eq!(
            found[0].selector,
            Selector::Test("ci_failure_probe".to_owned())
        );
        assert!(found[0].exact && !found[0].bus);
    }
}
