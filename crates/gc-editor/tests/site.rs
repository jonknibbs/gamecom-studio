//! The user docs (`site/`, an mdBook) checked without mdBook: SUMMARY.md and the pages agree,
//! every relative link, image and #anchor resolves, no image is unused, and the events page
//! names every event the editor offers.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

fn src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/src")
}

/// Every file under `dir` with extension `ext`, relative to `src()`, with `/` separators.
fn files(dir: &Path, ext: &str, out: &mut BTreeSet<String>) {
    for e in fs::read_dir(dir).unwrap() {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, ext, out);
        } else if p.extension().is_some_and(|x| x == ext) {
            out.insert(p.strip_prefix(src()).unwrap().to_string_lossy().replace('\\', "/"));
        }
    }
}

fn pages() -> BTreeSet<String> {
    let mut s = BTreeSet::new();
    files(&src(), "md", &mut s);
    s.remove("SUMMARY.md");
    s
}

/// The targets of `[text](target)` and `![alt](target)`, outside code.
fn links(md: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut fenced = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            continue;
        }
        // Drop inline code spans.
        let mut text = String::new();
        for (i, part) in line.split('`').enumerate() {
            if i % 2 == 0 {
                text.push_str(part);
            }
        }
        let mut rest = text.as_str();
        while let Some(i) = rest.find("](") {
            let after = &rest[i + 2..];
            let end = after.find(')').expect("a link without its )");
            out.push(after[..end].to_owned());
            rest = &after[end..];
        }
    }
    out
}

/// mdBook's heading ids: lower case, spaces to `-`, only letters, digits, `-` and `_` kept.
fn anchor(heading: &str) -> String {
    heading
        .trim()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            c if c.is_alphanumeric() || c == '-' || c == '_' => Some(c.to_ascii_lowercase()),
            _ => None,
        })
        .collect()
}

fn anchors(md: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut fenced = false;
    for line in md.lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        } else if !fenced && line.starts_with('#') {
            out.insert(anchor(line.trim_start_matches('#')));
        }
    }
    out
}

fn summary_entries() -> Vec<String> {
    let s = fs::read_to_string(src().join("SUMMARY.md")).unwrap();
    links(&s)
}

#[test]
fn every_page_is_in_the_summary_and_every_entry_has_a_page() {
    let entries = summary_entries();
    let listed: BTreeSet<String> = entries.iter().cloned().collect();
    assert_eq!(listed.len(), entries.len(), "a page is listed twice in SUMMARY.md");
    for e in &entries {
        assert!(src().join(e).is_file(), "SUMMARY.md lists {e}, which doesn't exist");
    }
    for p in pages() {
        assert!(listed.contains(&p), "{p} isn't in SUMMARY.md, so mdBook leaves it out");
    }
}

#[test]
fn links_images_and_anchors_resolve_and_every_image_is_used() {
    let all: HashMap<String, String> = pages().into_iter().map(|p| (p.clone(), fs::read_to_string(src().join(&p)).unwrap())).collect();
    let mut used = BTreeSet::new();
    for (page, md) in &all {
        let page_dir = Path::new(page).parent().unwrap();
        for target in links(md) {
            if target.starts_with("http://") || target.starts_with("https://") {
                continue;
            }
            let (path, frag) = match target.split_once('#') {
                Some((p, f)) => (p, Some(f)),
                None => (target.as_str(), None),
            };
            assert!(!path.starts_with('/'), "{page}: {target} is absolute; links must be relative to work on any host");
            // Resolve against the page's folder, folding `..`.
            let mut parts: Vec<String> = Vec::new();
            let joined = if path.is_empty() { PathBuf::from(page) } else { page_dir.join(path) };
            for c in joined.components() {
                match c.as_os_str().to_str().unwrap() {
                    ".." => {
                        assert!(parts.pop().is_some(), "{page}: {target} leaves the book; repository files can't be linked");
                    }
                    "." => {}
                    s => parts.push(s.to_owned()),
                }
            }
            let rel = parts.join("/");
            assert!(src().join(&rel).is_file(), "{page}: {target} doesn't exist");
            if rel.starts_with("images/") {
                used.insert(rel.clone());
            }
            if let Some(f) = frag {
                let md = all.get(&rel).unwrap_or_else(|| panic!("{page}: {target}: an anchor on a page that isn't in the book"));
                assert!(anchors(md).contains(f), "{page}: {target}: {rel} has no heading with id #{f} (it has {:?})", anchors(md));
            }
        }
    }
    let mut images = BTreeSet::new();
    files(&src().join("images"), "png", &mut images);
    for i in images {
        assert!(used.contains(&i), "{i} isn't used by any page");
    }
}

#[test]
fn the_events_page_names_every_event() {
    let md = fs::read_to_string(src().join("guide/events.md")).unwrap().replace("\r\n", "\n");
    for k in gc_editor::events::KINDS {
        assert!(md.contains(&format!("| {} |", k.label)), "guide/events.md has no row for \"{}\"", k.label);
    }
    for g in gc_editor::events::GROUPS {
        assert!(md.contains(&format!("## {g}\n")), "guide/events.md has no section for the {g} group");
    }
}

/// The editor page's Keys table has every command of `keys::TABLE`, with every one of its keys.
#[test]
fn the_editor_page_lists_every_shortcut() {
    let md = fs::read_to_string(src().join("guide/editor.md")).unwrap();
    for b in gc_editor::keys::TABLE {
        let keys: Vec<String> = b.keys.iter().map(gc_editor::keys::text).collect();
        let row = format!("| {} |", keys.join(" or "));
        assert!(md.contains(&row), "guide/editor.md has no row \"{row}\" ({})", b.name);
    }
}

#[test]
fn anchors_are_made_as_mdbook_makes_them() {
    assert_eq!(anchor(" Do I need the Game.com's BIOS?"), "do-i-need-the-gamecoms-bios");
    assert_eq!(anchor(" Platformers and shoot-'em-ups"), "platformers-and-shoot-em-ups");
}
