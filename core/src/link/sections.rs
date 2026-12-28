//! Sections whose bounds the program asks for.
use crate::{glob::*, keys::ConstId};

/// A section whose bounds the program asks for, and the statics in it.
pub struct Section {
    name: String,
    pub(super) bounds: Vec<Bound>,
    pub members: Vec<ConstId>,
}

/// An object that stands for the start or the end of a section.
pub(super) struct Bound {
    pub object: usize,
    pub is_end: bool,
}

impl Section {
    /// The objects of its statics. 0 is none.
    pub(super) fn objects(&self, g: &G) -> Vec<usize> {
        self.members
            .iter()
            .map(|c| g.consts[*c].obj.peek() as usize)
            .filter(|o| *o != 0)
            .collect()
    }
}

/// Of a program: as `linkme` uses it, statics of several crates are one slice.
pub fn sections(g: &G) -> Vec<Section> {
    use crate::linknames::{bound, section_name, BOUND, FIRST, SECTION};
    let firsts = g.firsts.lock().unwrap();
    let mut sections: Vec<Section> = vec![];
    for &(c, _) in firsts.iter().filter(|x| x.1 == BOUND) {
        let k = &g.consts[c];
        let (name, is_end) = bound(g, g.link_name_of(k)).unwrap();
        let i = sections.iter().position(|s| s.name == name).unwrap_or_else(|| {
            sections.push(Section { name, bounds: vec![], members: vec![] });
            sections.len() - 1
        });
        sections[i].bounds.push(Bound { object: k.obj.peek() as usize, is_end });
    }
    // Nobody asks: then it does not matter which static is where.
    if sections.is_empty() {
        return sections;
    }
    for &(c, v) in firsts.iter().filter(|x| x.1 < FIRST && x.1 & SECTION != 0) {
        let name = section_name(g, v & !SECTION);
        if let Some(s) = sections.iter_mut().find(|s| s.name == name) {
            s.members.push(c);
        }
    }
    sections.sort_by(|a, b| a.name.cmp(&b.name));
    // As a linker has them, see `Fx::before_main`.
    for s in &mut sections {
        s.members
            .sort_by_key(|&c| (std::cmp::Reverse(g.crate_of(g.consts[c].module)), c));
    }
    sections
}
