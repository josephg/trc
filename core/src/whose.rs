//! Which crate a token belongs to, and what holds in there: its edition and its limits.
use crate::{glob::*, lex::*, load::X0, mac::*};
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
    /// The edition by which the path at `q` is read as a type. rustc takes the one of the first token, which for a
    /// `$x:path` is the `$x` of the macro: `Option<&$x>` in a macro of 2018 may be given a trait without a `dyn`.
    #[cold]
    pub fn edition_of_type(&self, q: u32) -> &str {
        match self.path_variable(q) {
            Some(rules) => self.edition_of(rules),
            None => self.edition_of(q),
        }
    }
    /// The rules of the macro that put its variable of kind `path` at `q`.
    fn path_variable(&self, q: u32) -> Option<u32> {
        if q < X0 || self.ctx(q).is_some() {
            return None;
        }
        let head = self.head_of(q)?;
        let open = self.body_of(head).open;
        if open == 0 || q <= head.0 + 2 {
            return None;
        }
        // The variable is where the rule goes on behind the token in front; a bracket is not found by itself.
        let mut dollar = self.in_body(q - 1, head)? + 1;
        while opens(self.tok(dollar)) {
            dollar += 1;
        }
        if self.tok(dollar) != odd::DOLLAR {
            return None;
        }
        let name = self.tok(dollar + 1);
        let is_path = |p: u32| {
            self.tok(p) == odd::DOLLAR
                && self.tok(p + 1) == name
                && self.tok(p + 2) == k::COLON
                && self.name(self.tok(p + 3).payload()) == "path"
        };
        (open..dollar).any(is_path).then_some(open)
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
