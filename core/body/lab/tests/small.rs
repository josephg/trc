//! The bodies of `small/`, a `core` in miniature, against what rustc has said of them. These need no other machine;
//! `judge.py` does the same for real crates, on leaf.

use std::{fs, path::PathBuf, process::Command};

const CRATE: &str = "core@0.0.0";

/// Puts the files of `small/facts.txt` where the reader looks for them.
fn unpacked(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    fs::create_dir_all(&folder).expect("a folder for the test");
    let facts = include_str!("../small/facts.txt");
    for file in facts.split("==== ").skip(1) {
        let (name, text) = file.split_once('\n').expect("a name in a line of its own");
        fs::write(folder.join(name), text).expect("the file is written");
    }
    folder
}

fn said(test: &str, command: &[&str]) -> String {
    said_of(unpacked(test), command)
}
fn said_of(folder: PathBuf, command: &[&str]) -> String {
    let done = Command::new(env!("CARGO_BIN_EXE_derust-body-lab"))
        .arg(folder)
        .arg(CRATE)
        .args(command)
        .output()
        .expect("the reader runs");
    let said = String::from_utf8(done.stdout).expect("text");
    assert!(done.status.success(), "{said}{}", String::from_utf8_lossy(&done.stderr));
    said
}

/// How many bodies are right, and how many there are.
fn right(said: &str) -> (u32, u32) {
    let line = said.lines().find(|l| l.contains(" right (")).expect("a line with the totals");
    let words: Vec<&str> = line.split(' ').collect();
    (words[1].parse().expect("a number"), words[3].parse().expect("a number"))
}

#[test]
fn all_bodies_are_as_rustc_says() {
    let said = said("check", &["check", "--show", "1000"]);
    let (right, all) = right(&said);
    assert!(all > 200, "only {all} bodies were compared");
    // The files give all names of a body in one scope, so here an item in a block can't hide a variable around it. In
    // the compiler it does: tests/run_bugs/item_in_block_hides_variable.rs.
    let hides = "core::programs::missing::item_hides_variable";
    let is_known = said.lines().filter(|l| *l == hides).count() == 1;
    assert_eq!((right + 1, is_known), (all, true), "{said}");
}

#[test]
fn a_wrong_fact_is_found() {
    let (missed, all) = right(&said("spoil", &["spoil"]));
    // Some facts are left out of the comparison on purpose.
    assert!(missed * 20 < all, "{missed} of {all} changed facts were not found");
}

/// `forms.txt` has forms that rustc takes; `ui.sh` does the same for the functions of rustc's tests, on leaf.
#[test]
fn no_form_of_rust_is_called_wrong() {
    let forms = concat!(env!("CARGO_MANIFEST_DIR"), "/small/forms.txt");
    said("read", &["read", "650", forms]);
}

/// What `forever.rs` says of each function there, by the code of it: a reference to a constant or a borrowed temporary.
#[test]
fn what_lives_for_ever_is_a_constant() {
    let said = said("forever", &["code", "--only", "forever::"]);
    let mut lines = said.lines();
    let mut counts = [0; 3];
    while let Some(line) = lines.next().filter(|line| !line.starts_with("in all")) {
        let name = line.split(' ').next_back().unwrap_or_default();
        let Some((_, name)) = name.split_once("forever::") else {
            continue;
        };
        let code = lines.next().expect("the code of it");
        let borrows = code.contains("op: Borrow");
        let (kind, right) = match name.split_once("::") {
            // The whole is a constant, and its part is looked for when the program runs.
            Some(("yes", name)) if name.starts_with("field_of_") || name.starts_with("part_") => {
                (0, code.contains(", Ref(") && code.contains("Deref, "))
            }
            Some(("yes", _)) => (0, code.contains(", Ref(") && !borrows),
            Some(("no", _)) => (1, borrows),
            // The compiler works out the numbers in these; here nobody does, so the most of them are borrowed.
            Some(("by_value", name)) => (2, name == "pointer_cast" || borrows),
            _ => continue,
        };
        assert!(right, "{name}: {code}");
        counts[kind] += 1;
    }
    assert_eq!(counts, [43, 14, 5], "functions of `yes`, `no` and `by_value`");
}

/// `order.txt` is what rustc's programs do, so it says what is right. The instructions that `judge.py` accepts only
/// show that nothing changes by accident.
#[test]
fn values_are_dropped_as_by_rustc() {
    let said = said("order", &["order", concat!(env!("CARGO_MANIFEST_DIR"), "/small/order.txt")]);
    let end = said.lines().last().unwrap_or_default();
    // More programs change this line.
    assert_eq!(end, "64 of 64 programs as rustc's, 0 not known; 546 runs, 22 flags", "{said}");
}

/// Both ways give the same code, and with notes there are some.
#[test]
fn notes_change_nothing() {
    said("notes", &["notes"]);
}

/// What a borrow checker reads of some programs, against what was worked out for them by hand, and is known to lead to
/// rustc's verdicts.
#[test]
fn a_borrow_checker_is_told_what_it_needs() {
    let folder = env!("CARGO_MANIFEST_DIR");
    let (theirs, ours) = (format!("{folder}/../../../solve/src/tests/told.txt"), format!("{folder}/small/told.txt"));
    said("lines", &["lines", &format!("{folder}/small/refused.rs"), &theirs, &ours]);
}

/// Types of `let` and `as` come with the lifetimes that rustc has read in them.
#[test]
fn types_are_told_as_they_are_written() {
    said("written", &["written", "8"]);
}

/// Errors stand in the lines where rustc has them, and what it takes is taken.
#[test]
fn verdicts_are_those_of_rustc() {
    let functions = concat!(env!("CARGO_MANIFEST_DIR"), "/small/verdicts.rs");
    said("verdicts", &["verdicts", functions]);
}
/// The same of moves, and of what may be changed.
#[test]
fn borrows_are_those_of_rustc() {
    let functions = concat!(env!("CARGO_MANIFEST_DIR"), "/small/borrows.rs");
    said("verdicts", &["verdicts", functions]);
}

#[test]
fn drops_grow_in_line_with_the_function() {
    said("grow", &["grow"]);
}

/// Of the item with this path: `Cut<T>(*const T)` becomes `Cut<T>(T)`, in what rustc has said of valid types.
fn without_pointer(facts: &str, path: &str) -> String {
    let word = |line: &str, n: usize| line.split(' ').nth(n).unwrap_or_default().to_string();
    let last = |line: &str| line.rsplit(' ').next().unwrap_or_default().to_string();
    let find = |starts: &str, ends: &str| facts.lines().find(|l| l.starts_with(starts) && l.ends_with(ends));
    let item = word(find("D ", path).expect("the item"), 1);
    let param = word(find("T ", " PT 0").expect("the type `T`"), 1);
    let rows = [format!("adtx {item} "), format!("adt {item} ")];
    let pointer = last(find(&rows[0], "").expect("its row"));
    let mut changed = 0;
    let mut new = String::new();
    for line in facts.lines() {
        let is_row = rows.iter().any(|row| line.starts_with(row));
        for (n, word) in line.split(' ').enumerate() {
            let is_type = is_row && n > 1 && word == pointer;
            changed += u32::from(is_type);
            new.push_str(if n > 0 { " " } else { "" });
            new.push_str(if is_type { &param } else { word })
        }
        new.push('\n')
    }
    // In the row for bodies; as the last field and as one of all in that for the solver.
    assert_eq!(changed, 3, "the rows of {path} look otherwise than they did");
    new
}

/// rustc refuses a type that has itself in it where it is declared, and goes on. The reader must not go on for ever.
#[test]
fn types_within_themselves_come_to_an_end() {
    let folder = unpacked("ends");
    let file = folder.join(format!("{CRATE}+own.world"));
    let facts = fs::read_to_string(&file).expect("the file was written");
    fs::write(&file, without_pointer(&facts, "core::names::Cut")).expect("the file is written");
    let functions = concat!(env!("CARGO_MANIFEST_DIR"), "/small/within.rs");
    said_of(folder, &["ends", "10", functions]);
}
