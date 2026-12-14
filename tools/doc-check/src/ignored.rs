//! Every ignored test is run by CI, and every CI run of ignored tests runs one (CCF-INTEGRATION-04,
//! requirement CF-VERIFY-02).
//!
//! An `#[ignore]` test is skipped by `cargo test --workspace`, so a private-bus test that no CI
//! step names would never run, and a step whose filter no longer matches a test (a rename, a moved
//! module) runs nothing and still passes. Both fail this check:
//!
//! - every ignored test must be selected by a `cargo test ... --ignored` line in the CI workflow,
//!   by package, target (`--test <file>`, or `--lib` / no target for tests under `src/`) and name
//!   filter (`--exact` or substring); a test whose ignore reason mentions a bus must be run under
//!   `dbus-run-session`;
//! - a test ignored with the reason `run by <parent>` is a scenario its parent runs in a child
//!   process (the parent asserts the child's pass count); the parent must be an ignored test in
//!   the same file;
//! - every CI line that runs ignored tests must select at least one.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::{Finding, finding, read, rel};

/// The workflow whose `cargo test` lines run the ignored tests.
pub const CI_WORKFLOW: &str = ".github/workflows/ci.yml";

/// Where an ignored test is compiled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// An integration test file `tests/<name>.rs`.
    Integration(String),
    /// A unit test under `src/`, in this module path (empty for the crate root).
    Source(String),
}

/// One `#[ignore]` test.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IgnoredTest {
    pub file: String,
    pub line: usize,
    pub package: String,
    pub target: Target,
    pub name: String,
    pub reason: String,
}

impl IgnoredTest {
    fn parent(&self) -> Option<&str> {
        self.reason.strip_prefix("run by ").map(str::trim)
    }

    fn needs_bus(&self) -> bool {
        let reason = self.reason.to_ascii_lowercase();
        reason.contains("bus") && self.parent().is_none()
    }
}

/// What a CI `cargo test` line selects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selector {
    /// `--test <name>`.
    Test(String),
    /// `--lib`.
    Lib,
    /// No target option: every target of the package.
    All,
    /// Another target option (`--bin`, `--doc`, ...), which selects no test here.
    Other,
}

/// One `cargo test` line of the CI workflow that runs ignored tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invocation {
    pub line: usize,
    pub package: Option<String>,
    pub selector: Selector,
    pub filter: Option<String>,
    pub exact: bool,
    pub bus: bool,
}

/// Every `#[ignore]` test in `text`, a Rust file of `package` compiled in `target`. Only lines
/// that begin with the attribute count, so text inside string literals is never taken for one.
pub fn parse_ignored(file: &str, text: &str, package: &str, target: &Target) -> Vec<IgnoredTest> {
    let lines: Vec<&str> = text.lines().collect();
    let mut tests = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        if !trimmed.starts_with("#[ignore") {
            continue;
        }
        let reason = match (trimmed.find('"'), trimmed.rfind('"')) {
            (Some(start), Some(end)) if end > start => trimmed[start + 1..end].to_owned(),
            _ => String::new(),
        };
        // The function follows, after any further attributes.
        let name = lines[index + 1..]
            .iter()
            .take(8)
            .find_map(|next| function_name(next));
        if let Some(name) = name {
            tests.push(IgnoredTest {
                file: file.to_owned(),
                line: index + 1,
                package: package.to_owned(),
                target: target.clone(),
                name,
                reason,
            });
        }
    }
    tests
}

fn function_name(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = ["fn ", "async fn ", "pub fn ", "pub(crate) fn "]
        .iter()
        .find_map(|prefix| trimmed.strip_prefix(prefix))?;
    let name: String = rest
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '_')
        .collect();
    (!name.is_empty()).then_some(name)
}

/// The `cargo test` lines of a workflow that run ignored tests.
pub fn parse_invocations(workflow: &str) -> Vec<Invocation> {
    let mut found = Vec::new();
    for (index, line) in workflow.lines().enumerate() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let Some(start) = tokens.windows(2).position(|pair| pair == ["cargo", "test"]) else {
            continue;
        };
        let bus = tokens[..start].contains(&"dbus-run-session");
        let mut package = None;
        let mut selector = Selector::All;
        let mut filter = None;
        let mut exact = false;
        let mut ignored = false;
        let mut harness = false;
        let mut words = tokens[start + 2..].iter();
        while let Some(&word) = words.next() {
            if word.starts_with('>') || word.ends_with(';') || ["|", "&&", "then"].contains(&word) {
                break;
            }
            match word {
                "--" => harness = true,
                "-p" | "--package" if !harness => package = words.next().map(|w| (*w).to_owned()),
                "--test" if !harness => {
                    selector = words
                        .next()
                        .map_or(Selector::Other, |w| Selector::Test((*w).to_owned()));
                }
                "--lib" if !harness => selector = Selector::Lib,
                "--bin" | "--bins" | "--doc" | "--example" | "--bench" if !harness => {
                    selector = Selector::Other;
                }
                "--ignored" | "--include-ignored" if harness => ignored = true,
                "--exact" if harness => exact = true,
                _ if !word.starts_with('-') => filter = Some(word.to_owned()),
                _ => {}
            }
        }
        if ignored {
            found.push(Invocation {
                line: index + 1,
                package,
                selector,
                filter,
                exact,
                bus,
            });
        }
    }
    found
}

/// Whether `invocation` runs `test`.
pub fn selects(invocation: &Invocation, test: &IgnoredTest) -> bool {
    if invocation.package.as_deref() != Some(test.package.as_str()) {
        return false;
    }
    let path = match &test.target {
        Target::Integration(file) => {
            if invocation.selector != Selector::Test(file.clone()) {
                return false;
            }
            test.name.clone()
        }
        Target::Source(module) => {
            if !matches!(invocation.selector, Selector::Lib | Selector::All) {
                return false;
            }
            if module.is_empty() {
                test.name.clone()
            } else {
                format!("{module}::{}", test.name)
            }
        }
    };
    match (&invocation.filter, invocation.exact) {
        (None, _) => true,
        (Some(filter), true) => match &test.target {
            Target::Integration(_) => *filter == test.name,
            // An inline `mod` inside the file may add segments between the file's module path
            // and the test name.
            Target::Source(module) => {
                *filter == path
                    || (filter.ends_with(&format!("::{}", test.name))
                        && (module.is_empty() || filter.starts_with(&format!("{module}::"))))
            }
        },
        (Some(filter), false) => path.contains(filter.as_str()),
    }
}

/// The findings for `tests` against the CI `invocations`.
pub fn check_ignored(tests: &[IgnoredTest], invocations: &[Invocation]) -> Vec<Finding> {
    let mut findings = Vec::new();
    if tests.is_empty() {
        findings.push(finding(CI_WORKFLOW, 0, "no ignored tests found"));
    }
    for test in tests {
        if let Some(parent) = test.parent() {
            let runs_it = tests.iter().any(|other| {
                other.file == test.file && other.name == parent && other.parent().is_none()
            });
            if !runs_it {
                findings.push(finding(
                    &test.file,
                    test.line,
                    format!(
                        "`{}` says it is run by `{parent}`, which is not an ignored test in this \
                         file",
                        test.name
                    ),
                ));
            }
            continue;
        }
        let selecting: Vec<&Invocation> = invocations
            .iter()
            .filter(|invocation| selects(invocation, test))
            .collect();
        if selecting.is_empty() {
            findings.push(finding(
                &test.file,
                test.line,
                format!(
                    "ignored test `{}` is run by no `cargo test ... --ignored` line in {CI_WORKFLOW}",
                    test.name
                ),
            ));
        } else if test.needs_bus() && !selecting.iter().any(|invocation| invocation.bus) {
            findings.push(finding(
                &test.file,
                test.line,
                format!(
                    "ignored test `{}` needs a private bus but CI runs it without dbus-run-session",
                    test.name
                ),
            ));
        }
    }
    for invocation in invocations {
        if !tests.iter().any(|test| selects(invocation, test)) {
            findings.push(finding(
                CI_WORKFLOW,
                invocation.line,
                "this `cargo test ... --ignored` line selects no ignored test, so it runs nothing",
            ));
        }
    }
    findings
}

/// Every ignored test under `apps/`, `crates/` and `tools/`.
pub fn ignored_tests(root: &Path) -> Vec<IgnoredTest> {
    let mut files = Vec::new();
    for dir in ["apps", "crates", "tools"] {
        rust_files(&root.join(dir), &mut files);
    }
    files.sort();
    let mut tests = Vec::new();
    for file in files {
        let Some((package, target)) = locate(&file) else {
            continue;
        };
        let text = fs::read_to_string(&file).unwrap_or_default();
        tests.extend(parse_ignored(&rel(root, &file), &text, &package, &target));
    }
    tests
}

/// The ignored-test findings for the repository at `root`.
pub fn check_repository_ignored(root: &Path) -> Vec<Finding> {
    let tests = ignored_tests(root);
    let invocations = parse_invocations(&read(root, CI_WORKFLOW));
    check_ignored(&tests, &invocations)
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        if path.is_dir() {
            if !["target", "node_modules", "dist", ".git"]
                .iter()
                .any(|skip| name == *skip)
            {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// The package that compiles `file`, and in which target.
fn locate(file: &Path) -> Option<(String, Target)> {
    let mut dir = file.parent()?;
    loop {
        let manifest = dir.join("Cargo.toml");
        if let Some(package) = package_name(&manifest) {
            let inside = file.strip_prefix(dir).ok()?;
            let parts: Vec<String> = inside
                .components()
                .map(|part| part.as_os_str().to_string_lossy().into_owned())
                .collect();
            return match parts.first().map(String::as_str) {
                Some("tests") if parts.len() == 2 => Some((
                    package,
                    Target::Integration(parts[1].trim_end_matches(".rs").to_owned()),
                )),
                Some("src") => Some((package, Target::Source(module_path(&parts[1..])))),
                _ => None,
            };
        }
        dir = dir.parent()?;
    }
}

fn module_path(parts: &[String]) -> String {
    let mut segments: Vec<&str> = parts
        .iter()
        .map(|part| part.trim_end_matches(".rs"))
        .collect();
    if segments
        .last()
        .is_some_and(|last| ["lib", "main", "mod"].contains(last))
    {
        segments.pop();
    }
    segments.join("::")
}

fn package_name(manifest: &Path) -> Option<String> {
    let text = fs::read_to_string(manifest).ok()?;
    let mut in_package = false;
    let mut names = BTreeSet::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(value) = line.strip_prefix("name") {
            let value = value
                .trim_start()
                .strip_prefix('=')?
                .trim()
                .trim_matches('"');
            names.insert(value.to_owned());
        }
    }
    names.into_iter().next()
}
