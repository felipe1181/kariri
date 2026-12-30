//! Checks the repository itself: links, specs, plan and agent skills.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const SPEC_SECTIONS: [&str; 6] = [
    "Problem",
    "Behavior",
    "Errors",
    "Safety and limits",
    "Done when",
    "Open questions",
];
const SPEC_STATUSES: [&str; 4] = ["Draft", "Approved", "In progress", "Done"];
const PLAN_STATUSES: [&str; 4] = ["Free", "Reserved", "In progress", "Done"];

fn read(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn entries(folder: impl AsRef<Path>) -> Vec<PathBuf> {
    let folder = folder.as_ref();
    let mut paths: Vec<PathBuf> = fs::read_dir(folder)
        .unwrap_or_else(|error| panic!("{}: {error}", folder.display()))
        .map(|entry| entry.unwrap().path())
        .collect();
    paths.sort();
    paths
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap().to_string_lossy().into_owned()
}

/// Every Markdown file, except in build output and in Git's own folder.
fn markdown_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in entries(folder) {
        let ignored = ["target", ".git", "node_modules"].contains(&file_name(&path).as_str());
        if path.is_dir() && !ignored {
            files.extend(markdown_files(&path));
        } else if path.extension().is_some_and(|extension| extension == "md") {
            files.push(path);
        }
    }
    files
}

/// The targets of `[text](target)` outside code blocks.
fn links(text: &str) -> Vec<String> {
    let prose: Vec<&str> = text.split("```").step_by(2).collect();
    prose
        .iter()
        .flat_map(|part| part.split("](").skip(1))
        .filter_map(|rest| rest.split_once(')'))
        .map(|(target, _)| target.to_string())
        .collect()
}

/// The address GitHub gives to a heading.
fn anchor(heading: &str) -> String {
    heading
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_'))
        .map(|c| if c == ' ' { '-' } else { c })
        .collect()
}

fn has_anchor(text: &str, wanted: &str) -> bool {
    text.lines()
        .filter(|line| line.starts_with('#'))
        .any(|line| anchor(line.trim_start_matches('#').trim()) == wanted)
}

fn spec_files() -> Vec<PathBuf> {
    entries("specs")
        .into_iter()
        .filter(|path| file_name(path).starts_with(|c: char| c.is_ascii_digit()))
        .collect()
}

/// The cells of each activity in the plan: number, name, size, dependencies,
/// status, owner and spec.
fn activities() -> Vec<Vec<String>> {
    read("docs/plan.md")
        .lines()
        .filter_map(|line| line.strip_prefix("| "))
        .filter(|row| row.starts_with(|c: char| c.is_ascii_digit()))
        .map(|row| row.split('|').map(|cell| cell.trim().to_string()).collect())
        .collect()
}

#[test]
fn links_between_files_work() {
    for file in markdown_files(Path::new(".")) {
        for link in links(&read(&file)) {
            if link.contains("://") {
                continue;
            }
            let (path, anchor) = link.split_once('#').unwrap_or((&link, ""));
            let target = if path.is_empty() {
                file.clone()
            } else {
                file.parent().unwrap().join(path)
            };
            assert!(target.exists(), "{}: broken link {link}", file.display());
            assert!(
                anchor.is_empty() || has_anchor(&read(&target), anchor),
                "{}: no heading for {link}",
                file.display()
            );
        }
    }
}

#[test]
fn specs_are_complete_and_listed() {
    let index = read("specs/README.md");
    let specs = spec_files();
    assert!(!specs.is_empty());
    for path in specs {
        let name = file_name(&path);
        let text = read(&path);
        for section in SPEC_SECTIONS {
            let (_, body) = text
                .split_once(&format!("\n## {section}\n"))
                .unwrap_or_else(|| panic!("{name}: missing section `{section}`"));
            let body = body.split("\n## ").next().unwrap();
            assert!(!body.trim().is_empty(), "{name}: `{section}` is empty");
        }
        let status = SPEC_STATUSES
            .iter()
            .find(|status| text.contains(&format!("**Status:** {status}\\\n")))
            .unwrap_or_else(|| panic!("{name}: status must be one of {SPEC_STATUSES:?}"));
        let listed = index.lines().any(|line| {
            line.contains(&format!("({name})")) && line.contains(&format!("| {status} |"))
        });
        assert!(listed, "{name}: not in specs/README.md as {status}");
    }
}

#[test]
fn plan_is_consistent() {
    let activities = activities();
    assert!(!activities.is_empty());
    let mut known = HashSet::new();
    for cells in &activities {
        let number = &cells[0];
        assert!(cells.len() >= 7, "activity {number}: missing columns");
        assert!(known.insert(number.clone()), "activity {number}: repeated");
    }
    for cells in &activities {
        let (number, dependencies, status, owner) = (&cells[0], &cells[3], &cells[4], &cells[5]);
        assert!(
            PLAN_STATUSES.contains(&status.as_str()),
            "activity {number}: status must be one of {PLAN_STATUSES:?}"
        );
        assert_eq!(
            status == "Free",
            owner.is_empty(),
            "activity {number}: only a free activity has no owner"
        );
        for dependency in dependencies.split(", ").filter(|name| *name != "none") {
            assert!(
                known.contains(dependency),
                "activity {number}: unknown dependency {dependency}"
            );
        }
    }
}

#[test]
fn every_agent_has_the_same_skills() {
    let header = |path: &Path| {
        let text = read(path);
        let header = text.split("---\n").nth(1);
        header
            .unwrap_or_else(|| panic!("{}: missing header", path.display()))
            .to_string()
    };
    let names = |folder: &str| -> Vec<String> {
        entries(folder).iter().map(|path| file_name(path)).collect()
    };
    let skills = names(".agents/skills");
    assert_eq!(skills, names(".claude/skills"));
    let rules = read("AGENTS.md");
    for name in skills {
        let steps = Path::new(".agents/skills").join(&name).join("SKILL.md");
        let pointer = Path::new(".claude/skills").join(&name).join("SKILL.md");
        assert_eq!(header(&steps), header(&pointer), "{name}: headers differ");
        assert!(header(&steps).contains(&format!("name: {name}\ndescription: ")));
        assert!(
            read(&pointer).contains(&format!(".agents/skills/{name}/SKILL.md")),
            "{name}: the pointer does not name the steps"
        );
        assert!(
            rules.contains(&format!("`{name}`")),
            "{name}: not in AGENTS.md"
        );
    }
}

/// The modules of the compiler that each module uses, by the names after `crate::`.
fn module_uses() -> BTreeMap<String, BTreeSet<String>> {
    let mut uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for file in rust_files(Path::new("src")) {
        let module = module_of(&file);
        let text = read(&file);
        let used = text.split("crate::").skip(1).map(|rest| {
            let end = rest.find(|c: char| !c.is_alphanumeric() && c != '_');
            rest[..end.unwrap_or(rest.len())].to_string()
        });
        let others = used.filter(|name| !name.is_empty() && *name != module);
        uses.entry(module.clone()).or_default().extend(others);
    }
    uses
}

fn rust_files(folder: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for path in entries(folder) {
        if path.is_dir() {
            files.extend(rust_files(&path));
        } else {
            files.push(path);
        }
    }
    files
}

/// `src/check/ty.rs` belongs to `check`, and `src/lexer.rs` to `lexer`.
fn module_of(file: &Path) -> String {
    let first = file.components().nth(1).unwrap().as_os_str();
    first.to_string_lossy().trim_end_matches(".rs").to_string()
}

#[test]
fn modules_have_no_cycles() {
    let mut uses = module_uses();
    assert!(uses["parser"].contains("lexer"));
    // Takes away the modules that need nothing else, until none is left.
    while !uses.is_empty() {
        let free: Vec<String> = uses
            .iter()
            .filter(|(_, used)| used.iter().all(|name| !uses.contains_key(name)))
            .map(|(module, _)| module.clone())
            .collect();
        assert!(!free.is_empty(), "modules that need each other: {uses:?}");
        uses.retain(|module, _| !free.contains(module));
    }
}

/// The rules of the language do not depend on how the program is used, so only
/// the command touches files, the terminal and the system.
#[test]
fn only_the_command_touches_the_outside() {
    let outside = [
        "std::fs",
        "std::env",
        "std::net",
        "std::process",
        "println!",
    ];
    for file in rust_files(Path::new("src")) {
        if file == Path::new("src/main.rs") {
            continue;
        }
        let text = read(&file);
        for name in outside {
            assert!(!text.contains(name), "{}: uses {name}", file.display());
        }
    }
}
