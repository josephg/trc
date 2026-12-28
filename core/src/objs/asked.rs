//! What static libraries ask for of the program.
use super::file::*;
use crate::glob::G;
use std::collections::HashMap;

/// What the static libraries ask for of what is in the program: only that has to be there of other crates.
pub struct Asked {
    /// All that is in these libraries, for `Objects::load` as well.
    pub files: Vec<File>,
    has: HashMap<Name, usize>,
    taken: Vec<bool>,
    pub names: std::collections::HashSet<Name>,
}
impl Asked {
    pub fn new(g: &G, l: &[String]) -> Asked {
        let files = read(g, l);
        let has = who_defines(&files);
        let taken = vec![false; files.len()];
        Asked { files, has, taken, names: Default::default() }
    }
    /// The program imports `n`.
    pub fn add(&mut self, g: &G, n: &str) {
        if crate::elf::of_system(g, n) {
            return;
        }
        let mut todo: Vec<usize> = self.has.get(n).copied().into_iter().collect();
        while let Some(i) = todo.pop() {
            if std::mem::replace(&mut self.taken[i], true) {
                continue;
            }
            for s in &self.files[i].syms {
                if let (true, Def::None { weak }) = (s.global, &s.def) {
                    self.names.insert(s.name);
                    if !weak {
                        todo.extend(self.has.get(s.name));
                    }
                }
            }
        }
    }
}

/// The file that defines each name, the first one if there are several.
pub(super) fn who_defines(files: &[File]) -> HashMap<Name, usize> {
    let mut has = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        for name in f.defined() {
            has.entry(name).or_insert(i);
        }
    }
    has
}
