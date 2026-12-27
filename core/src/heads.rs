//! Walks over the tokens of headers: generic parameters, `where`, lifetimes, `extern ".."`.
use crate::{glob::*, lex::*};

impl G {
    /// Is there a `:` in the parameter at `q`?
    pub fn colon(&self, mut q: u32, end: u32) -> bool {
        while q < end {
            let t = self.tok(q);
            match t.kind() {
                k::COLON => return true,
                k::COMMA => return false,
                k::LP | k::LB | k::LC | k::NTO => q += t.payload(),
                k::LT => {
                    q = self.skip_angles(q);
                    continue;
                }
                _ => {}
            }
            q += 1;
        }
        false
    }
    /// The next `where` before a body or `;`, or 0.
    pub fn find_where(&self, mut q: u32) -> u32 {
        loop {
            let t = self.tok(q);
            if t == kw(s::WHERE) {
                return q;
            }
            match t.kind() {
                // a constant as an argument
                k::LC if matches!(self.tok(q - 1), k::COMMA | k::LT | k::EQ) => q += t.payload(),
                k::LC | k::SEMI | k::EOF => return 0,
                k::LP | k::LB => q += t.payload(),
                _ => {}
            }
            q += 1;
        }
    }
    /// Does a bound begin at `q` that takes `Sized` away: `?Sized`, or one of the traits above it in the hierarchy,
    /// which only core and programs with a feature name?
    pub fn relaxing(&self, q: u32) -> bool {
        let t = self.tok(q);
        t == crate::lex::odd::QUEST
            || t.kind() == k::IDENT
                && matches!(t.payload(), crate::lex::s::POINTEE_SIZED | crate::lex::s::META_SIZED)
                && (crate::inside() || !self.own(q) || self.writes("sized_hierarchy"))
    }

    /// Token after the `<...>` that starts at `q`.
    /// Behind the default of a parameter, at the next `,` or the end of the list.
    pub fn skip_default(&self, mut q: u32) -> u32 {
        let mut d = 0;
        loop {
            let t = self.tok(q);
            match t.kind() {
                k::COMMA | k::GT if d == 0 => return q,
                k::SHR | k::SHREQ if d < 2 => return q,
                k::GE if d == 0 => return q,
                k::EOF => return q,
                k::LT => d += 1,
                k::SHL => d += 2,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::GE => d -= 1,
                k::SHREQ => d -= 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                _ => {}
            }
            q += 1;
        }
    }
    pub fn skip_angles(&self, mut q: u32) -> u32 {
        let (mut d, open) = (0, q);
        loop {
            let t = self.tok(q);
            match t.kind() {
                k::LT => d += 1,
                k::GT => d -= 1,
                k::SHR => d -= 2,
                k::GE | k::SHREQ => {
                    d -= if t == k::GE { 1 } else { 2 };
                    if d <= 0 {
                        return q;
                    }
                }
                k::SHL => d += 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                k::EOF | k::SEMI | k::RC => {
                    crate::mac::syntax::unclosed_params(self, open);
                    fail(open, "expected `>`")
                }
                _ => {}
            }
            q += 1;
            if d <= 0 {
                return q;
            }
        }
    }
    /// The default at `q` of a parameter of the list `q0..end` names neither that one nor any behind it.
    #[cold]
    #[inline(never)]
    fn forward(&self, q0: u32, q: u32, end: u32) {
        let to = self.skip_default(q);
        let mut p = q0 + 1;
        while p < end {
            while self.tok(p) == k::HASH {
                p = self.generic_attrs(p);
            }
            let (n, e) = (self.tok(p + (self.tok(p) == kw(s::CONST)) as u32), self.skip_default(p));
            if e >= to && n.kind() == k::IDENT {
                if let Some(x) = (q..to).find(|&x| {
                    self.tok(x) == n && !matches!(self.tok(x - 1), k::DOT | k::PATH) && self.tok(x + 1) != k::COLON
                }) {
                    fail(x, "generic parameter defaults cannot reference parameters before they are declared");
                }
            }
            p = e + 1;
        }
    }
    /// The lifetime parameter at `q` of the list at `q0`.
    fn lifetime(&self, q0: u32, q: u32) {
        let t = self.tok(q);
        if t.payload() == s::UNDERSCORE {
            fail(q, crate::life::RESERVED);
        }
        if t.payload() == s::STATIC {
            fail(q, format!("invalid lifetime parameter name: `'{}`", self.name(t.payload())));
        }
        self.life(q);
        if self.tok(q + 1) == k::COLON {
            self.life_bounds(q + 2);
        }
        let mut p = q;
        while p > q0 {
            p -= 1;
            if self.tok(p) == t && self.tok(p - 1).kind() != k::COLON && self.tok(p - 1) != k::PLUS {
                fail(
                    q,
                    format!(
                        "the name `'{}` is already used for a generic parameter in this item's generic parameters",
                        self.name(t.payload())
                    ),
                );
            }
        }
    }
    /// The bounds from `q` on of a lifetime parameter are lifetimes.
    #[cold]
    pub fn life_bounds(&self, mut q: u32) {
        while self.tok(q).kind() == k::LIFE {
            q += 1;
            if self.tok(q) != k::PLUS {
                break;
            }
            q += 1;
        }
        if !matches!(self.tok(q), k::COMMA | k::GT | k::SHR | k::GE | k::SHREQ) {
            fail(q, "expected one of `,`, `>`, or lifetime");
        }
    }
    /// Behind the name of a `type`, whose last token is before `q`, the lexer has read `>=` or `>>=` at `end`. Are all
    /// lists closed there, so that the `=` is that of the `type`?
    #[cold]
    pub fn ends_in_eq(&self, mut q: u32, end: u32) -> bool {
        let mut open = 0;
        while q < end {
            let t = self.tok(q);
            match t.kind() {
                k::LT => open += 1,
                k::SHL => open += 2,
                k::GT => open -= 1,
                k::SHR => open -= 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                _ => {}
            }
            q += 1;
        }
        self.tok(end) == k::GE && open == 1 || self.tok(end) == k::SHREQ && open == 2
    }
    /// Notes that life.rs must look at the lifetimes in something, number `i` of its table.
    #[cold]
    pub fn note_life(&self, what: LifeIn, i: usize) {
        self.lifeq.lock().unwrap()[what as usize].push(i as u32);
    }
    /// The lifetime at `q` has a name that one can have.
    pub fn life(&self, q: u32) {
        let n = self.tok(q).payload();
        if n < NKW && n != s::STATIC && n != s::UNDERSCORE
            || n == crate::lex::GENI >> 6 && self.own(q) && self.edition_of(q) == "2024"
        {
            fail(q, "lifetimes cannot use keyword names");
        }
    }
    /// Walks a generic parameter list at `<`, reporting type parameter names: (count, token after `>`).
    /// The second argument of `f` is the token of the name; before that of a constant is `const`.
    pub fn generics(&self, q: u32, mut f: impl FnMut(u32, u32)) -> (u32, u32) {
        let mut q = q & !GC;
        let (end, q0, mut dflt, mut miss) = (self.skip_angles(q), q, false, 0);
        let mut n = 0;
        let mut head = true;
        let mut d = 0;
        while q < end {
            let t = self.tok(q);
            match t.kind() {
                k::HASH if head => {
                    q = self.generic_attrs(q);
                    continue;
                }
                k::LIFE if head => {
                    if n != 0 {
                        fail(q, "lifetime parameters must be declared prior to type and const parameters");
                    }
                    self.lifetime(q0, q);
                    if matches!(self.tok(q + 1).kind(), k::IDENT | k::LIFE | k::HASH) {
                        fail(q + 1, "expected one of `,`, `:`, or `>`");
                    }
                }
                k::LT => d += 1,
                k::GT | k::GE => d -= 1,
                k::SHR | k::SHREQ => d -= 2,
                k::SHL => d += 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                k::COMMA if d == 1 => {
                    if head {
                        fail(q, "expected a generic parameter, found `,`");
                    }
                    head = true;
                    q += 1;
                    continue;
                }
                k::IDENT if head => {
                    if miss != 0 {
                        break;
                    }
                    if dflt {
                        miss = q;
                    }
                    f(t.payload(), q);
                    n += 1;
                    if !matches!(self.tok(q + 1), k::COLON | k::COMMA | k::EQ | k::GT | k::GE | k::SHR | k::SHREQ) {
                        fail(q + 1, "expected one of `,`, `:`, `=`, or `>`");
                    }
                }
                _ if head && t != kw(s::CONST) => fail(q, "expected one of `#`, `>`, `const`, identifier, or lifetime"),
                _ => {}
            }
            match t {
                k::EQ | k::ADDEQ | k::GE | k::SHREQ if d == 1 => {
                    if n == 0 && self.tok(q - 1).kind() == k::LIFE {
                        fail(q, "unexpected default lifetime parameter");
                    }
                    if (self.tok(q0 - 1) == kw(s::IMPL) || self.tok(q0 - 2) == kw(s::FN))
                        && !self.writes("invalid_type_param_default")
                    {
                        fail(q, "defaults for generic parameters are not allowed here");
                    }
                    (dflt, miss) = (true, 0);
                    self.forward(q0, q + 1, end);
                }
                _ => {}
            }
            if q + 1 < end && t != k::LT && t != kw(s::CONST) {
                head = false;
            }
            q += 1;
        }
        if d < 0 {
            fail(end - 1, "expected one of `:`, `=`, `where`, or `{`, found `>`");
        }
        if miss != 0 {
            fail(miss, "generic parameters with a default must be trailing");
        }
        (n, end)
    }
}
