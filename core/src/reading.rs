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
    /// For these arguments, of which some have no size: pointers to them have two words, see `Fx::made_for`.
    Wide(Ty),
    /// Not the body of a trait's fn but one that calls it through the vtable, for whoever needs its address.
    Thunk(Ty),
    /// For constants that call it, maybe with arguments as above.
    Constant(Option<Ty>),
}

impl Fx<'_> {
    /// Reads the body of fn `f`. Its instructions are in `self.b`, for whoever makes code of them at once.
    pub fn read_fn(&mut self, f: FnId, form: BodyForm) {
        self.made_for = match form {
            BodyForm::Wide(args) | BodyForm::Thunk(args) => Some(args),
            BodyForm::Constant(args) => args,
            BodyForm::Checked | BodyForm::Again => None,
        };
        self.thunk = matches!(form, BodyForm::Thunk(_));
        self.cread = matches!(form, BodyForm::Constant(_));
        let done = guard(|| self.func(f));
        // Also after an error: the next body is not for these arguments.
        (self.made_for, self.thunk, self.cread) = (None, false, false);
        done.unwrap_or_else(|error| error.raise());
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
