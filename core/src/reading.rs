//! The one way in which the body of a fn is read for its instructions, whoever wants them. What it leaves behind is
//! there at the end or, if it has an error, not at all.
use super::*;

/// As what the body of a fn is read. The same text has other instructions in each.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BodyForm {
    /// As it is checked, once. What it finds behind opaque types is so for all.
    Checked,
    /// The same once more, for whoever needs what that reading made and an image doesn't have.
    Again,
    /// For arguments that have no size: pointers to them have two words, see `Fx::wide`.
    Wide,
    /// Not the body of a trait's fn but one that calls it through the vtable, for whoever needs its address.
    Thunk,
    /// For constants that call it; `wide` as above.
    Constant { wide: bool },
}

impl Fx<'_> {
    /// Reads the body of fn `f`. Its instructions are in `self.b`, for whoever makes code of them at once.
    pub fn read_fn(&mut self, f: FnId, form: BodyForm) {
        self.wide = matches!(form, BodyForm::Wide | BodyForm::Thunk | BodyForm::Constant { wide: true });
        self.thunk = form == BodyForm::Thunk;
        self.cread = matches!(form, BodyForm::Constant { .. });
        self.begin_core(f, form);
        self.func(f);
        self.end_core(f);
        (self.wide, self.thunk, self.cread) = (false, false, false);
        if form == BodyForm::Checked {
            self.publish();
        }
    }
    /// The same, for whoever keeps them.
    pub fn kept_fn(&mut self, f: FnId, form: BodyForm) -> &'static crate::ir::Kept {
        self.read_fn(f, form);
        let g = self.g;
        self.b.keep(g)
    }
}
