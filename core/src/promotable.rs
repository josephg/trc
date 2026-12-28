//! Which operands are constant: reads ahead over tokens, without code, to find out what `&` may lend out for good, see
//! `Fx::promoted`. For those that are not numbers an operator is a call, so the types matter, too, as far as they show.
use super::*;

/// A constant operand.
#[derive(Clone, Copy)]
struct Ahead {
    /// The token behind it.
    end: u32,
    /// None if it is not known.
    ty: Option<Ty>,
}
impl Ahead {
    fn new(end: u32, ty: Ty) -> Ahead {
        Ahead { end, ty: known(ty) }
    }
    fn untyped(end: u32) -> Ahead {
        Ahead { end, ty: None }
    }
    /// Is it a number, a `bool` or a `char`?
    fn is_number(&self) -> bool {
        self.ty.is_some_and(|ty| (t::BOOL..t::STR).contains(&ty) || is_float(ty))
    }
}
/// Within other types `!` stands for one that is not known: there is no constant of that type.
fn known(ty: Ty) -> Option<Ty> {
    Some(ty).filter(|ty| *ty != t::NEVER)
}
fn within(ty: Option<Ty>) -> Ty {
    ty.unwrap_or(t::NEVER)
}
/// `+`, `==` and the like.
fn is_binary(t: u32) -> bool {
    is_comparison(t)
        || matches!(
            t.kind(),
            k::PLUS | k::MINUS | k::STAR | k::SLASH | k::PCT | k::AND | k::OR | k::XOR | k::SHL | k::SHR
        )
}
fn is_comparison(t: u32) -> bool {
    matches!(t.kind(), k::EQEQ | k::NE | k::LT | k::GT | k::LE | k::GE)
}

impl Fx<'_> {
    /// May the operand of `&` at the cursor be promoted?
    #[inline]
    pub(super) fn promotable(&mut self) -> bool {
        match self.t().kind() {
            k::IDENT | k::KW
                if self.scope.get(self.t().payload() as usize).is_some_and(|v| *v != 0) && self.peek(1) != k::PATH =>
            {
                false
            }
            // `&*x` is `x` again, a place and no value: only a pointer to that can be promoted.
            k::STAR | k::LP | k::NTO if self.lends_on() => false,
            k::INT..=k::BSTR
            | k::MACID
            | k::STAR
            | k::LP
            | k::LB
            | k::LC
            | k::MINUS
            | k::BANG
            | k::AND
            | k::ANDAND
            | k::IDENT
            | k::KW
            | k::LT
            | k::SHL
            | k::PATH
            | k::NTO => {
                self.unsure = false;
                self.ahead(|s, p| s.prom_unary(p)).is_some()
            }
            _ => false,
        }
    }
    /// The end of the constant primary at the cursor, for `held_prim`.
    pub(super) fn end_of_primary(&mut self) -> Option<u32> {
        self.unsure = false;
        self.ahead(|s, p| s.prom_primary(p))
    }
    /// The end of the constant expression at the cursor, which `is_end` knows, and whether it is more than an operand.
    pub(super) fn end_of_expression(&mut self, is_end: impl Fn(&Self, u32) -> bool) -> Option<(u32, bool)> {
        self.unsure = false;
        let operand = self.ahead(|s, p| s.prom_unary(p))?;
        if is_end(self, operand) {
            return Some((operand, false));
        }
        let end = self.ahead(|s, p| s.prom_expr(p))?;
        is_end(self, end).then_some((end, true))
    }
    /// Reads ahead with `f` from the cursor on, which stays. What that asks of types is asked again when it is read for
    /// good; here not all of them are found.
    fn ahead(&mut self, f: impl FnOnce(&mut Self, u32) -> Option<Ahead>) -> Option<u32> {
        let (p, pending) = (self.p, std::mem::take(&mut self.pending));
        let found = f(self, p);
        (self.p, self.pending) = (p, pending);
        found.map(|x| x.end)
    }
    /// The operand at `q`, if it is constant.
    fn prom_unary(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let mut x = match g.tok(q).kind() {
            // Attributes on an argument that a macro passes on.
            k::HASH => {
                let after = self.prom_there(q);
                return if after > q { self.prom_unary(after) } else { None };
            }
            k::MINUS | k::BANG => return self.prom_unary(q + 1).filter(Ahead::is_number),
            k::AND | k::ANDAND if g.tok(q + 1) != kw(s::MUT) => {
                let x = self.prom_unary(q + 1)?;
                return (!self.unsure).then_some(Ahead::untyped(x.end));
            }
            k::STAR => return self.prom_lent_on(q),
            _ => self.prom_primary(q)?,
        };
        let primary = x.end;
        loop {
            let at = x.end;
            x = match g.tok(at).kind() {
                k::DOT if self.names_field(at) => {
                    let ty = x.ty.and_then(|ty| self.prom_field(ty, g.tok(at + 1)));
                    Ahead { end: at + 2, ty }
                }
                k::LB => self.prom_index(x, (at == primary).then_some(q))?,
                k::DOT | k::LP | k::MACID | k::ODD => return None,
                _ => return Some(x),
            };
        }
    }
    /// Is there a field, not a method, behind the `.` at `q`?
    fn names_field(&self, q: u32) -> bool {
        let (name, next) = (self.g.tok(q + 1).kind(), self.g.tok(q + 2).kind());
        matches!(name, k::INT | k::FLOAT) || name == k::IDENT && !matches!(next, k::LP | k::PATH)
    }
    /// `x[..]`; `start`: where `x` begins, if it is only a primary.
    fn prom_index(&mut self, x: Ahead, start: Option<u32>) -> Option<Ahead> {
        let (g, q) = (self.g, x.end);
        let ty = x.ty.filter(|ty| mods(*ty) == 0);
        // `Index::index` is a call.
        if ty.is_some_and(|ty| self.adt_of(ty).is_some()) {
            return None;
        }
        let (el, len) = match ty.map(|ty| self.lk_any(ty)) {
            Some(Lt::Array(el, n)) => (Some(el), n.number()),
            _ => (None, None),
        };
        let len = start.and_then(|p| self.prom_len(p, q)).or(len);
        let end = q + g.tok(q).payload();
        // It must be known to be within.
        let is_literal = g.tok(q + 1).kind() == k::INT && q + 2 == end;
        let i = if is_literal {
            g.tok(q + 1).payload() as i128
        } else {
            let value = self.prom_val(q + 1).filter(|e| e.0 == end);
            if value.is_none() {
                // For rustc this may be a constant: it works out `[1, 2][0 + 1]`, and `CONST[i]` always is one.
                let of_const = start.is_some_and(|p| crate::mac::path_start(g.tok(p)));
                self.unsure |= of_const || self.prom_expr(q + 1).is_some_and(|x| x.end == end);
            }
            value?.1
        };
        let is_outside = len.map_or(!is_literal, |n| i as u128 >= n as u128);
        (!is_outside).then(|| Ahead { end: end + 1, ty: el.and_then(|el| known(self.sh(el))) })
    }
    /// The `*` at `q` of a constant pointer, where all that is done with it is to lend it on: `&*&1`, `&&(*"a")`. A
    /// value that is read through a pointer is not promoted.
    fn prom_lent_on(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let mut to = q + 1;
        while matches!(g.tok(to).kind(), k::LP | k::NTO) {
            to += 1;
        }
        if !matches!(g.tok(to).kind(), k::AND | k::STR) {
            return None;
        }
        let (mut amp, mut groups) = (q - 1, 0);
        while matches!(g.tok(amp).kind(), k::LP | k::NTO) {
            (amp, groups) = (amp - 1, groups + 1);
        }
        if !matches!(g.tok(amp), k::AND | k::ANDAND) {
            return None;
        }
        let end = self.prom_unary(q + 1)?.end;
        let is_whole = (end..end + groups).all(|q| matches!(g.tok(q).kind(), k::RP | k::NTC));
        (is_whole && g.tok(end + groups) != k::DOT).then_some(Ahead::untyped(end))
    }
    /// Is the operand of the single `&` in front of the cursor a `*x`, maybe in parentheses?
    fn lends_on(&self) -> bool {
        let mut q = self.p;
        while matches!(self.g.tok(q).kind(), k::LP | k::NTO) {
            q += 1;
        }
        self.g.tok(q) == k::STAR && self.g.tok(self.p - 1) != k::ANDAND
    }
    /// The type of field `f`, a name, number or two numbers, of `ty`, also behind a reference.
    fn prom_field(&mut self, ty: Ty, f: u32) -> Option<Ty> {
        let g = self.g;
        if f.kind() == k::FLOAT {
            let text = g.tok_text(f);
            return text
                .split('.')
                .try_fold(ty, |ty, n| self.prom_field(ty, tok(k::INT, n.parse().ok()?)));
        }
        let mut ty = self.sh(ty);
        while mods(ty) != 0 {
            let (pointer, to) = self.der(ty);
            if pointer > MUTREF {
                return None;
            }
            ty = self.sh(to);
        }
        let of = match self.lk_any(ty) {
            Lt::Tuple(s) if f.kind() == k::INT && f.payload() < s.len() => self.telem(s, f.payload()),
            _ => {
                let a = self.adt_of(ty)?;
                crate::fields::need(g, a);
                let a = &g.adts[a];
                let fields = g.fields.slice(a.fields, a.nfields as usize);
                let field = if f.kind() == k::INT {
                    fields.get(f.payload() as usize)
                } else {
                    fields.iter().find(|x| x.name == f.payload())
                }?;
                if a.np == 0 {
                    field.ty
                } else {
                    let args = self.app_args(ty);
                    let of = self.inst(field.ty, args);
                    self.norm(of, false)
                }
            }
        };
        known(self.sh(of))
    }
    /// How many elements the constant operand `p..q` has, if it is an array that shows it.
    fn prom_len(&mut self, p: u32, q: u32) -> Option<u32> {
        let g = self.g;
        let (t, end) = (g.tok(p), q - 1);
        if t.kind() != k::LB || p + t.payload() != end {
            return None;
        }
        let (mut n, mut i, mut last) = (0, p + 1, k::COMMA);
        while i < end {
            last = g.tok(i);
            if last == k::HASH {
                return None;
            }
            if last == k::SEMI {
                let (_, n) = self.prom_val(i + 1).filter(|e| e.0 == end)?;
                return u32::try_from(n).ok();
            }
            n += (last == k::COMMA) as u32;
            i += if matches!(last.kind(), k::LP | k::LB | k::LC | k::NTO) {
                last.payload() + 1
            } else {
                1
            };
        }
        Some(n + (last != k::COMMA) as u32)
    }
    /// An expression, maybe a range.
    fn prom_expr(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let is_range = |q: u32| matches!(g.tok(q), k::DOT2 | k::DOT2EQ);
        let dots = if is_range(q) {
            q
        } else {
            let x = self.prom_ops(q)?;
            if !is_range(x.end) {
                return Some(x);
            }
            x.end
        };
        let next = g.tok(dots + 1).kind();
        let is_open = matches!(next, k::RP | k::RB | k::RC | k::NTC | k::COMMA | k::SEMI | k::EOF)
            || self.nostruct && next == k::LC;
        let end = if is_open {
            dots + 1
        } else {
            self.prom_ops(dots + 1)?.end
        };
        Some(Ahead::untyped(end))
    }
    /// Operands with operators between them.
    fn prom_ops(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let mut x = self.prom_cast(q)?;
        // Where the operand on the left begins, if it is one whose value `prom_div` can know.
        let mut left = Some(q);
        while is_binary(g.tok(x.end)) {
            let (at, o) = (x.end, g.tok(x.end));
            let ty = x.ty.filter(|_| x.is_number())?;
            if matches!(o, k::SLASH | k::PCT) && !is_float(ty) && !self.prom_div(left, at, ty) {
                return None;
            }
            x = self.prom_cast(at + 1).filter(Ahead::is_number)?;
            if is_comparison(o) {
                x.ty = Some(t::BOOL);
            }
            left = (!matches!(o, k::STAR | k::SLASH | k::PCT)).then_some(at + 1);
        }
        Some(x)
    }
    fn number_or_open(&self, ty: Ty) -> bool {
        let ty = self.sh(ty);
        is_int(ty) || ty.is_local() && matches!(self.lk_any(ty), Lt::IntVar)
    }
    /// Does a closure stand here, maybe in parentheses?
    fn closure_at(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::LP {
            q += 1;
        }
        if self.g.tok(q) == kw(s::MOVE) {
            q += 1;
        }
        matches!(self.g.tok(q), k::OR | k::OROR)
    }
    /// An operand and the casts behind it.
    fn prom_cast(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let mut x = self.prom_unary(q)?;
        while g.tok(x.end) == kw(s::AS) {
            self.p = x.end + 1;
            let to = self.ty();
            // The address of something is not known.
            let is_enum = |ty: Ty| mods(ty) == 0 && self.adt_of(ty).is_some_and(|a| g.adts[a].is_enum());
            if to.is_prim() && !x.is_number() && !x.ty.is_some_and(is_enum) {
                return None;
            }
            // What `_` stands for is not known yet; for an integer it does not matter, and from a closure it is a
            // pointer to a fn.
            let is_known = self.closure_at(q) || x.ty.is_some_and(|ty| self.number_or_open(ty));
            if !is_known && to.is_local() && self.is_var(self.sh(to)) {
                return None;
            }
            x = Ahead::new(self.p, self.sh(to));
        }
        Some(x)
    }
    /// The end and the value of the operand at `q`, if it is just a constant or a literal, of an integer type.
    fn prom_val(&mut self, q: u32) -> Option<(u32, i128)> {
        let g = self.g;
        let t = g.tok(q);
        match t.kind() {
            k::LP | k::NTO => {
                let end = q + t.payload();
                return self.prom_val(q + 1).filter(|e| e.0 == end).map(|e| (end + 1, e.1));
            }
            k::INT => return Some((q + 1, t.payload() as i128)),
            k::INTBIG => return int_lit(g.lit(t.payload()), 0).map(|(v, _)| (q + 1, v as i128)),
            k::MINUS if matches!(g.tok(q + 1).kind(), k::INT | k::INTBIG) => {
                return self.prom_val(q + 1).map(|e| (e.0, -e.1))
            }
            k::MACID => return self.val_mac(q),
            _ if !crate::mac::path_start(t) || self.is_variable(q) => return None,
            _ => {}
        }
        self.p = q;
        let (v, ty) = match self.path() {
            P::Mac => return self.val_mac(q),
            P::MinMax(ty, is_max) => (self.limit_of(ty, is_max), ty),
            P::Def(_, v) if dk(v) == d::CONST && !g.consts[ConstId::of(v)].kind.is_static() => {
                match self.known_number(ConstId::of(v), q) {
                    Some((v, ty)) => (v as i128, ty),
                    None => return self.no_path(),
                }
            }
            _ => return self.no_path(),
        };
        self.forget_path();
        is_int(ty).then_some((self.p, if is_signed(ty) { v } else { v as u64 as i128 }))
    }
    /// `MIN` or `MAX` of an integer type.
    fn limit_of(&self, ty: Ty, is_max: bool) -> i128 {
        let bits = self.g.layout(ty).size * 8;
        match (ty, is_max) {
            (t::I128, false) => i128::MIN,
            (t::I128 | t::U128, true) => i128::MAX,
            (_, false) if is_signed(ty) => -1i128 << (bits - 1),
            (_, false) => 0,
            (_, true) => u64::MAX as i128 >> (64 - bits + is_signed(ty) as u32),
        }
    }
    /// The number that const `c` is, which the path at `q` has named, and its type.
    fn known_number(&mut self, c: ConstId, q: u32) -> Option<(i64, Ty)> {
        let g = self.g;
        let k = &g.consts[c];
        if k.np != 0 {
            let own = self.pty;
            let (args, ty) = self.const_args(c, own, q);
            if !self.conc(args) {
                return None;
            }
            let v = g.kinsts[crate::ceval::inst(g, c, args)].number()?;
            return Some((v, self.sh(ty)));
        }
        if self.is_itself(c) {
            return None;
        }
        crate::ceval::need(g, c);
        Some((k.number()?, k.ty.peek()))
    }
    /// A closure in const `c`, which is being evaluated, names that.
    fn is_itself(&self, c: ConstId) -> bool {
        self.kclo && crate::ceval::active(self.g, c)
    }
    /// Is there the name of a variable at `q`?
    fn is_variable(&self, q: u32) -> bool {
        let t = self.g.tok(q);
        matches!(t.kind(), k::IDENT | k::KW) && self.var_at(q, t.payload()) != 0 && self.g.tok(q + 1) != k::PATH
    }
    /// What the path just read had in angle brackets is not for the next one.
    fn forget_path(&mut self) {
        self.targs.clear();
        self.tq.clear();
    }
    fn no_path<T>(&mut self) -> Option<T> {
        self.forget_path();
        None
    }
    fn val_mac(&mut self, q: u32) -> Option<(u32, i128)> {
        self.in_mac(q, |s, a, e| s.prom_val(a).filter(|r| r.0 == e))
            .map(|((_, v), after)| (after, v))
    }
    /// May the integer that begins at `left`, of type `ty`, be divided by what follows the `/` at `o`? That must be a
    /// number that is known, and if it is -1 the first as well.
    fn prom_div(&mut self, left: Option<u32>, o: u32, ty: Ty) -> bool {
        let Some((e, v)) = self.prom_val(o + 1) else {
            return false;
        };
        // Something may bind closer.
        if v == 0 || matches!(self.g.tok(e).kind(), k::DOT | k::LB | k::LP) || self.g.tok(e) == kw(s::AS) {
            return false;
        }
        if v != -1 {
            return true;
        }
        let least = -1i128 << (self.g.layout(ty).size * 8 - 1);
        let left = left.and_then(|q| self.prom_val(q));
        left.is_some_and(|(e, v)| e == o && v != least)
    }
    /// Behind the attributes at `q`, and what they leave out.
    #[cold]
    fn prom_there(&mut self, q: u32) -> u32 {
        let p = std::mem::replace(&mut self.p, q);
        self.elem();
        std::mem::replace(&mut self.p, p)
    }
    /// What `f` finds where a `{` behind an expression is or is not that of a struct (`nostruct`).
    fn with_structs<R>(&mut self, nostruct: bool, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = std::mem::replace(&mut self.nostruct, nostruct);
        let r = f(self);
        self.nostruct = old;
        r
    }
    /// The types of the expressions from `q` up to the closing bracket at `end`.
    fn prom_list(&mut self, mut q: u32, end: u32) -> Option<Vec<Option<Ty>>> {
        self.with_structs(false, |s| {
            let mut types = vec![];
            while q < end {
                if s.g.tok(q) == k::HASH {
                    q = s.prom_there(q);
                    continue;
                }
                let x = s.prom_expr(q)?;
                if x.end != end && s.g.tok(x.end) != k::COMMA {
                    return None;
                }
                q = x.end + (x.end != end) as u32;
                types.push(x.ty);
            }
            Some(types)
        })
    }
    /// A block of constants, of which the last is its value.
    fn prom_block(&mut self, q: u32) -> Option<Ahead> {
        let end = q + self.g.tok(q).payload();
        // An item: a `#[derive]` of it was dealt with when that was read.
        if self.g.tok(q + 1).kind() == k::HASH {
            return None;
        }
        let x = self.with_structs(false, |s| {
            let mut x = s.prom_expr(q + 1)?;
            while s.g.tok(x.end) == k::SEMI {
                x = s.prom_expr(x.end + 1)?;
            }
            Some(x)
        })?;
        (x.end == end).then_some(Ahead { end: end + 1, ty: x.ty })
    }
    /// What `f` makes of the expansion `s..e` of the call of a macro whose path begins at `q`, and the end of the call.
    fn in_mac<R>(&mut self, q: u32, f: impl FnOnce(&mut Self, u32, u32) -> Option<R>) -> Option<(R, u32)> {
        let p = std::mem::replace(&mut self.p, q);
        let made = self.expand();
        self.p = p;
        self.early.push((q, made));
        if made.first == made.end {
            return None;
        }
        self.x.depth += 1;
        let r = self.with_structs(false, |s| f(s, made.first, made.end));
        self.x.depth -= 1;
        r.map(|r| (r, made.after))
    }
    fn prom_mac(&mut self, q: u32) -> Option<Ahead> {
        let (x, end) = self.in_mac(q, |s, a, e| s.prom_expr(a).filter(|x| x.end == e))?;
        Some(Ahead { end, ty: x.ty })
    }
    /// A closure that captures nothing is a constant.
    #[cold]
    fn prom_closure(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let from = q + (g.tok(q) == kw(s::MOVE)) as u32;
        let mut e = from + 1;
        if g.tok(from) == k::OR {
            while g.tok(e) != k::OR {
                if g.tok(e).kind() == k::EOF {
                    return None;
                }
                e = after_tree(g, e);
            }
            e += 1;
        }
        let params = from..e;
        while !matches!(g.tok(e).kind(), k::COMMA | k::SEMI | k::RP | k::RB | k::RC | k::NTC | k::EOF) {
            e = if g.tok(e) == k::PATH && g.tok(e + 1) == k::LT {
                g.skip_angles(e + 1)
            } else {
                after_tree(g, e)
            };
        }
        let is_own = |n: u32| params.clone().any(|q| g.tok(q) == tok(k::IDENT, n));
        // A name in a text with `{name}` counts, too.
        let is_captured = |q: u32| match g.tok(q).kind() {
            k::IDENT | k::KW => g.tok(q - 1) != k::DOT && self.is_variable(q) && !is_own(g.tok(q).payload()),
            k::STR => g.lit_str(q).split('{').skip(1).any(|x| {
                let is_part = |c: char| c.is_alphanumeric() || c == '_';
                let name = &x[..x.find(|c| !is_part(c)).unwrap_or(x.len())];
                let is_var = |n: u32| self.scope.get(n as usize).is_some_and(|v| *v != 0);
                g.syms.find(name).is_some_and(|n| is_var(n) && !is_own(n))
            }),
            _ => false,
        };
        (!(params.end..e).any(is_captured)).then_some(Ahead::untyped(e))
    }
    fn prom_primary(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let t = g.tok(q);
        match t.kind() {
            k::OR | k::OROR => self.prom_closure(q),
            k::FLOAT => Some(Ahead::new(q + 1, t::F64)),
            k::CHAR => Some(Ahead::new(q + 1, t::CHAR)),
            k::INT..=k::BYTE => Some(Ahead::new(q + 1, t::I32)),
            k::STR | k::BSTR => Some(Ahead::untyped(q + 1)),
            k::LC => self.prom_block(q),
            // An item in a block.
            k::MACID if t.payload() == s::MACRO_RULES => None,
            k::MACID => self.prom_mac(q),
            k::LP | k::NTO => self.prom_parentheses(q),
            k::LB => self.prom_array(q),
            k::KW => self.prom_keyword(q),
            _ if crate::mac::path_start(t) => self.prom_path(q),
            _ => None,
        }
    }
    /// A tuple, or one expression in parentheses.
    fn prom_parentheses(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let end = q + g.tok(q).payload();
        let types = self.prom_list(q + 1, end)?;
        let is_tuple = g.tok(q).kind() == k::LP && (types.len() != 1 || g.tok(end - 1) == k::COMMA);
        let ty = if is_tuple {
            let types: Vec<Ty> = types.into_iter().map(within).collect();
            Some(self.tuple(&types))
        } else {
            types.last().copied().flatten()
        };
        Some(Ahead { end: end + 1, ty })
    }
    fn prom_array(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let end = q + g.tok(q).payload();
        let first = if g.tok(q + 1) == k::HASH {
            self.prom_there(q + 1)
        } else {
            q + 1
        };
        if first >= end {
            return Some(Ahead::untyped(end + 1));
        }
        let x = self.prom_expr(first)?;
        if g.tok(x.end) != k::SEMI && x.end != end {
            self.prom_list(x.end + 1, end)?;
        }
        // One that is not known must not be asked for anyway.
        let ty = x.ty.and_then(|el| {
            let n = self.prom_len(q, end + 1).filter(|n| *n < Len::END)?;
            Some(self.newlt(Lt::Array(el, Len::of(n))))
        });
        Some(Ahead { end: end + 1, ty })
    }
    fn prom_keyword(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        let next = g.tok(q + 1);
        let has_block = next.kind() == k::LC;
        match g.tok(q).payload() {
            s::TRUE | s::FALSE => Some(Ahead::new(q + 1, t::BOOL)),
            s::MOVE if matches!(next, k::OR | k::OROR) => self.prom_closure(q),
            s::SUPER if next != k::PATH => None, // `super let`
            s::UNSAFE if has_block => self.prom_block(q + 1),
            // Whatever is in it. What type it has is not known yet, but what the borrow depends on is seen later.
            s::CONST if has_block => self.prom_block(q + 1).or_else(|| {
                self.unsure = true;
                Some(Ahead::untyped(q + 2 + next.payload()))
            }),
            // These choose nothing.
            s::LOOP if has_block && g.tok(q + 2) == kw(s::BREAK) => self.prom_last(q + 3, q + 1, k::SEMI),
            s::MATCH => {
                let open = self.with_structs(true, |s| s.prom_expr(q + 1))?.end;
                let is_plain = g.tok(open).kind() == k::LC
                    && g.tok(open + 1) == kw(s::UNDERSCORE)
                    && g.tok(open + 2) == k::FATARROW;
                is_plain.then(|| self.prom_last(open + 3, open, k::COMMA)).flatten()
            }
            _ if crate::mac::path_start(g.tok(q)) => self.prom_path(q),
            _ => None,
        }
    }
    /// The expression at `q`, with which the block that begins at `open` ends, but maybe for a `sign`.
    fn prom_last(&mut self, q: u32, open: u32, sign: u32) -> Option<Ahead> {
        let end = open + self.g.tok(open).payload();
        let x = self.prom_expr(q)?;
        let is_last = x.end + (self.g.tok(x.end) == sign) as u32 == end;
        is_last.then_some(Ahead { end: end + 1, ty: x.ty })
    }
    /// A path, and what is called or made with it.
    fn prom_path(&mut self, q: u32) -> Option<Ahead> {
        let g = self.g;
        if self.is_variable(q) {
            return None;
        }
        self.p = q;
        let (ty, value) = match self.path() {
            P::Def(ty, value) => (ty, value),
            P::MinMax(ty, _) | P::Par(_, ty) => return Some(Ahead::new(self.p, self.sh(ty))),
            P::SizeOf(_) if g.tok(self.p).kind() == k::LP && g.tok(self.p + 1) == k::RP => {
                return Some(Ahead::new(self.p + 2, t::USIZE))
            }
            P::Mac => return self.prom_mac(q),
            _ => return self.no_path(),
        };
        let q = self.p;
        let has_braces = g.tok(q).kind() == k::LC && !self.nostruct;
        // `S { .. }` is the struct, also if there is a fn or a const of that name.
        let is_struct = has_braces && matches!(dk(ty), d::TYPE | d::ALIAS);
        let value = if is_struct && matches!(dk(value), d::FN | d::CONST) {
            Def::NONE
        } else {
            value
        };
        if dk(value) == d::CONST {
            return self.prom_const(ConstId::of(value), q);
        }
        let (ty, value) = if has_braces {
            (self.unalias(ty), braced(ty, value))
        } else {
            (Def::NONE, value)
        };
        let next = g.tok(q).kind();
        match dk(value) {
            d::FN => self.prom_fn(FnId::of(value), q),
            // A unit struct may have a `Fn` trait, or a `Deref` to a fn, and so may the enum of a unit variant.
            d::CTOR if next == k::LP && g.adts[AdtId::of(value)].kind == Form::Unit => self.no_path(),
            d::VARIANT if next == k::LP && g.variants[VariantId::of(value)].kind == Form::Unit => self.no_path(),
            d::VARIANT => self.prom_adt(g.variants[VariantId::of(value)].adt, next == k::LC, has_braces, q),
            d::CTOR => self.prom_adt(AdtId::of(value), true, has_braces && ty.is_some(), q),
            _ if ty.is_some() && dk(ty) == d::TYPE => match g.tys[ty.ty()] {
                Tk::Struct(a) | Tk::App(a, ..) => self.prom_adt(a, true, has_braces, q),
                _ => self.no_path(),
            },
            _ => self.no_path(),
        }
    }
    /// Const `c`, whose path ends at `q`.
    fn prom_const(&mut self, c: ConstId, q: u32) -> Option<Ahead> {
        let g = self.g;
        let k = &g.consts[c];
        let own = self.pty;
        if k.kind.is_static() || k.np == 0 && self.is_itself(c) {
            return self.no_path();
        }
        // Until then its type may just be written, by a thread for another crate.
        crate::ceval::need(g, c);
        let whole = k.ty.peek();
        let ty = if k.np == 0 || whole.is_prim() {
            whole
        } else {
            let ty = self.const_args(c, own, q).1;
            let ty = self.norm(ty, false);
            self.sh(ty)
        };
        self.forget_path();
        let holds_nothing =
            !self.nd(whole) && !g.cells(whole) || k.np == 0 && k.number().is_none() && k.holds.peek() == Holds::NOTHING;
        (whole != t::UNIT && holds_nothing).then_some(Ahead::new(q, ty))
    }
    /// Fn `f`, whose path ends at `q`, or a call of it.
    fn prom_fn(&mut self, f: FnId, q: u32) -> Option<Ahead> {
        let g = self.g;
        let fun = &g.fns[f];
        self.forget_path();
        if g.tok(q).kind() != k::LP {
            // What an opaque type stands for is not known to constants.
            return fun.opaques.is_none().then_some(Ahead::untyped(q));
        }
        let is_empty = g.tok(q + 1) == k::RP;
        // Those that rustc marks as `rustc_promotable`.
        if g.in_core(fun.module) {
            let name = g.name(fun.name);
            if is_empty {
                let ty = match name {
                    "size_of" | "align_of" => t::USIZE,
                    "min_value" | "max_value" => fun.ret,
                    "null" | "null_mut" => t::NEVER,
                    _ => return None,
                };
                return Some(Ahead::new(q + 2, ty));
            }
            let made = self.adt_of(fun.ret).map(|a| g.name(g.adts[a].name));
            if name != "new" || !matches!(made, Some("RawWakerVTable" | "RangeInclusive")) {
                return None;
            }
            let end = q + g.tok(q).payload();
            let types = self.prom_list(q + 1, end)?;
            return Some(Ahead { end: end + 1, ty: types.last().copied().flatten() });
        }
        // As it says itself: only a library may.
        let is_marked = is_empty && fun.sig != 0 && self.marked_promotable(f);
        is_marked.then_some(Ahead::new(q + 2, fun.ret))
    }
    /// A value of `adt`, whose path ends at `q`. `is_typed`: the path tells which type it is, maybe with arguments that
    /// are found from what is in it. `has_braces`: its fields follow in braces.
    fn prom_adt(&mut self, adt: AdtId, is_typed: bool, has_braces: bool, q: u32) -> Option<Ahead> {
        let g = self.g;
        let a = &g.adts[adt];
        if a.drop.is_some() {
            return self.no_path();
        }
        let me = if a.np == 0 {
            Some(a.ty)
        } else if is_typed {
            Some(self.ctor(adt.def(), self.pty).0)
        } else {
            None
        };
        self.forget_path();
        let open = me.filter(|me| me.is_local());
        let end = q + g.tok(q).payload();
        if has_braces {
            self.prom_fields(open, q + 1, end)?;
            return Some(Ahead { end: end + 1, ty: me });
        }
        if g.tok(q).kind() != k::LP {
            return Some(Ahead { end: q, ty: me });
        }
        let types = self.prom_list(q + 1, end)?;
        if let Some(open) = open {
            for (i, ty) in types.into_iter().enumerate() {
                self.prom_arg(open, tok(k::INT, i as u32), ty);
            }
        }
        Some(Ahead { end: end + 1, ty: me })
    }
    /// The fields `name: value` from `q` up to the `}` at `end`. `open`: the type of the struct, if it has arguments
    /// that are not known.
    fn prom_fields(&mut self, open: Option<Ty>, mut q: u32, end: u32) -> Option<()> {
        let g = self.g;
        while q < end {
            if g.tok(q) == k::HASH {
                q = self.prom_there(q);
                continue;
            }
            if g.tok(q) == k::DOT2 {
                return self.prom_expr(q + 1).filter(|x| x.end == end).map(|_| ());
            }
            if g.tok(q + 1) != k::COLON {
                return None;
            }
            let x = self.prom_expr(q + 2)?;
            if let Some(open) = open {
                self.prom_arg(open, g.tok(q), x.ty);
            }
            q = x.end;
            if q < end {
                if g.tok(q) != k::COMMA {
                    return None;
                }
                q += 1;
            }
        }
        Some(())
    }
    /// Field `f` of the generic struct `me` is given something of type `ty`.
    fn prom_arg(&mut self, me: Ty, f: u32, ty: Option<Ty>) {
        let field = self.prom_field(me, f);
        if let (Some(field), Some(ty)) = (field, ty) {
            if self.is_var(field) {
                self.unify(field, ty);
            }
        }
    }
    /// Has the fn the attribute `rustc_promotable`?
    #[cold]
    fn marked_promotable(&self, f: FnId) -> bool {
        let q = self.g.fns[f].sig - 1;
        crate::attr::attr_of(self.g, q, "rustc_promotable") != crate::attr::head_of(self.g, q)
    }
}
/// Behind the token at `q`, or behind all of it if that is an opening bracket.
fn after_tree(g: &G, q: u32) -> u32 {
    let t = g.tok(q);
    let is_open = matches!(t.kind(), k::LP | k::LB | k::LC | k::NTO);
    q + if is_open { t.payload() } else { 0 } + 1
}
