//! Repository documentation consistency checks (CCR-R3-06, requirement CF-DOC-06).
//!
//! The checks are deterministic and read only files in the repository:
//!
//! - every local Markdown link resolves to a file, and every `#fragment` to a heading or
//!   `<a id>` in the target, using GitHub's heading slugs;
//! - every row of a Markdown table has as many cells as the table's first row;
//! - original task IDs in `docs/TODO.md` are unique, and the consolidated summary has exactly one
//!   row for each of them;
//! - in each remediation register (a TODO with its companion SPEC), task IDs are unique, every
//!   requirement is owned by exactly one row of known tasks, every scenario names known tasks,
//!   parent states agree with their children, and the evidence register agrees with the parents;
//! - every ignored test is run by a CI step, and every CI step that runs ignored tests selects one
//!   ([`ignored`], CCF-INTEGRATION-04).
//!
//! The test `tests/repository_docs.rs` runs them in `cargo test --workspace`; the binary prints
//! the same findings for a manual run.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub mod ignored;

/// One problem found in one file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub file: String,
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}: {}", self.file, self.line, self.message)
    }
}

fn finding(file: &str, line: usize, message: impl Into<String>) -> Finding {
    Finding {
        file: file.to_owned(),
        line,
        message: message.into(),
    }
}

/// A remediation register: its TODO and the SPEC that defines its requirements.
#[derive(Debug, Clone, Copy)]
pub struct Register {
    pub todo: &'static str,
    pub spec: &'static str,
}

/// The registers whose current status this repository keeps.
pub const REGISTERS: &[Register] = &[
    Register {
        todo: "docs/CODE_REVIEW_CONSOLIDATED_REMEDIATION_TODO.md",
        spec: "docs/CODE_REVIEW_CONSOLIDATED_REMEDIATION_SPEC.md",
    },
    Register {
        todo: "docs/CODE_REVIEW_CONSOLIDATED_FOLLOWUP_TODO.md",
        spec: "docs/CODE_REVIEW_CONSOLIDATED_FOLLOWUP_SPEC.md",
    },
];

/// Runs every check over the repository at `root`.
pub fn check_repository(root: &Path) -> Vec<Finding> {
    let mut findings = Vec::new();
    let files = markdown_files(root);
    if files.is_empty() {
        findings.push(finding(".", 0, "no Markdown files found"));
    }
    let mut docs = Docs::new();
    for file in &files {
        findings.extend(check_tables(&rel(root, file), &docs.text(file)));
        findings.extend(check_links(root, file, &mut docs));
    }
    findings.extend(check_original_tasks(
        &read(root, "docs/TODO.md"),
        &read(root, "docs/TODO_CONSOLIDATED.md"),
    ));
    for register in REGISTERS {
        findings.extend(check_register(
            register.todo,
            &read(root, register.todo),
            register.spec,
            &read(root, register.spec),
        ));
    }
    findings.extend(ignored::check_repository_ignored(root));
    findings
}

fn read(root: &Path, path: &str) -> String {
    fs::read_to_string(root.join(path)).unwrap_or_default()
}

fn rel(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .into_owned()
}

/// The tracked documentation: the root guides, everything under `docs/`, and crate and app
/// READMEs. Untracked local notes at the root (for example `AGENTS.md`) are not included.
pub fn markdown_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for name in ["README.md", "CONTRIBUTING.md", "CLAUDE.md"] {
        let path = root.join(name);
        if path.is_file() {
            files.push(path);
        }
    }
    walk(&root.join("docs"), &mut files);
    for dir in ["crates", "apps"] {
        if let Ok(entries) = fs::read_dir(root.join(dir)) {
            for entry in entries.flatten() {
                let readme = entry.path().join("README.md");
                if readme.is_file() {
                    files.push(readme);
                }
            }
        }
    }
    files.sort();
    files
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

struct Docs {
    texts: BTreeMap<PathBuf, String>,
    anchors: BTreeMap<PathBuf, BTreeSet<String>>,
}

impl Docs {
    fn new() -> Self {
        Self {
            texts: BTreeMap::new(),
            anchors: BTreeMap::new(),
        }
    }

    fn text(&mut self, path: &Path) -> String {
        self.texts
            .entry(path.to_owned())
            .or_insert_with(|| fs::read_to_string(path).unwrap_or_default())
            .clone()
    }

    fn anchors(&mut self, path: &Path) -> &BTreeSet<String> {
        if !self.anchors.contains_key(path) {
            let text = self.text(path);
            self.anchors.insert(path.to_owned(), anchors(&text));
        }
        &self.anchors[path]
    }
}

/// Lines outside fenced code blocks, with their 1-based numbers.
fn prose_lines(text: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        let marker = ["```", "~~~"].into_iter().find(|m| trimmed.starts_with(m));
        match (fence, marker) {
            (None, Some(m)) => fence = Some(m),
            (Some(open), Some(m)) if open == m => fence = None,
            (None, None) => out.push((index + 1, line)),
            _ => {}
        }
    }
    out
}

/// GitHub's heading slug: lower case, drop everything but letters, digits, `_`, `-` and
/// spaces, then spaces become hyphens.
pub fn slug(heading: &str) -> String {
    heading
        .trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

/// Replaces `[text](target)` with `text`.
fn strip_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('[') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find("](") {
            Some(close) if !after[..close].contains('[') => {
                let label = &after[..close];
                match after[close + 2..].find(')') {
                    Some(end) => {
                        out.push_str(label);
                        rest = &after[close + 2 + end + 1..];
                    }
                    None => {
                        out.push('[');
                        rest = after;
                    }
                }
            }
            _ => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Every fragment a link may name in this document.
pub fn anchors(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for (_, line) in prose_lines(text) {
        let hashes = line.chars().take_while(|c| *c == '#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
            let title = line[hashes..].trim().trim_end_matches('#').trim();
            let base = slug(&strip_links(title));
            let count = seen.entry(base.clone()).or_insert(0);
            found.insert(if *count == 0 {
                base.clone()
            } else {
                format!("{base}-{count}")
            });
            *count += 1;
        }
        for attr in ["<a id=\"", "<a name=\""] {
            let mut rest = line;
            while let Some(start) = rest.find(attr) {
                let value = &rest[start + attr.len()..];
                if let Some(end) = value.find('"') {
                    found.insert(value[..end].to_owned());
                }
                rest = value;
            }
        }
    }
    found
}

/// Removes inline code spans, so that example links inside them are not checked.
fn without_code_spans(line: &str) -> String {
    let mut out = String::new();
    let mut in_code = false;
    for c in line.chars() {
        if c == '`' {
            in_code = !in_code;
        } else if !in_code {
            out.push(c);
        }
    }
    out
}

/// The targets of `[text](target)` links on one line.
pub fn link_targets(line: &str) -> Vec<String> {
    let line = without_code_spans(line);
    let mut targets = Vec::new();
    let mut rest = line.as_str();
    while let Some(start) = rest.find("](") {
        let after = &rest[start + 2..];
        let end = after
            .find(|c: char| c == ')' || c.is_whitespace())
            .unwrap_or(after.len());
        if after[end..].starts_with(')') && end > 0 {
            targets.push(after[..end].to_owned());
        }
        rest = &after[end..];
    }
    targets
}

fn is_external(target: &str) -> bool {
    let scheme = target.split(':').next().unwrap_or("");
    target.contains(':') && !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_lowercase())
}

fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

fn check_links(root: &Path, file: &Path, docs: &mut Docs) -> Vec<Finding> {
    let name = rel(root, file);
    let text = docs.text(file);
    let mut findings = Vec::new();
    for (number, line) in prose_lines(&text) {
        for target in link_targets(line) {
            if is_external(&target) {
                continue;
            }
            let (path, fragment) = match target.split_once('#') {
                Some((path, fragment)) => (path, Some(fragment)),
                None => (target.as_str(), None),
            };
            let resolved = if path.is_empty() {
                file.to_owned()
            } else {
                normalize(&file.parent().unwrap_or(root).join(path))
            };
            if !resolved.exists() {
                findings.push(finding(
                    &name,
                    number,
                    format!("link target missing: {target}"),
                ));
                continue;
            }
            let is_markdown = resolved.extension().is_some_and(|ext| ext == "md");
            if let Some(fragment) = fragment.filter(|_| is_markdown)
                && !docs.anchors(&resolved).contains(fragment)
            {
                findings.push(finding(&name, number, format!("anchor missing: {target}")));
            }
        }
    }
    findings
}

/// Cells in one table row, splitting on `|` not escaped with a backslash.
pub fn cell_count(row: &str) -> usize {
    cells(row).len()
}

/// Every row of a table has as many cells as its header.
pub fn check_tables(name: &str, text: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut header: Option<usize> = None;
    let mut previous = 0;
    for (number, line) in prose_lines(text) {
        if number != previous + 1 {
            header = None;
        }
        previous = number;
        if !line.starts_with('|') {
            header = None;
            continue;
        }
        let cells = cell_count(line);
        match header {
            None => header = Some(cells),
            Some(expected) if expected != cells => findings.push(finding(
                name,
                number,
                format!("table row has {cells} cells, its header has {expected}"),
            )),
            Some(_) => {}
        }
    }
    findings
}

/// `P6-012` and the like.
fn is_original_task(id: &str) -> bool {
    let Some((phase, number)) = id.split_once('-') else {
        return false;
    };
    phase.len() >= 2
        && phase.starts_with('P')
        && phase[1..].chars().all(|c| c.is_ascii_digit())
        && number.len() == 3
        && number.chars().all(|c| c.is_ascii_digit())
}

/// Task headings in `TODO.md` are unique, overview rows name known tasks once, and the
/// consolidated summary has exactly one row per task.
pub fn check_original_tasks(todo: &str, consolidated: &str) -> Vec<Finding> {
    const TODO: &str = "docs/TODO.md";
    const SUMMARY: &str = "docs/TODO_CONSOLIDATED.md";
    let mut findings = Vec::new();
    let mut tasks = BTreeSet::new();
    for (number, line) in prose_lines(todo) {
        if let Some(id) = line
            .strip_prefix("## ")
            .and_then(|r| r.split_whitespace().next())
            && is_original_task(id)
            && !tasks.insert(id.to_owned())
        {
            findings.push(finding(TODO, number, format!("task {id} has two headings")));
        }
    }
    if tasks.is_empty() {
        findings.push(finding(TODO, 0, "no task headings found"));
    }
    let mut overview = BTreeSet::new();
    for (number, line) in prose_lines(todo) {
        let Some(id) = line.strip_prefix("| ").and_then(|r| r.split(' ').next()) else {
            continue;
        };
        if !is_original_task(id) {
            continue;
        }
        if !overview.insert(id.to_owned()) {
            findings.push(finding(
                TODO,
                number,
                format!("task {id} has two overview rows"),
            ));
        }
        if !tasks.contains(id) {
            findings.push(finding(
                TODO,
                number,
                format!("overview row {id} has no heading"),
            ));
        }
    }
    let mut rows = BTreeSet::new();
    for (number, line) in prose_lines(consolidated) {
        let Some(rest) = line.strip_prefix("| [") else {
            continue;
        };
        let Some((id, after)) = rest.split_once(']') else {
            continue;
        };
        if !is_original_task(id) || !after.starts_with("(TODO.md#") {
            continue;
        }
        if !rows.insert(id.to_owned()) {
            findings.push(finding(SUMMARY, number, format!("task {id} has two rows")));
        }
        if !tasks.contains(id) {
            findings.push(finding(
                SUMMARY,
                number,
                format!("row {id} is not a task in TODO.md"),
            ));
        }
    }
    for id in tasks.difference(&rows) {
        findings.push(finding(SUMMARY, 0, format!("task {id} has no row")));
    }
    findings
}

/// `C-01-03`, `CCR-R1-07`, `CCF-INTEGRATION-01`: segments of capitals and digits, the last
/// two digits.
fn is_task_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.len() >= 2
        && parts.iter().all(|p| {
            !p.is_empty()
                && p.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
        })
        && parts[0].starts_with(|c: char| c.is_ascii_uppercase())
        && parts
            .last()
            .is_some_and(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_digit()))
}

fn parent_of(id: &str) -> &str {
    id.rsplit_once('-').map_or(id, |(parent, _)| parent)
}

fn cells(row: &str) -> Vec<String> {
    let row = row.trim().trim_start_matches('|').trim_end_matches('|');
    let mut out = vec![String::new()];
    let mut escaped = false;
    for c in row.chars() {
        if c == '|' && !escaped {
            out.push(String::new());
        } else if let Some(cell) = out.last_mut() {
            cell.push(c);
        }
        escaped = c == '\\' && !escaped;
    }
    out.into_iter().map(|cell| cell.trim().to_owned()).collect()
}

/// The data rows of the first table whose first header cell is one of `headers`. Later
/// tables with the same header (for example in a journal) are not the register.
fn tables_with_header<'a>(text: &'a str, headers: &[&str]) -> Vec<(usize, Vec<String>)> {
    let lines: Vec<(usize, &'a str)> = prose_lines(text);
    let mut rows = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let (_, line) = lines[index];
        let starts_table = line.starts_with('|')
            && (index == 0 || !lines[index - 1].1.starts_with('|'))
            && cells(line)
                .first()
                .is_some_and(|c| headers.contains(&c.as_str()));
        if !starts_table {
            index += 1;
            continue;
        }
        index += 2;
        while index < lines.len() && lines[index].1.starts_with('|') {
            rows.push((lines[index].0, cells(lines[index].1)));
            index += 1;
        }
        break;
    }
    rows
}

/// Task IDs named in a cell, with `A through B` ranges expanded. Words that look like task
/// IDs but are not known are returned separately.
fn named_tasks(cell: &str, known: &BTreeSet<String>) -> (Vec<String>, Vec<String>) {
    let words: Vec<&str> = cell
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut found = Vec::new();
    let mut unknown = Vec::new();
    for (index, word) in words.iter().enumerate() {
        if known.contains(*word) {
            found.push((*word).to_owned());
        } else if is_task_id(word) {
            unknown.push((*word).to_owned());
        }
        if *word == "through" && index > 0 && index + 1 < words.len() {
            let (from, to) = (words[index - 1], words[index + 1]);
            if is_task_id(from) && is_task_id(to) && parent_of(from) == parent_of(to) {
                let number = |id: &str| id.rsplit('-').next().and_then(|n| n.parse::<u32>().ok());
                if let (Some(a), Some(b)) = (number(from), number(to)) {
                    for n in a + 1..b {
                        let id = format!("{}-{n:02}", parent_of(from));
                        if known.contains(&id) {
                            found.push(id);
                        } else {
                            unknown.push(id);
                        }
                    }
                }
            }
        }
    }
    (found, unknown)
}

/// Requirement IDs a SPEC defines with a bold `**ID.**` paragraph opening.
fn requirements(spec: &str) -> BTreeSet<String> {
    prose_lines(spec)
        .into_iter()
        .filter_map(|(_, line)| line.strip_prefix("**")?.split_once(".**").map(|(id, _)| id))
        .filter(|id| is_task_id(id))
        .map(str::to_owned)
        .collect()
}

/// Unique IDs, requirement and scenario ownership, and parent/child/evidence agreement in one
/// remediation register.
pub fn check_register(todo_name: &str, todo: &str, spec_name: &str, spec: &str) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut children: BTreeMap<String, char> = BTreeMap::new();
    for (number, line) in prose_lines(todo) {
        let Some(rest) = line.strip_prefix("- [") else {
            continue;
        };
        let mut chars = rest.chars();
        let (Some(state), Some(']')) = (chars.next(), chars.next()) else {
            continue;
        };
        let Some(id) = chars
            .as_str()
            .strip_prefix(" **")
            .and_then(|r| r.split("**").next())
        else {
            continue;
        };
        if !is_task_id(id) {
            continue;
        }
        if !matches!(state, ' ' | 'x' | '-') {
            findings.push(finding(
                todo_name,
                number,
                format!("{id} has state [{state}]"),
            ));
        }
        if children.insert(id.to_owned(), state).is_some() {
            findings.push(finding(
                todo_name,
                number,
                format!("task {id} is listed twice"),
            ));
        }
    }
    let mut parents: BTreeMap<String, (usize, char)> = BTreeMap::new();
    for (number, row) in tables_with_header(todo, &["Task"]) {
        let id = row[0].clone();
        let state = match row.last().map(String::as_str) {
            Some("[x]") => 'x',
            Some("[-]") => '-',
            Some("[ ]") => ' ',
            other => {
                findings.push(finding(
                    todo_name,
                    number,
                    format!("register row {id} has no state cell (found {other:?})"),
                ));
                continue;
            }
        };
        if parents.insert(id.clone(), (number, state)).is_some() {
            findings.push(finding(
                todo_name,
                number,
                format!("register row {id} is repeated"),
            ));
        }
    }
    if parents.is_empty() || children.is_empty() {
        findings.push(finding(
            todo_name,
            0,
            "register table or task list not found",
        ));
        return findings;
    }
    for (id, state) in &children {
        let Some((number, parent_state)) = parents.get(parent_of(id)) else {
            findings.push(finding(todo_name, 0, format!("{id} has no register row")));
            continue;
        };
        let parent = parent_of(id);
        if *parent_state == 'x' && *state != 'x' {
            findings.push(finding(
                todo_name,
                *number,
                format!("{parent} is [x] but {id} is [{state}]"),
            ));
        }
        if *parent_state == ' ' && *state != ' ' {
            findings.push(finding(
                todo_name,
                *number,
                format!("{parent} is [ ] but {id} is [{state}]"),
            ));
        }
    }
    for (parent, (number, _)) in &parents {
        if !children.keys().any(|id| parent_of(id) == parent) {
            findings.push(finding(
                todo_name,
                *number,
                format!("{parent} has no tasks"),
            ));
        }
    }
    let mut evidence: BTreeMap<String, usize> = BTreeMap::new();
    for (number, row) in tables_with_header(todo, &["Work"]) {
        let Some((_, state)) = parents.get(&row[0]) else {
            continue;
        };
        *evidence.entry(row[0].clone()).or_insert(0) += 1;
        let pending = row.get(1).is_some_and(|c| c == "Pending");
        if *state == ' ' && !pending {
            findings.push(finding(
                todo_name,
                number,
                format!("{} is [ ] but its evidence row is filled in", row[0]),
            ));
        }
        if *state == 'x' && row.iter().any(|c| c == "Pending") {
            findings.push(finding(
                todo_name,
                number,
                format!("{} is [x] but its evidence row is pending", row[0]),
            ));
        }
    }
    for (parent, (number, _)) in &parents {
        match evidence.get(parent) {
            Some(1) => {}
            Some(n) => findings.push(finding(
                todo_name,
                *number,
                format!("{parent} has {n} current evidence rows"),
            )),
            None => findings.push(finding(
                todo_name,
                *number,
                format!("{parent} has no evidence row"),
            )),
        }
    }
    let mut known: BTreeSet<String> = children.keys().cloned().collect();
    known.extend(parents.keys().cloned());
    let defined = requirements(spec);
    if defined.is_empty() {
        findings.push(finding(spec_name, 0, "no requirements found"));
    }
    let mut owned: BTreeSet<String> = BTreeSet::new();
    for (number, row) in tables_with_header(todo, &["Requirement", "Specification requirement"]) {
        let ids: Vec<&str> = row[0].split(',').map(str::trim).collect();
        for id in &ids {
            if !defined.contains(*id) {
                findings.push(finding(
                    todo_name,
                    number,
                    format!("{id} is not in {spec_name}"),
                ));
            }
            if !owned.insert((*id).to_owned()) {
                findings.push(finding(todo_name, number, format!("{id} is owned twice")));
            }
        }
        findings.extend(check_named(
            todo_name,
            number,
            &row,
            &known,
            &ids.join(", "),
        ));
    }
    for id in defined.difference(&owned) {
        findings.push(finding(
            todo_name,
            0,
            format!("requirement {id} has no owner"),
        ));
    }
    for (number, row) in tables_with_header(todo, &["Scenario", "Specification scenario"]) {
        findings.extend(check_named(todo_name, number, &row, &known, &row[0]));
    }
    findings
}

fn check_named(
    name: &str,
    number: usize,
    row: &[String],
    known: &BTreeSet<String>,
    label: &str,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    let (found, unknown) = named_tasks(row.get(1).map_or("", String::as_str), known);
    if found.is_empty() {
        findings.push(finding(
            name,
            number,
            format!("{label} names no known task"),
        ));
    }
    for id in unknown {
        findings.push(finding(
            name,
            number,
            format!("{label} names unknown task {id}"),
        ));
    }
    findings
}

#[cfg(test)]
mod tests;
