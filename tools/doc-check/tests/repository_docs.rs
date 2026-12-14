//! The repository's own documentation passes every check (CCR-R3-06).

use std::path::Path;

#[test]
fn repository_documentation_is_consistent() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let files = blueroute_doc_check::markdown_files(&root);
    assert!(
        files.len() > 100,
        "found only {} Markdown files",
        files.len()
    );
    // CCF-INTEGRATION-04: the ignored-test check must actually see the private-bus suites.
    let ignored = blueroute_doc_check::ignored::ignored_tests(&root);
    assert!(
        ignored.len() > 100,
        "found only {} ignored tests",
        ignored.len()
    );
    let findings = blueroute_doc_check::check_repository(&root);
    let report: Vec<String> = findings.iter().map(ToString::to_string).collect();
    assert!(
        findings.is_empty(),
        "{} finding(s):\n{}",
        findings.len(),
        report.join("\n")
    );
}
