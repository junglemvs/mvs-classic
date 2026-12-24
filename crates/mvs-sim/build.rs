//! Collects the code's own name literals: every `name!("...")` in `src/` becomes an entry of `CODE`, interned first
//! into each match's `Names`, so a literal's `Name` is known at compile time (`names::code_id`).

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

const OPEN: &str = "name!(";

fn scan(dir: &Path, out: &mut BTreeSet<String>) {
    let mut entries: Vec<_> =
        std::fs::read_dir(dir).expect("src is readable").map(|e| e.expect("a dir entry").path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            scan(&p, out);
        } else if p.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&p).expect("a source file is readable");
            let mut rest = text.as_str();
            // rustfmt may put the literal on a line of its own: whitespace around it is allowed.
            while let Some(i) = rest.find(OPEN) {
                rest = rest[i + OPEN.len()..].trim_start();
                let Some(after) = rest.strip_prefix('"') else { continue };
                let end = after.find('"').unwrap_or_else(|| panic!("an unclosed name! literal in {}", p.display()));
                let lit = &after[..end];
                assert!(!lit.contains('\\'), "a name! literal holds no escape: {lit:?} in {}", p.display());
                rest = after[end + 1..].trim_start();
                assert!(rest.starts_with(')'), "name! takes one string literal: {lit:?} in {}", p.display());
                out.insert(lit.to_owned());
            }
        }
    }
}

fn main() {
    let src = Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets the manifest dir")).join("src");
    println!("cargo:rerun-if-changed={}", src.display());
    let mut lits = BTreeSet::new();
    scan(&src, &mut lits);
    lits.remove("");
    // The official game's literals keep the places they have there (a Name's number is in the state hash, so a
    // peer on the official build must read the same numbers); this build's own literals follow in EXTRA, numbered
    // from a high base, so they never move an official one or the names the data brings in. An own literal must be a
    // string the base game's data does not hold (the official build numbers those by their place in the table): code
    // that needs one of the data's strings compares it as text (`Names::str`) or looks it up (`Names::get`).
    let official = std::fs::read_to_string(
        Path::new(&std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir")).join("official_names.txt"),
    )
    .expect("official_names.txt is readable");
    let official: Vec<&str> = official.lines().filter(|l| !l.is_empty()).collect();
    println!("cargo:rerun-if-changed=official_names.txt");
    let mut code = String::from(
        "/// The official game's name literals, in its order; interned after `\"\"`, so entry `i` is `Name(i + 1)`.\n",
    );
    code.push_str("pub(crate) const CODE: &[&str] = &[\n");
    for l in &official {
        writeln!(code, "    {l:?},").expect("a String takes writes");
    }
    code.push_str("];\n");
    code.push_str("/// This build's own literals (not in the official game's), `Name(EXTRA_BASE + i)`.\n");
    code.push_str("pub(crate) const EXTRA: &[&str] = &[\n");
    for l in lits.iter().filter(|l| !official.contains(&l.as_str())) {
        writeln!(code, "    {l:?},").expect("a String takes writes");
    }
    code.push_str("];\n");
    let out = Path::new(&std::env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("code_names.rs");
    std::fs::write(out, code).expect("OUT_DIR is writable");
}
