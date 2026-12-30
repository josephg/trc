//! Which crate a token belongs to, and what holds in there: its edition and its limits.
use crate::{glob::*, load::X0, mac::*};
use std::sync::atomic::Ordering::*;

impl G {
    /// The edition of the crate where the token at `q` was written.
    pub fn edition_of(&self, q: u32) -> &str {
        if let Some(y) = crate::pm::edition(self, q) {
            return y;
        }
        let q = self.written(q);
        if q >= X0 - PTOKS as u32 {
            return self.edition(q);
        }
        let y = &self.crate_at(q).edition;
        // The runtime module is as it is, whatever the program says.
        if &y[..] >= "2024" && self.cut(q).is_some_and(|c| c.file.rank.load(Relaxed) == crate::load::RUNTIME) {
            return "2021";
        }
        y
    }
    /// Is token `q` of this crate, not of a library?
    pub fn own(&self, q: u32) -> bool {
        self.mine(q) && crate::image::away().is_none()
    }
    /// Is it in the text of this crate, or made while this one is compiled, if only for a body of a library?
    pub fn mine(&self, q: u32) -> bool {
        // What the library has in its image is of window 0, too.
        if self.in_project() && crate::shared::crate_of_piece(q) != self.win.no {
            return false;
        }
        self.win.no != 0 || q >= if q >= X0 { self.base.xtok } else { self.base.tok }
    }
    /// The recursion limit of the crate whose code this thread compiles.
    pub fn limit(&self) -> u32 {
        let own = self.mac.limit.load(Relaxed);
        match crate::image::away() {
            None => own,
            Some(m) => self.crates.iter().find(|c| c.root == m).map_or(own, |c| c.limit),
        }
    }
    /// How deep requirements and constants may be nested.
    pub fn deep(&self) -> u32 {
        self.limits().clamp(128, 2000)
    }
    /// For what may be of this crate or of that: the larger one.
    pub fn limits(&self) -> u32 {
        self.limit().max(self.mac.limit.load(Relaxed))
    }
    /// For chains of instances, which may begin in a library that raises its limit: the largest one of all crates.
    #[cold]
    pub fn limits_all(&self) -> u32 {
        self.crates.iter().map(|c| c.limit).fold(self.mac.limit.load(Relaxed), u32::max)
    }
    /// `module_path!()`: a name that is a keyword is written `r#type`.
    pub fn module_path(&self, m: ModId) -> String {
        let m = self.real(m);
        let x = &self.modules[m];
        if x.parent != ModId::TOP {
            return format!("{}::{}", self.module_path(x.parent), self.raw(x.name));
        }
        self.crates
            .iter()
            .find(|c| c.root == m)
            .map_or(String::new(), |c| c.name.clone())
    }
}
