//! The bodies of fns and of constants, from the parameters to the end.
use super::*;

impl<'g> Fx<'g> {
    /// Enters the scope of a const, with the cursor after its name.
    pub fn enter_const(&mut self, c: &Konst) {
        self.reset();
        self.inbody = true;
        // As for fns of an image: the same code whatever the program has.
        if crate::pre::Reading::of().is_some() {
            self.drops_on();
        }
        (self.p, self.module, self.self_ty, self.inner) = (c.tok, c.module, c.self_ty, true);
        if c.np == 0 && c.home.is_own() {
            return;
        }
        let of_trait = c.home.as_trait();
        self.gener = true;
        if c.np != 0 {
            self.enter_params(c.module, of_trait, [c.igt, 0]);
        }
        self.scope_item(c.home);
        if let Some(tr) = of_trait {
            let args = self.g.on_self(t::PARAM0, &params(self.g.traits[tr].np)[1..]);
            self.env.push(Bound { tr: tr.into(), args });
        }
        let g = self.g;
        self.env.extend(g.bounds.slice(c.b0, c.nb as usize));
    }
    /// What item belongs to: `Func::home`.
    pub(super) fn scope_item(&mut self, of: HomeBits) {
        self.used = true;
        match of.get() {
            Home::Own => {}
            Home::Trait(tr) => self.trown = Some(tr),
            Home::Impl(im) => {
                let im = &self.g.timpls[im];
                (self.own, self.owna) = (Some(im.tr), im.args);
            }
        }
    }
    /// The bounds in an impl's header, and its trait if known.
    pub fn enter_impl(&mut self, im: &Impl, tr: Option<TraitId>, args: Ty) {
        self.used = true;
        (self.own, self.owna, self.pl, self.wh) = (tr, args, im.gt, self.g.find_where(im.for_tok.max(im.ty_tok)));
    }
    /// Enters the scope of a const, with the cursor after its name.
    /// Forgets the code that blocks in a constant's type left: local 0 is to be its value.
    pub fn no_code(&mut self) {
        if !self.b.locals.is_empty() || !self.b.insts.is_empty() {
            self.b.clear();
            self.marks.clear();
            if self.dr {
                self.reset_drops();
            }
        }
    }
    /// The library is made without checks for overflow, as that which comes with rustc, whatever the program is made
    /// with. Those of its fns and closures that have `#[rustc_inherit_overflow_checks]`, such as `pow` and `+` as a
    /// method, do as the program does. Is it missing before the item whose name is before `q`?
    #[cold]
    pub(crate) fn unmarked(&self, q: u32) -> bool {
        let Some(n) = self.g.syms.find("rustc_inherit_overflow_checks") else {
            return true;
        };
        let mut q = q - 1;
        loop {
            q -= 1;
            match self.g.tok(q).kind() {
                k::SEMI | k::LC | k::RC => return true,
                k::IDENT if self.g.tok(q).payload() == n => return false,
                _ => {}
            }
        }
    }
    /// Behind a literal, with its sign, or a path.
    fn end_of_operand(&self) -> u32 {
        let g = self.g;
        let mut q = self.p + (self.t().kind() == k::MINUS) as u32;
        if g.tok(q) == k::PATH {
            q += 1;
        } else if g.tok(q) == k::LT {
            q = g.skip_angles(q) - 1;
        }
        q += 1;
        while g.tok(q) == k::PATH {
            q = if g.tok(q + 1) == k::LT {
                g.skip_angles(q + 1)
            } else {
                q + 2
            };
        }
        q
    }
    /// Compiles the constant at the cursor, or if `is_operand` only the operand there, so that its value, of type `ty`,
    /// lands in local 0. The cursor is behind it then. The value, if that is a known number.
    pub fn const_init(&mut self, ty: Ty, is_operand: bool) -> Option<i64> {
        let g = self.g;
        let end = match g.tok(self.p).kind() {
            _ if !is_operand || std::mem::take(&mut self.whole) => g.skip_expr(self.p),
            k::LC | k::NTO => g.behind_tree(self.p),
            _ => self.end_of_operand(),
        };
        self.newlocal(ty, MEM);
        let value = self.text_of_const(self.p..end, ty);
        self.p = end;
        value
    }
}
