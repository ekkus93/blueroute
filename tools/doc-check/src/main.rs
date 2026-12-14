//! Prints every documentation finding for the repository and exits 1 if there is any.
//!
//! Usage: `cargo run -p blueroute-doc-check --locked [-- <repository root>]`.

use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let root = std::env::args_os().nth(1).map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.."),
        PathBuf::from,
    );
    let findings = blueroute_doc_check::check_repository(&root);
    for finding in &findings {
        println!("{finding}");
    }
    let files = blueroute_doc_check::markdown_files(&root).len();
    let ignored = blueroute_doc_check::ignored::ignored_tests(&root).len();
    println!(
        "{files} Markdown files and {ignored} ignored tests checked, {} finding(s)",
        findings.len()
    );
    if findings.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
