//! What the crate of a body knows of the impls in a program. The body of a generic fn is read again for its instances,
//! also in a program that has many more crates than the one the fn is of. Where that crate has one answer, as in
//! `array.as_ref().len()`, the program may have several: some crate that the first never heard of has an `impl
//! AsRef<Its> for [u8]`. rustc chose when it compiled the crate, with the impls that it could see. So where a type
//! stays unknown, those that it could not see are left out here.
use super::*;

impl<'g> Fx<'g> {
    /// `learn`, after no bound by itself told `t`: maybe one does once all that an impl asks for is taken together.
    #[cold]
    #[inline(never)]
    pub(super) fn learn_more(&mut self, t: Ty) -> bool {
        while self.is_var(t) {
            if !self.settle_impls() && !self.settle_nearby() {
                return false;
            }
            self.poll(true);
        }
        true
    }
    /// Finds a waiting bound for which the crate of this body sees only one impl, and gives it the types of that. Was
    /// there one?
    #[cold]
    pub(super) fn settle_nearby(&mut self) -> bool {
        let g = self.g;
        let root = g.crate_of(self.module);
        // The crate being compiled sees all of them.
        if root == g.root.peek() {
            return false;
        }
        let mut seen = None;
        for i in 0..self.pending.len() {
            let Ob { tr, args, tk, .. } = self.pending[i];
            // What the fn itself asks for goes before any impl.
            if !tr.is_trait() || self.env.iter().any(|b| b.tr == tr && self.same(b.args, args) != Answer::No) {
                continue;
            }
            let me = self.trself(tr.expect_trait(), args);
            if self.is_var(me) || self.open_number(me) {
                continue;
            }
            let mut fit = self.fitting(tr.expect_trait(), args, Some(tk));
            if fit.len() < 2 {
                continue;
            }
            let seen = seen.get_or_insert_with(|| g.crates_seen_by(root));
            fit.retain(|im| {
                let of = g.crate_at(im.tok).root;
                g.in_lib(of) || seen.contains(&of)
            });
            if let [im] = fit[..] {
                if self.told_by_only(&im, args) {
                    return true;
                }
            }
        }
        false
    }
    /// Does the crate of this body see one of these impls?
    #[cold]
    pub(super) fn sees_any(&self, impls: &[TImpl]) -> bool {
        let g = self.g;
        let root = g.crate_of(self.module);
        if root == g.root.peek() {
            return true;
        }
        let seen = g.crates_seen_by(root);
        impls.iter().any(|im| {
            let of = g.crate_at(im.tok).root;
            g.in_lib(of) || seen.contains(&of)
        })
    }
}
impl G {
    /// The roots of the crate with this one and of all that it uses, also through others. The library is left out.
    fn crates_seen_by(&self, root: ModId) -> Vec<ModId> {
        let mut seen = vec![root];
        let mut next = 0;
        while let Some(&r) = seen.get(next) {
            next += 1;
            let Some(c) = self.crates.iter().find(|c| c.root == r) else {
                continue;
            };
            for (_, id) in &c.externs {
                if let Some(x) = self.crates.iter().find(|x| x.id == *id) {
                    if !seen.contains(&x.root) {
                        seen.push(x.root);
                    }
                }
            }
        }
        seen
    }
}
