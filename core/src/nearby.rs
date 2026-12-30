//! What the crate of a body knows of the impls in a program. The body of a generic fn is read again for its instances,
//! also in a program that has many more crates than the one the fn is of. Where that crate has one answer, as in
//! `array.as_ref().len()`, the program may have several: some crate that the first never heard of has an `impl
//! AsRef<Its> for [u8]`. rustc chose when it compiled the crate, with the impls that it could see. So where a type
//! stays unknown, those that it could not see are left out here.
use super::*;

impl<'g> Fx<'g> {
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
