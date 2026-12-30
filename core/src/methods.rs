//! Which method a name behind a dot is. What is then called is for call.rs.
use super::*;


impl G {
    /// The trait of the impl in whose fn `module` is, or a block with its items.
    #[cold]
    pub fn trait_of_impl_around(&self, module: ModId) -> Option<TraitId> {
        let mut m = module;
        while m != ModId::TOP {
            if !self.modules[m].block {
                m = self.modules[m].parent;
                continue;
            }
            let around = &self.fns[self.fn_around_block(m)?];
            if around.home.is_impl() {
                return Some(self.timpls[around.home.expect_impl()].tr);
            }
            if !around.home.is_own() || around.self_ty != Ty::NONE {
                return None;
            }
            m = around.module;
        }
        None
    }
}
