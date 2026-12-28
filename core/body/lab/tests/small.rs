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
    let done = Command::new(env!("CARGO_BIN_EXE_derust-body-lab"))
        .arg(unpacked(test))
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
    assert_eq!(right, all, "{said}");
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
