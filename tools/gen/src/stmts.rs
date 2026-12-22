// Statements, patterns, loops, whole fns and the module drivers (part of `body`).

fn lines_of(s: &str) -> usize {
    s.bytes().filter(|&c| c == b'\n').count()
}

impl<'w> Gen<'w> {
    fn measure(&mut self, b: &Block, ind: usize) -> i32 {
        let mut s = std::mem::take(&mut self.scratch);
        s.clear();
        Printer { out: &mut s }.block_body(b, ind);
        let n = lines_of(&s) as i32;
        self.scratch = s;
        n
    }

    // ---- patterns ----

    fn bind(&mut self, t: Ty, mode: &Mode, out: &mut String) {
        let name = self.fresh_name();
        let (ty, org, excl) = match mode {
            Mode::Val(o) => (t, if self.w.has_lt(t) { o.clone() } else { vec![] }, false),
            Mode::Ref(o, false) => (Ty::Ref(lt(t)), o.clone(), false),
            Mode::Ref(o, true) => (Ty::Mut(lt(t)), o.clone(), true),
        };
        let i = self.push(name, ty, false);
        self.locals[i].org = org;
        self.locals[i].excl = excl;
        out.push_str(name);
    }
    /// Appends a pattern for `t`. Refutable ones are used only if `refut`.
    fn pat(&mut self, t: Ty, depth: i32, mode: &Mode, refut: bool, out: &mut String) {
        let old = self.pat_from;
        self.pat_from = old.min(self.locals.len());
        self.pat_in(t, depth, mode, refut, out);
        self.pat_from = old;
    }
    fn pat_in(&mut self, t: Ty, depth: i32, mode: &Mode, refut: bool, out: &mut String) {
        if depth > 0 {
            match t {
                Ty::Adt(a) if !self.w.adt(a).is_enum || refut => {
                    let ad = self.w.adt(a);
                    if ad.is_enum || ad.variants[0].shape != Shape::Unit && ad.fields().iter().all(|f| self.sees(t, f)) {
                        let v = self.rng.below(ad.variants.len());
                        return self.pat_variant(a, v, depth - 1, mode, refut, out);
                    }
                }
                Ty::Tup(v) => {
                    out.push('(');
                    for (i, &x) in v.iter().enumerate() {
                        if i > 0 {
                            out.push_str(", ");
                        }
                        self.pat(x, depth - 1, mode, refut, out);
                    }
                    out.push(')');
                    return;
                }
                Ty::P(p) if refut && self.rng.pct(60) => {
                    let s = self.lit_pat(p);
                    out.push_str(&s);
                    return;
                }
                _ => {}
            }
        }
        if self.rng.pct(22) || self.locals.len() > 60_000 {
            out.push('_');
        } else {
            self.bind(t, mode, out);
        }
    }
    fn pat_variant(&mut self, a: AdtId, vi: usize, depth: i32, mode: &Mode, refut: bool, out: &mut String) {
        let old = self.pat_from;
        self.pat_from = old.min(self.locals.len());
        self.pat_variant_in(a, vi, depth, mode, refut, out);
        self.pat_from = old;
    }
    fn pat_variant_in(&mut self, a: AdtId, vi: usize, depth: i32, mode: &Mode, refut: bool, out: &mut String) {
        let ad = self.w.adt(a);
        let v = &ad.variants[vi];
        let path = if ad.is_enum {
            if self.selfish(a) && self.rng.pct(50) {
                leak(format!("Self::{}", v.name))
            } else {
                self.path(Item::Variant(a, vi as u16))
            }
        } else if self.selfish(a) && self.rng.pct(40) {
            "Self"
        } else {
            self.path(Item::Adt(a))
        };
        out.push_str(path);
        match v.shape {
            Shape::Unit => {}
            Shape::Tuple => {
                out.push('(');
                let n = v.fields.len();
                let cut = if self.rng.pct(20) { self.rng.below(n) } else { n };
                for (i, f) in v.fields.iter().take(cut).enumerate() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    let deep = if self.rng.pct(75) { 0 } else { depth };
                    self.pat(f.ty, deep, mode, refut, out);
                }
                if cut < n {
                    out.push_str(if cut > 0 { ", .." } else { ".." });
                }
                out.push(')');
            }
            Shape::Named => {
                out.push_str(" { ");
                let mut any = false;
                let mut all = true;
                for f in &v.fields {
                    if v.fields.len() > 1 && self.rng.pct(if v.fields.len() > 5 { 70 } else { 35 }) {
                        all = false;
                        continue;
                    }
                    if any {
                        out.push_str(", ");
                    }
                    any = true;
                    let clash = self.locals.iter().any(|l| !l.dead && l.name == f.name);
                    if !clash && self.rng.pct(75) {
                        // Shorthand.
                        let mark = out.len();
                        self.bind(f.ty, mode, out);
                        out.truncate(mark);
                        out.push_str(f.name);
                        self.locals.last_mut().unwrap().name = f.name;
                    } else {
                        out.push_str(f.name);
                        out.push_str(": ");
                        self.pat(f.ty, depth, mode, refut, out);
                    }
                }
                if !all {
                    out.push_str(if any { ", .." } else { ".." });
                }
                out.push_str(" }");
            }
        }
    }
    fn lit_pat(&mut self, p: P) -> String {
        if p == P::Bool {
            return self.rng.pick(&["true", "false"]).into();
        }
        if p == P::Char {
            return match self.rng.below(5) {
                0 => "'a'..='z'".into(),
                1 => "'0'..='9'".into(),
                2 => "'_' | '-'".into(),
                _ => format!("'{}'", (b'a' + self.rng.below(26) as u8) as char),
            };
        }
        if self.rng.pct(12) {
            let md = &self.w.mods[self.m as usize];
            let v: Vec<ConstId> = md.consts.iter().copied().filter(|&c| !self.w.konst(c).is_static && self.w.konst(c).ty == Ty::P(p)).collect();
            if !v.is_empty() {
                let c = v[self.rng.below(v.len())];
                return self.path(Item::Const(c)).into();
            }
        }
        let a = self.rng.range(0, 90);
        match self.rng.below(10) {
            0 | 1 => format!("{a}..={}", a + self.rng.range(1, 30)),
            2 if p == P::U8 => format!("b'{}'", (b'a' + self.rng.below(26) as u8) as char),
            3 if p.signed() => format!("-{}", a + 1),
            4 => format!("{a} | {}", a + self.rng.range(1, 30)),
            _ => self.rng.range(0, 20).to_string(),
        }
    }

    /// What to match on: expression, type and binding mode.
    fn scrutinee(&mut self, d: i32, enum_only: bool) -> R<(E, Ty, Mode)> {
        let r = self.rng.below(100);
        let w = self.w;
        let is_enum = |t: Ty| matches!(t, Ty::Adt(a) if w.adt(a).is_enum);
        if r < 62 || enum_only {
            let ms = self.methods(|f| is_enum(f.ret.peel()));
            if !ms.is_empty() && self.rng.pct(55) {
                let (q, f) = self.choose_method(&ms);
                let ret = self.w.func(f).ret;
                let x = self.call_method(q, f, d);
                let mode = match ret {
                    Ty::Ref(_) => Mode::Ref(x.org, x.excl),
                    Ty::Mut(_) => Mode::Ref(x.org, true),
                    _ => Mode::Val(x.org),
                };
                // A shared result of a `&mut self` method still borrows exclusively; its bindings are plain refs.
                if let (Ty::Ref(_), Mode::Ref(o, true)) = (ret, &mode) {
                    let _ = o;
                    return None;
                }
                return Some((x.e, ret.peel(), mode));
            }
            if let Some(q) = self.find(20, |g, q| is_enum(q.ty) && !g.locals[q.l as usize].excl) {
                let lty = self.locals[q.l as usize].ty;
                let whole = q.n == 0 && q.deref;
                if whole && self.rng.pct(70) {
                    // `match x` with `x: &Enum`.
                    let mut org = self.place_org(&q);
                    if matches!(lty, Ty::Mut(_)) {
                        if self.rng.pct(50) {
                            org.dedup();
                            let x = self.borrow(&q, false);
                            return Some((x.e, q.ty, Mode::Ref(x.org, false)));
                        }
                        if !self.mutable(&q) {
                            return None;
                        }
                        self.write(q.l as usize);
                        let e = self.place(&q, false);
                        return Some((e, q.ty, Mode::Ref(org, true)));
                    }
                    let e = self.place(&q, false);
                    return Some((e, q.ty, Mode::Ref(org, false)));
                }
                if !whole && self.mutable(&q) && self.rng.pct(20) {
                    let x = self.borrow(&q, true);
                    return Some((x.e, q.ty, Mode::Ref(x.org, true)));
                }
                if !whole && self.want(K::Ref) > 0.6 && self.rng.pct(50) {
                    let x = self.borrow(&q, false);
                    return Some((x.e, q.ty, Mode::Ref(x.org, false)));
                }
                let x = self.copy_of(&q);
                return Some((x.e, q.ty, Mode::Val(x.org)));
            }
            if let Some(f) = self.find_call(|f| is_enum(f.ret)) {
                let x = self.call_fn(f, d);
                return Some((x.e, w.func(f).ret, Mode::Val(x.org)));
            }
            if enum_only {
                return None;
            }
        }
        if r < 86 {
            let q = self.find(20, |_, q| matches!(q.ty, Ty::P(p) if p != P::Bool))?;
            let Ty::P(p) = q.ty else { return None };
            let x = if p.is_int() && self.rng.pct(40) { self.num(p, d, false) } else { self.copy_of(&q) };
            return Some((x.e, q.ty, Mode::Val(vec![])));
        }
        let mut es = vec![];
        let mut ts = vec![];
        for _ in 0..2 {
            let q = self.find(20, |_, q| matches!(q.ty, Ty::P(_)) || is_enum(q.ty) && !w.has_lt(q.ty))?;
            es.push(self.copy_of(&q).e);
            ts.push(q.ty);
        }
        self.hit(K::Tuple);
        Some((E::T(es), Ty::Tup(Box::leak(ts.into_boxed_slice())), Mode::Val(vec![])))
    }

    fn arm_count(&mut self) -> usize {
        self.rng.quantile(&[(0.0, 2.0), (0.15, 2.0), (0.5, 4.0), (0.75, 7.0), (0.9, 12.0), (0.95, 18.0), (0.99, 34.0), (0.999, 129.0), (1.0, 400.0)]).round() as usize
    }

    /// `match`; `body` makes each arm from its line budget.
    fn matching(&mut self, budget: i32, d: i32, body: &mut dyn FnMut(&mut Self, i32) -> E) -> R<E> {
        let (s, t, mode) = self.scrutinee(d, false)?;
        self.hit(K::Match);
        let hoist = std::mem::replace(&mut self.hoist, false);
        let mut arms: Vec<Arm> = vec![];
        let many = if self.w.real() { 1 + self.rng.below(2) } else { 1 };
        let mut k = (many * self.arm_count()).min((budget - 2).max(2) as usize);
        let wide = self.w.cfg.profile == "wide_match" && self.rng.pct(20) && budget > 20;
        if wide {
            k = self.rng.range(100, 700) as usize;
        }
        let depth = if wide { 3 } else { self.rng.pick(&[1, 1, 1, 1, 1, 1, 1, 2, 2, 3]) };
        let mut pats: Vec<Option<usize>> = vec![];
        let mut rest = true;
        if let Ty::Adt(a) = t {
            let n = self.w.adt(a).variants.len();
            k = k.min(n.max(2));
            let mut vs: Vec<usize> = (0..n).collect();
            for i in (1..n).rev() {
                vs.swap(i, self.rng.below(i + 1));
            }
            if k >= n || n <= 3 && self.rng.pct(60) {
                rest = false;
                k = n;
            } else {
                k -= 1;
            }
            vs.truncate(k);
            vs.sort();
            pats.extend(vs.into_iter().map(Some));
        } else {
            pats.extend((1..k).map(|_| None));
        }
        let share = ((budget - 2) / (pats.len() as i32 + rest as i32).max(1)).max(1);
        let guard_state = self.mult;
        let mut i = 0;
        while i < pats.len() {
            let n0 = self.locals.len();
            let mut p = String::new();
            match (t, pats[i]) {
                (Ty::Adt(a), Some(v)) => {
                    self.pat_variant(a, v, depth - 1, &mode, rest, &mut p);
                    // Merge unit variants now and then.
                    while self.w.adt(a).variants[v].shape == Shape::Unit && i + 1 < pats.len() && self.rng.pct(18) {
                        let nv = pats[i + 1].unwrap();
                        if self.w.adt(a).variants[nv].shape != Shape::Unit {
                            break;
                        }
                        p += " | ";
                        self.pat_variant(a, nv, 0, &mode, rest, &mut p);
                        i += 1;
                    }
                }
                (Ty::P(q), _) => p = self.lit_pat(q),
                _ => self.pat(t, depth.max(2), &mode, true, &mut p),
            }
            i += 1;
            let guard = if self.rng.pct(if self.w.real() { 3 } else { 8 }) && rest { Some(self.guard(&mode)) } else { None };
            // Vary the size of the arms.
            let b = (share as f64 * (0.4 + 1.2 * self.rng.f())) as i32;
            let e = body(self, b.max(1));
            self.locals.truncate(n0);
            arms.push(Arm { pat: leak(p), guard, body: e });
        }
        if rest {
            let e = body(self, share);
            arms.push(Arm { pat: "_", guard: None, body: e });
        }
        debug_assert_eq!(self.mult, guard_state);
        self.hoist = hoist;
        Some(E::Match(s.bx(), arms))
    }
    /// Guards must not modify anything: rustc rejects it.
    fn guard(&mut self, mode: &Mode) -> E {
        if self.w.cfg.extras() {
            // The guard of an or-pattern counts as run several times, so it must not end a borrow. As above, this fix
            // would change the frozen inputs.
            return self.quiet(|g| g.guard_expr(mode));
        }
        self.guard_expr(mode)
    }
    fn guard_expr(&mut self, mode: &Mode) -> E {
        let held = match mode {
            Mode::Ref(o, true) => o.clone(),
            _ => vec![],
        };
        for &o in &held {
            self.locals[o as usize].fz += 1;
        }
        for l in &mut self.locals {
            l.ro += 1;
        }
        let e = self.compare(0);
        for l in &mut self.locals {
            l.ro -= 1;
        }
        for &o in &held {
            self.locals[o as usize].fz -= 1;
        }
        e
    }

    // ---- values that span several lines ----

    /// The result of a block, `return` or arm: a value of type `t` using about `budget` lines.
    fn value(&mut self, t: Ty, budget: i32, known: bool) -> E {
        let plain = !self.w.has_lt(t);
        let d = if budget >= 3 { 3 } else if self.rng.pct(60) { 2 } else { 1 };
        if t == Ty::Unit {
            return E::Blk(self.block(budget.max(1), None));
        }
        if budget >= 4 && plain && !self.ctor {
            let wm = 3.5 * self.want(K::Match);
            let wi = 1.0 * self.want(K::If);
            match self.rng.weighted(&[wm, wi, 1.2]) {
                0 => {
                    let r = self.matching(budget, 1, &mut |g, b| if b >= 4 { g.value_block(t, b - 1, known) } else { g.value(t, 1, known) });
                    if let Some(e) = r {
                        return e;
                    }
                }
                1 => {
                    let (hoist, c) = (std::mem::replace(&mut self.hoist, false), self.cond(1));
                    self.hit(K::If);
                    let a = self.value_block(t, budget / 2, known);
                    let b = self.value_block(t, budget / 2 - 1, known);
                    self.hoist = hoist;
                    let E::Blk(a) = a else { unreachable!() };
                    return E::If(c.bx(), a, Some(b.bx()));
                }
                _ => {}
            }
        }
        self.gen(t, d, known).e
    }
    fn value_block(&mut self, t: Ty, budget: i32, known: bool) -> E {
        self.hit(K::Block);
        E::Blk(self.block(budget, Some((t, known))))
    }
    /// A result in return position.
    fn result(&mut self, budget: i32, early: bool) -> E {
        let t = self.ret;
        if t.is_ref() || self.w.has_lt(t) {
            let a: Vec<u16> = if self.ctor {
                vec![]
            } else if self.w.func(self.cur).recv != Recv::None {
                vec![0]
            } else {
                (0..self.locals.len()).filter(|&i| self.locals[i].param && self.locals[i].ty.is_ref()).map(|i| i as u16).collect()
            };
            self.allow = Some(a);
            self.early = early;
            let e = if t.is_ref() { self.gen(t, 1, true).e } else { self.value(t, 1, true) };
            self.allow = None;
            self.early = false;
            return e;
        }
        self.value(t, budget, true)
    }
    fn can_return(&self) -> bool {
        // Inside loops, `self` may be borrowed by something outside.
        !self.x.no_return && (!self.ret.is_ref() || self.locals.iter().all(|l| !l.param || l.fz == 0 && l.ro == 0))
    }

    // ---- statements ----

    /// Statements using about `budget` lines including the tail, if one is wanted.
    fn block(&mut self, budget: i32, tail: Option<(Ty, bool)>) -> Block {
        let n0 = self.locals.len();
        let hoist = std::mem::replace(&mut self.hoist, true);
        self.first = true;
        let pre = std::mem::take(&mut self.pre);
        let mut b = Block::default();
        let mut left = budget;
        let reserve = tail.is_some() as i32;
        let mut n = 0;
        while left > reserve || (n == 0 && tail.is_none()) {
            let k = b.stmts.len();
            let more = self.stmt(left - reserve, &mut b.stmts);
            let part = Block { stmts: b.stmts[k..].to_vec(), tail: None };
            left -= self.measure(&part, 8).max(1);
            n += 1;
            if !more {
                break;
            }
        }
        if let Some((t, known)) = tail {
            let (h, below) = (self.hoist, self.below);
            if t.is_ref() {
                self.below = n0;
            }
            let e = self.gen(t, 2, known).e;
            self.below = below;
            self.hoist = h;
            b.stmts.append(&mut self.pre);
            b.tail = Some(e.bx());
        }
        self.pre = pre;
        self.hoist = hoist;
        self.locals.truncate(n0);
        b
    }

    fn declare(&mut self, t: Ty, x: X, out: &mut Vec<St>, mutable: bool) {
        // Reference results tied to a temporary cannot outlive the statement.
        let temp = x.org.contains(&TEMP);
        let name = self.fresh_name();
        let m = mutable || !t.is_ref() && self.rng.pct(match t {
            Ty::Adt(_) => 35,
            _ => 12,
        });
        let ann = if self.rng.pct(5) && !self.w.has_lt(t) { Some(leak(self.ty(t, ""))) } else { None };
        out.append(&mut self.pre);
        out.push(St::Let(if m { leak(format!("mut {name}")) } else { name }, ann, Some(x.e)));
        let i = self.push(name, t, m);
        let l = &mut self.locals[i];
        if let Ty::P(_) = t {
            if !m {
                l.iv = x.iv;
            } else if self.w.cfg.extras() {
                // The initial value may be outside, e.g. `i64::MAX`. Without the options the fix would change the frozen inputs.
                l.iv = l.iv.join(x.iv);
            }
        }
        l.org = x.org;
        l.org.retain(|&o| o != TEMP);
        l.excl = x.excl;
        l.dead = temp;
    }

    /// Any call; returns the result type.
    fn any_call(&mut self, d: i32, unit: bool) -> R<(X, Ty)> {
        let w = self.w;
        let ok = |f: &Func| (f.ret == Ty::Unit) == unit || unit && f.recv == Recv::Mut && !w.has_lt(f.ret);
        if !unit && self.rng.pct(35) {
            if let Some(x) = self.chain(|_| true, d) {
                return Some(x);
            }
        }
        let ms = self.methods(ok);
        let (wm, wc) = (self.want(K::Method) * 2.4, self.want(K::Call));
        if !ms.is_empty() && self.rng.weighted(&[wm, wc]) == 0 {
            let (q, f) = self.choose_method(&ms);
            return Some((self.call_method(q, f, d), w.func(f).ret));
        }
        let f = self.find_call(ok)?;
        Some((self.call_fn(f, d), w.func(f).ret))
    }

    /// Appends one statement; false if it ends the block.
    fn stmt(&mut self, budget: i32, out: &mut Vec<St>) -> bool {
        // Comments and blank lines, as far as the program is short of them.
        let code = self.code_lines as f64 + 20.0;
        if (self.blanks as f64) < code * if self.w.real() { 0.13 } else { 0.10 } && !self.first && self.rng.pct(35) {
            self.blanks += 1;
            out.push(St::Blank);
        }
        if (self.comments as f64) < code * 0.43 && self.rng.pct(35) {
            self.comments += 1;
            let n = self.rng.range(3, 9) as usize;
            out.push(St::Com(leak(format!("// {}.", names::sentence(&mut self.rng, n)))));
        }
        self.first = false;
        self.hoist = true;
        if self.w.cfg.extras() && self.extra_stmt(budget, out) {
            return true;
        }
        // Weights are statements wanted per line, corrected by the feedback.
        let big = budget >= 4;
        let in_loop = !self.loops.is_empty();
        let loops = self.mult < 2000 && self.spent + self.mult * 64 < self.cap;
        let deep = self.loops.len();
        let w = [
            3.0,                                                              // 0 let = call
            1.2,                                                              // 1 let = expression
            2.0 * self.want(K::Method).min(2.0),                              // 2 call statement
            2.2 * self.want(K::Assign),                                       // 3 assignment
            1.2 * self.want(K::OpAssign),                                     // 4 op=
            if budget >= 3 && self.can_return() { 8.0 * self.want(K::Return) } else { 0.0 }, // 5 if … { return }
            if big { 9.0 * self.want(K::If) } else { 0.0 },                   // 6 if [else]
            if big { 6.0 * self.want(K::IfLet) } else { 0.0 },                // 7 if let
            if big { 14.0 * self.want(K::Match) } else { 0.0 },                // 8 match
            if big && self.can_return() { 4.0 * self.want(K::Match) } else { 0.0 }, // 9 let = match … return
            if big && loops && deep < 3 { 5.0 * self.want(K::For) } else { 0.0 }, // 10 for
            if budget >= 5 && loops && deep < 3 { 1.5 * self.want(K::While) } else { 0.0 }, // 11 while
            if budget >= 5 && loops && deep < 3 { 0.3 * self.want(K::Loop) } else { 0.0 }, // 12 loop
            0.35,                                                             // 13 destructuring let
            0.25,                                                             // 14 static mut, raw pointers
            if in_loop && budget >= 3 { 0.8 } else { 0.0 },                   // 15 if … { break }
        ];
        for _ in 0..5 {
            let k = self.rng.weighted(&w);
            if let Some(more) = self.stmt_kind(k, budget, out) {
                return more;
            }
            // What a failed attempt hoisted is valid by itself.
            out.append(&mut self.pre);
        }
        let t = Ty::P(self.prim());
        let x = self.gen(t, 2, false);
        self.declare(t, x, out, false);
        true
    }

    fn stmt_kind(&mut self, k: usize, budget: i32, out: &mut Vec<St>) -> R<bool> {
        let ex = |g: &mut Self, out: &mut Vec<St>, e: E, semi: bool| {
            out.append(&mut g.pre);
            out.push(St::Ex(e, semi));
        };
        match k {
            0 => {
                let (x, t) = self.any_call(2, false)?;
                self.declare(t, x, out, false);
            }
            1 => {
                let near = &self.w.mods[self.m as usize].adts_near;
                let t = match self.rng.below(10) {
                    0..=1 if !self.w.func(self.cur).x.near.is_empty() && self.level < 100 => {
                        let v = &self.w.func(self.cur).x.near;
                        let t = v[self.rng.below(v.len())];
                        if !self.can(t) {
                            return None;
                        }
                        t
                    }
                    0..=3 if !near.is_empty() => Ty::Adt(near[self.rng.zipf(near.len())]),
                    4 => Ty::Tup(Box::leak(Box::new([Ty::P(self.prim()), Ty::P(self.prim())]))),
                    _ => Ty::P(self.prim()),
                };
                if budget >= 5 && !self.w.has_lt(t) && self.rng.pct(35) {
                    let b = budget.min(self.rng.range(4, 14) as i32);
                    let e = self.value(t, b, false);
                    self.declare(t, X { iv: self.inv(t), ..val(e) }, out, false);
                } else if self.rng.pct(20) {
                    // An accumulator with room for `+=` in loops.
                    let p = self.rng.pick(&[P::U32, P::Usize, P::U64, P::I64]);
                    let x = self.int_lit(p, false, 100);
                    let ann = !matches!(p, P::Usize);
                    let (e, ann) = if ann && self.rng.pct(50) { (x.e, Some(p.name())) } else { (E::A(leak(format!("{}{}", match &x.e { E::A(s) => *s, _ => "1" }, p.name()))), None) };
                    let name = self.fresh_name();
                    out.append(&mut self.pre);
                    out.push(St::Let(leak(format!("mut {name}")), ann, Some(e)));
                    let i = self.push(name, Ty::P(p), true);
                    let l = &mut self.locals[i];
                    l.top = Iv(p.inv().0.max(-100_000), p.inv().1.min(100_000));
                    l.head = 1 << 30;
                    l.iv = Iv(l.top.0, l.top.1 + l.head);
                } else {
                    let x = match t {
                        Ty::P(p) if p.is_int() => self.num(p, 3, false),
                        _ => self.gen(t, 2, false),
                    };
                    self.declare(t, x, out, false);
                }
            }
            2 => {
                let (x, t) = self.any_call(2, true)?;
                let _ = t;
                ex(self, out, x.e, true);
            }
            3 => {
                let q = self.find(20, |g, q| {
                    g.mutable(q) && !g.w.has_lt(q.ty) && (q.n > 0 || !matches!(q.ty, Ty::Adt(_)) || g.locals[q.l as usize].uses > 0)
                })?;
                if let Ty::Arr(e, n) = q.ty {
                    let x = self.gen(*e, 2, true);
                    if !self.mutable(&q) || !self.usable(q.l as usize) {
                        return None;
                    }
                    let p = self.place(&q, false);
                    let held = self.base_hold(&q);
                    self.hold(&held);
                    let i = self.idx(n, None, 1);
                    self.release(&held);
                    self.write(q.l as usize);
                    self.hit(K::Index);
                    self.hit(K::Assign);
                    ex(self, out, E::Asg("=", E::I(p.bx(), i.bx()).bx(), x.e.bx()), true);
                    return Some(true);
                }
                let whole = q.n == 0 && !q.deref;
                let x = match q.ty {
                    Ty::P(p) if p.is_int() => {
                        let x = self.num(p, 2, true);
                        let top = if whole { self.locals[q.l as usize].top } else { p.inv() };
                        self.fit(p, x, top)
                    }
                    t => {
                        if budget >= 6 && self.rng.pct(15) {
                            val(self.value(t, budget.min(10), true))
                        } else {
                            self.gen(t, 2, true)
                        }
                    }
                };
                // The value may have hoisted or killed something.
                if !self.mutable(&q) || self.locals[q.l as usize].dead {
                    let t = q.ty;
                    self.declare(t, X { iv: self.inv(t), ..val(x.e) }, out, false);
                    return Some(true);
                }
                let p = self.place(&q, true);
                if format!("{p:?}") == format!("{:?}", x.e) {
                    return None;
                }
                self.write(q.l as usize);
                self.hit(K::Assign);
                ex(self, out, E::Asg("=", p.bx(), x.e.bx()), true);
            }
            4 => return self.op_assign(out),
            5 => {
                let c = self.cond(2);
                self.hit(K::If);
                let pre = std::mem::take(&mut self.pre);
                let n0 = self.locals.len();
                self.hit(K::Return);
                let v = if self.ret == Ty::Unit { None } else { Some(self.result(1, true).bx()) };
                let mut stmts = std::mem::replace(&mut self.pre, pre);
                self.locals.truncate(n0);
                stmts.push(St::Ex(E::Ret(v), true));
                ex(self, out, E::If(c.bx(), Block { stmts, tail: None }, None), false);
            }
            6 => {
                let c = self.cond(2);
                self.hit(K::If);
                let b = budget.min(self.rng.range(4, 24) as i32);
                let els = b >= 5 && self.rng.pct(40);
                let t = self.block(if els { b / 2 - 1 } else { b - 2 }, None);
                let f = els.then(|| {
                    if b >= 9 && self.rng.pct(25) {
                        let hoist = std::mem::replace(&mut self.hoist, false);
                        let c = self.cond(1);
                        self.hoist = hoist;
                        self.hit(K::If);
                        self.hit(K::Block);
                        let x = self.block(b / 4 - 1, None);
                        let y = self.block(b / 4 - 1, None);
                        E::If(c.bx(), x, Some(E::Blk(y).bx())).bx()
                    } else {
                        self.hit(K::Block);
                        E::Blk(self.block(b / 2 - 1, None)).bx()
                    }
                });
                ex(self, out, E::If(c.bx(), t, f), false);
            }
            7 => {
                let (s, t, mode) = self.scrutinee(1, true)?;
                let Ty::Adt(a) = t else { return None };
                self.hit(K::IfLet);
                let n0 = self.locals.len();
                let ad = self.w.adt(a);
                let v = (0..4).map(|_| self.rng.below(ad.variants.len())).find(|&v| !ad.variants[v].fields.is_empty()).unwrap_or(0);
                let mut p = String::new();
                self.pat_variant(a, v, 1, &mode, true, &mut p);
                let b = budget.min(self.rng.range(4, 14) as i32);
                let els = b >= 6 && self.rng.pct(25);
                let t = self.block(if els { b / 2 } else { b - 2 }, None);
                self.locals.truncate(n0);
                let f = els.then(|| {
                    self.hit(K::Block);
                    E::Blk(self.block(b / 2 - 2, None)).bx()
                });
                ex(self, out, E::If(E::Let(leak(p), s.bx()).bx(), t, f), false);
            }
            8 => {
                let b = budget.min(self.rng.range(6, 60) as i32);
                let e = self.matching(b, 2, &mut |g, b| {
                    if b <= 2 && g.want(K::Block) < 1.0 {
                        // `=> x = e,` and `=> f(),` without a block.
                        let mut v = vec![];
                        g.hoist = false;
                        let n = g.locals.len();
                        // Statements collect `pre`; the outer statement's must stay outside the arm.
                        let pre = std::mem::take(&mut g.pre);
                        let r = if g.rng.pct(60) { g.stmt_kind(3, 1, &mut v) } else { g.op_assign(&mut v) };
                        g.hoist = false;
                        v.append(&mut g.pre);
                        g.pre = pre;
                        g.locals.truncate(n);
                        match (r, v.pop()) {
                            (Some(_), Some(St::Ex(e, _))) if v.is_empty() => return e,
                            (_, Some(s)) => {
                                v.push(s);
                                g.hit(K::Block);
                                return E::Blk(Block { stmts: v, tail: None });
                            }
                            _ => {
                                g.hit(K::Block);
                                return E::Blk(Block::default());
                            }
                        }
                    }
                    g.hit(K::Block);
                    E::Blk(g.block((b - 2).max(1), None))
                })?;
                ex(self, out, e, false);
            }
            9 => {
                // The desugared `?`: one variant carries on, the others return.
                let (s, t, mode) = self.scrutinee(2, true)?;
                let Ty::Adt(a) = t else { return None };
                self.hit(K::Match);
                let ad = self.w.adt(a);
                let want = (0..6).map(|_| self.rng.below(ad.variants.len())).find(|&v| ad.variants[v].fields.iter().any(|f| !matches!(f.ty, Ty::Ptr(_) | Ty::Arr(..))));
                let v = want?;
                let vr = &ad.variants[v];
                let fi = vr.fields.iter().position(|f| !matches!(f.ty, Ty::Ptr(_) | Ty::Arr(..))).unwrap();
                let fty = vr.fields[fi].ty;
                let path = self.path(Item::Variant(a, v as u16));
                let n0 = self.locals.len();
                let name = self.fresh_name();
                let pat = if vr.shape == Shape::Tuple {
                    let mut p = format!("{path}({}{name}", "_, ".repeat(fi));
                    if fi + 1 < vr.fields.len() {
                        p += ", ..";
                    }
                    p + ")"
                } else {
                    let f = vr.fields[fi].name;
                    let b = if f == name { name.to_string() } else { format!("{f}: {name}") };
                    format!("{path} {{ {b}{} }}", if vr.fields.len() > 1 { ", .." } else { "" })
                };
                let (org, by_ref) = match &mode {
                    Mode::Val(o) => (o.clone(), None),
                    Mode::Ref(o, m) => (o.clone(), Some(*m)),
                };
                let hoist = std::mem::replace(&mut self.hoist, false);
                self.hit(K::Path);
                // Copy small payloads out of a reference.
                let (body, ty, org, excl) = match by_ref {
                    None => (E::A(name), fty, if self.w.has_lt(fty) { org } else { vec![] }, false),
                    Some(_) if !self.w.has_lt(fty) && (matches!(fty, Ty::P(_)) || self.rng.pct(40)) => {
                        self.hit(K::Deref);
                        (E::U("*", E::A(name).bx()), fty, vec![], false)
                    }
                    Some(m) => (E::A(name), if m { Ty::Mut(lt(fty)) } else { Ty::Ref(lt(fty)) }, org, m),
                };
                let mut arms = vec![Arm { pat: leak(pat), guard: None, body }];
                let others: Vec<usize> = (0..ad.variants.len()).filter(|&x| x != v).collect();
                let name_all = others.len() <= 3 && self.rng.pct(50) && others.len() > 0;
                for i in 0..if name_all { others.len() } else { (!others.is_empty()) as usize } {
                    let mut p = String::new();
                    if name_all {
                        self.pat_variant(a, others[i], 0, &mode, false, &mut p);
                    } else {
                        p.push('_');
                    }
                    self.hit(K::Return);
                    let r = if self.loops.last() == Some(&LoopKind::For) && self.rng.pct(20) {
                        E::Cont("")
                    } else {
                        E::Ret(if self.ret == Ty::Unit { None } else { Some(self.result(1, true).bx()) })
                    };
                    self.locals.truncate(n0);
                    arms.push(Arm { pat: leak(p), guard: None, body: r });
                }
                self.hoist = hoist;
                let x = X { e: E::Match(s.bx(), arms), iv: self.inv(ty), org, excl };
                self.declare(ty, x, out, false);
            }
            10 => return self.for_loop(budget, out),
            11 | 12 => return self.while_loop(k == 12, budget, out),
            13 => {
                let q = self.find(20, |g, q| match q.ty {
                    Ty::Tup(_) => true,
                    Ty::Adt(a) => !g.w.adt(a).is_enum && g.w.adt(a).variants[0].shape != Shape::Unit && g.w.adt(a).fields().iter().all(|f| g.sees(q.ty, f)),
                    _ => false,
                })?;
                let x = self.copy_of(&q);
                let mode = Mode::Val(x.org.clone());
                let mut p = String::new();
                out.append(&mut self.pre);
                self.pat(q.ty, 1, &mode, false, &mut p);
                out.push(St::Let(leak(p), None, Some(x.e)));
            }
            14 => return self.raw(out),
            _ => {
                let c = self.cond(1);
                self.hit(K::If);
                self.hit(K::Other);
                let e = if self.loops.last() == Some(&LoopKind::For) && self.rng.pct(60) { E::Cont("") } else { E::Brk("", None) };
                ex(self, out, E::If(c.bx(), Block { stmts: vec![St::Ex(e, true)], tail: None }, None), false);
            }
        }
        Some(true)
    }

    fn op_assign(&mut self, out: &mut Vec<St>) -> R<bool> {
        // `+=` on an accumulator, or a bit operation on a type without bounds.
        let q = self.find(30, |g, q| {
            let l = &g.locals[q.l as usize];
            g.mutable(q) && match q.ty {
                Ty::P(p) if q.n == 0 && !q.deref && l.head > 0 => p.is_int(),
                Ty::P(p) => matches!(p, P::U64 | P::U8 | P::U16 | P::Bool),
                _ => false,
            }
        })?;
        let Ty::P(p) = q.ty else { return None };
        let li = q.l as usize;
        let (op, x) = if self.locals[li].head > 0 && q.n == 0 && !q.deref {
            let rel = (self.mult / self.locals[li].mult).max(1) as i128;
            let max = (self.locals[li].head / rel).min(100_000);
            if max < 1 {
                return None;
            }
            let x = self.num(p, 2, true);
            let x = self.fit(p, x, Iv(0, max));
            self.locals[li].head -= x.iv.1.max(0) * rel;
            ("+=", x)
        } else if p == P::Bool {
            (self.rng.pick(&["|=", "&=", "^="]), self.gen(Ty::P(p), 1, true))
        } else {
            match self.rng.below(5) {
                0 => {
                    let k = self.rng.range(1, 5);
                    (self.rng.pick(&["<<=", ">>="]), val(self.lit(k.to_string())))
                }
                1 => {
                    let k = self.rng.range(2, 9);
                    (self.rng.pick(&["/=", "%="]), val(self.lit(k.to_string())))
                }
                _ => (self.rng.pick(&["|=", "&=", "^=", "^="]), self.num(p, 2, true)),
            }
        };
        if !self.mutable(&q) || self.locals[li].dead {
            let t = q.ty;
            self.declare(t, X { iv: p.full(), ..val(x.e) }, out, false);
            self.locals.last_mut().unwrap().dead = true;
            return Some(true);
        }
        let e = self.place(&q, true);
        self.write(li);
        self.hit(K::OpAssign);
        out.append(&mut self.pre);
        out.push(St::Ex(E::Asg(op, e.bx(), x.e.bx()), true));
        Some(true)
    }

    fn raw(&mut self, out: &mut Vec<St>) -> R<bool> {
        let md = &self.w.mods[self.m as usize];
        let v: Vec<ConstId> = md.consts.iter().copied().filter(|&c| self.w.konst(c).is_mut).collect();
        if !v.is_empty() && self.rng.pct(60) {
            let c = v[self.rng.below(v.len())];
            let Ty::P(p) = self.w.konst(c).ty else { return None };
            let s = self.path(Item::Const(c));
            let a = self.apath(s);
            let b = self.apath(s);
            let k = self.int_lit(p, false, 9);
            let e = self.meth(b, "wrapping_add", vec![k.e]);
            let x = self.fit(p, int(e, p.full()), p.inv());
            self.hit(K::Assign);
            self.hit(K::Other);
            out.push(St::Ex(E::Unsafe(Block { stmts: vec![St::Ex(E::Asg("=", a.bx(), x.e.bx()), true)], tail: None }), false));
            return Some(true);
        }
        let q = self.find(20, |_, q| matches!(q.ty, Ty::Ptr(_)) && !(q.deref && q.n == 0))?;
        let Ty::Ptr(t) = q.ty else { return None };
        let e = self.place(&q, false);
        let c = self.meth(e.clone(), "is_null", vec![]);
        self.hit(K::If);
        self.hit(K::Block);
        self.hit(K::Other);
        self.hit(K::Deref);
        self.hit(K::Path);
        let zero = self.gen(*t, 0, false);
        let inner = if self.rng.pct(50) {
            let k = self.rng.range(0, 63);
            let k = self.lit(k.to_string());
            self.meth(e, "add", vec![k])
        } else {
            e
        };
        let r = E::Unsafe(blk1(E::U("*", inner.bx())));
        let x = E::If(c.bx(), blk1(zero.e), Some(E::Blk(blk1(r)).bx()));
        self.declare(*t, X { iv: self.inv(*t), ..val(x) }, out, false);
        Some(true)
    }

    /// Runs `f` as a loop body executed `n` times.
    fn in_loop<T>(&mut self, kind: LoopKind, n: u64, f: impl FnOnce(&mut Self) -> T) -> T {
        // References from outside: either give them up, or keep what they point to unchanged in the loop.
        let mut held = vec![];
        for i in 0..self.locals.len() {
            if self.locals[i].dead || self.locals[i].org.is_empty() || self.locals[i].param {
                continue;
            }
            let shared = self.locals[i].org.iter().all(|&o| matches!(self.locals[o as usize].ty, Ty::Ref(_) | Ty::Str | Ty::Slice(_)));
            if shared && !self.locals[i].excl {
                continue;
            }
            if self.rng.pct(60) {
                self.locals[i].dead = true;
            } else {
                let x = X { e: E::A(""), iv: Iv(0, 0), org: self.locals[i].org.clone(), excl: self.locals[i].excl };
                self.hold(&x);
                held.push(x);
            }
        }
        self.loops.push(kind);
        let m = self.mult;
        self.mult *= n;
        let r = f(self);
        self.mult = m;
        self.loops.pop();
        for x in held {
            self.release(&x);
        }
        r
    }

    fn for_loop(&mut self, budget: i32, out: &mut Vec<St>) -> R<bool> {
        let room = ((self.cap - self.spent.min(self.cap)) / (self.mult * budget.min(12) as u64 * 6)).clamp(2, 64);
        let body = budget.min(self.rng.range(4, 20) as i32) - 2;
        let (hi, n, idx): (E, u64, Option<u16>);
        let mut lo = 0i64;
        let mut iv = Iv(0, 0);
        let q = self.find(20, |g, q| matches!(q.ty, Ty::Slice(_)) && q.n == 0 && g.mult * 64 < 5000 || matches!(q.ty, Ty::Arr(..)));
        self.hit(K::For);
        match q {
            Some(q) if self.rng.pct(75) && room >= 16 => {
                let e = self.place(&q, false);
                hi = self.meth(e, "len", vec![]);
                n = match q.ty {
                    Ty::Arr(_, n) => n as u64,
                    _ => 64,
                };
                iv = Iv(0, n as i128 - 1);
                idx = matches!(q.ty, Ty::Slice(_)).then_some(q.l);
            }
            _ => {
                let top = self.rng.range(2, room.min(16) as i64);
                lo = if self.rng.pct(20) { 1 } else { 0 };
                hi = self.lit(top.to_string());
                n = top as u64;
                if lo == 1 {
                    iv.0 = 1;
                }
                iv.1 = top as i128;
                idx = None;
            }
        }
        let incl = lo == 1 && self.rng.pct(50);
        if idx.is_none() && !incl && q.is_none() {
            iv.1 -= 1;
        }
        let l = self.lit(lo.to_string());
        let n0 = self.locals.len();
        let name = if self.rng.pct(30) && !self.locals.iter().any(|l| l.name == "i" && !l.dead) { "i" } else { self.fresh_name() };
        let b = self.in_loop(LoopKind::For, n, |g| {
            let i = g.push(name, Ty::P(P::Usize), false);
            g.locals[i].iv = iv;
            g.locals[i].idx_of = idx;
            // The slice itself must stay the same one.
            g.block(body, None)
        });
        self.locals.truncate(n0);
        out.append(&mut self.pre);
        // The variable's type must not depend on the body.
        let hi = match hi {
            E::A(s) => E::A(leak(format!("{s}usize"))),
            e => e,
        };
        out.push(St::Ex(E::For("", name, l.bx(), hi.bx(), incl, b), false));
        Some(true)
    }

    fn while_loop(&mut self, plain: bool, budget: i32, out: &mut Vec<St>) -> R<bool> {
        let n = self.rng.range(2, 12);
        let p = self.rng.pick(&[P::Usize, P::U32, P::I32]);
        let name = self.fresh_name();
        out.append(&mut self.pre);
        let zero = self.lit(format!("0{}", p.name()));
        out.push(St::Let(leak(format!("mut {name}")), None, Some(zero)));
        let i = self.push(name, Ty::P(p), false);
        self.locals[i].iv = Iv(0, n as i128);
        // Keeps the body from shadowing it, since the increment follows.
        self.locals[i].ro = 1;
        let body = budget.min(self.rng.range(5, 16) as i32) - 4;
        self.hit(if plain { K::Loop } else { K::While });
        self.hit(K::OpAssign);
        self.hit(K::Cmp);
        for _ in 0..2 {
            self.hit(K::Path);
            self.hit(K::Lit);
        }
        let mut b = self.in_loop(if plain { LoopKind::Loop } else { LoopKind::While }, n as u64, |g| g.block(body.max(1), None));
        self.locals[i].ro = 0;
        let step = St::Ex(E::Asg("+=", E::A(name).bx(), E::A("1").bx()), true);
        let lim = E::A(leak(n.to_string()));
        if plain {
            self.hit(K::If);
            self.hit(K::Other);
            let brk = E::If(E::B(">=", E::A(name).bx(), lim.bx()).bx(), Block { stmts: vec![St::Ex(E::Brk("", None), true)], tail: None }, None);
            b.stmts.insert(0, St::Ex(brk, false));
            b.stmts.insert(1, step);
            out.push(St::Ex(E::Loop("", b), false));
        } else {
            b.stmts.push(step);
            let c = E::B("<", E::A(name).bx(), lim.bx());
            out.push(St::Ex(E::While("", c.bx(), b), false));
        }
        Some(true)
    }

    // ---- whole fns ----

    fn start(&mut self, level: u8, ctor: bool, this: Option<AdtId>, ret: Ty, cap: u64) {
        self.locals.clear();
        self.level = level;
        self.ctor = ctor;
        self.this = this;
        self.ret = ret;
        self.spent = 0;
        self.cap = cap;
        self.mult = 1;
        self.loops.clear();
        self.pre.clear();
        self.allow = None;
        self.below = usize::MAX;
        self.early = false;
        self.hoist = false;
        self.first = true;
    }
    fn prim(&mut self) -> P {
        self.w.prim(&mut self.rng, self.m)
    }

    pub fn function(&mut self, f: FnId) -> String {
        self.extra_items();
        let fu = self.w.func(f);
        let cap = [400u64, 1500, 6000, 20_000, 60_000, 150_000][fu.level as usize] + 40 * fu.lines as u64;
        self.cur = f;
        self.start(fu.level, fu.ctor, fu.of, fu.ret, cap);
        let nested = fu.of.is_some_and(|a| self.w.adt(a).lifetime);
        let mut sig = format!("{}{}fn {}{}(", fu.vis, if fu.unsafe_ { "unsafe " } else { "" }, fu.name, if !fu.tick_a { "" } else if nested { "<'b>" } else { "<'a>" });
        let (gens, wher) = self.generics(&fu.x.own, fu.x.where_, if fu.of.is_some() { "    " } else { "" });
        if fu.x.tr.is_some() || fu.x.abs || fu.of.is_some_and(|a| self.w.adt(a).g.kind == Kind::Stand) {
            sig = format!("fn {}(", fu.name);
        } else if !gens.is_empty() {
            sig.insert_str(sig.len() - 1, &gens);
        }
        let mut ps: Vec<String> = vec![];
        if fu.recv != Recv::None {
            let t = Ty::Adt(fu.of.unwrap());
            let (s, ty) = match fu.recv {
                Recv::Ref => ("&self", Ty::Ref(lt(t))),
                Recv::Mut => ("&mut self", Ty::Mut(lt(t))),
                _ if !fu.x.abs && self.rng.pct(20) => ("mut self", t),
                _ => ("self", t),
            };
            ps.push(s.into());
            let i = self.push("self", ty, s == "mut self");
            self.locals[i].param = true;
            self.locals[i].org = if ty.is_ref() || self.w.has_lt(ty) { vec![i as u16] } else { vec![] };
        }
        let lt_a = if !fu.tick_a { "" } else if nested { "'b " } else { "'a " };
        for p in &fu.params {
            let t = self.ty(p.ty, lt_a);
            let m = !p.ty.is_ref() && !self.w.has_lt(p.ty) && !fu.ctor && self.rng.pct(6) && !self.w.open(p.ty) && !fu.x.abs;
            ps.push(format!("{}{}: {t}", if m { "mut " } else { "" }, p.name));
            let i = self.push(p.name, p.ty, m);
            self.locals[i].param = true;
            if self.w.has_lt(p.ty) {
                self.locals[i].org = vec![i as u16];
            }
        }
        self.proj = fu.x.item;
        let ret = if fu.ret == Ty::Unit {
            String::new()
        } else if fu.ctor && self.w.has_lt(fu.ret) {
            // Naming the type would need the lifetime.
            " -> Self".into()
        } else { format!(" -> {}", self.ty(fu.ret, lt_a)) };
        self.proj = None;
        let ind = if fu.of.is_some() { 4 } else { 0 };
        let one = ps.join(", ");
        if sig.len() + one.len() + ret.len() + ind + 3 <= 100 {
            sig += &one;
        } else {
            for p in &ps {
                sig += &format!("\n{:1$}{p},", "", ind + 4);
            }
            sig += &format!("\n{:1$}", "", ind);
        }
        if fu.x.abs {
            self.code_lines += lines_of(&sig) + 1;
            return format!("{sig}){ret};\n");
        }
        sig += &format!("){ret}{}", if wher.is_empty() { " " } else { &wher });
        let mut out = sig;
        if fu.lines <= 1 && fu.ret == Ty::Unit {
            out.push_str("{}\n");
            return out;
        }
        out.push('{');
        let start = out.len();
        // Lines that earlier fns took too many are saved here.
        let save = if fu.lines > 5 { self.debt.clamp(-(fu.lines as i32) / 2, fu.lines as i32 / 2) } else { 0 };
        self.debt -= save;
        let goal = fu.lines as i32 - save;
        let mut left = goal - 2;
        if fu.ctor {
            self.ctor_body(fu, &mut out, ind + 4);
        } else {
            // A small fn is often one expression.
            let whole = fu.ret != Ty::Unit && left <= 12 && self.rng.pct(if left <= 1 { 100 } else { 45 });
            let tail = if fu.ret == Ty::Unit { 0 } else if left > 12 { self.rng.range(1, 6) as i32 } else { 1 };
            let mut stmts = vec![];
            while !whole && left > tail {
                self.stmt(left - tail, &mut stmts);
                left -= self.flush(&mut stmts, &mut out, ind + 4);
            }
            if fu.ret != Ty::Unit {
                self.hoist = true;
                let e = self.result(left.max(1), false);
                stmts.append(&mut self.pre);
                if self.rng.pct(3) {
                    self.hit(K::Return);
                    stmts.push(St::Ex(E::Ret(Some(e.bx())), true));
                } else {
                    stmts.push(St::Ex(e, false));
                }
            } else if out.len() == start && stmts.is_empty() {
                self.stmt(1, &mut stmts);
            }
            self.flush(&mut stmts, &mut out, ind + 4);
        }
        out.push('\n');
        for _ in 0..ind {
            out.push(' ');
        }
        out.push_str("}\n");
        self.code_lines += 2 + lines_of(&out[..start]);
        if !fu.ctor {
            self.debt += lines_of(&out) as i32 - goal;
        }
        if !fu.ctor {
            // Constructors have a fixed estimate, because others read it during the same round.
            self.sh.cost[f as usize].store(self.spent + 3, Relaxed);
        }
        out
    }
    /// Prints the statements and returns the number of lines.
    fn flush(&mut self, stmts: &mut Vec<St>, out: &mut String, ind: usize) -> i32 {
        let from = out.len();
        let mut p = Printer { out };
        for s in stmts.drain(..) {
            // A final block-like expression without `;` prints like a statement.
            p.stmt(&s, ind);
        }
        let n = lines_of(&out[from..]);
        self.code_lines += n;
        n as i32
    }

    fn ctor_body(&mut self, fu: &Func, out: &mut String, ind: usize) {
        let a = fu.of.unwrap();
        let ad = self.w.adt(a);
        self.known = true;
        self.allow = Some(vec![]);
        let e = if ad.is_enum && ad.variants.len() > 1 {
            // Choose the variant from the first argument.
            let k = ad.variants.len().min(self.rng.range(2, 8) as usize);
            let p = Pl { l: 0, n: 0, path: [0; 2], deref: false, ty: fu.params[0].ty };
            let s = self.copy_of(&p);
            let l = self.lit(k.to_string());
            let s = self.b(K::Arith, "%", s.e, l);
            self.hit(K::Match);
            let first = self.rng.below(ad.variants.len() - k + 1);
            let arms = (0..k)
                .map(|i| {
                    self.known = true;
                    let x = self.build_variant(a, first + i, 1);
                    Arm { pat: if i + 1 == k { "_" } else { leak(i.to_string()) }, guard: None, body: x.e }
                })
                .collect();
            E::Match(s.bx(), arms)
        } else {
            self.build_variant(a, 0, 1).e
        };
        self.allow = None;
        let mut v = vec![St::Ex(e, false)];
        self.flush(&mut v, out, ind);
    }

    // ---- drivers ----

    /// Folds the parts of a value that are easily reached into `acc`.
    fn digest(&mut self, l: usize, acc: S, out: &mut Vec<St>, max: usize) {
        let mix = self.path(Item::Support("mix"));
        let w = self.w;
        let mut es: Vec<E> = vec![];
        let mut ps: Vec<Pl> = vec![];
        self.each_place(usize::MAX >> 1, |q| {
            if q.l as usize == l {
                ps.push(q)
            }
        });
        // Those that need no cast first.
        ps.sort_by_key(|q| q.ty != Ty::P(P::U64));
        for q in ps {
            if es.len() >= max {
                break;
            }
            let u = |g: &mut Self, e: E| {
                g.hit(K::Cast);
                E::C(e.bx(), "u64")
            };
            match q.ty {
                Ty::P(P::U64) => es.push(self.place(&q, true)),
                Ty::P(_) => {
                    let e = self.place(&q, true);
                    es.push(u(self, e));
                }
                Ty::Adt(a) if w.adt(a).all_unit() => {
                    let e = self.place(&q, true);
                    es.push(u(self, e));
                }
                Ty::Adt(a) if w.adt(a).is_enum => {
                    let s = self.place(&q, true);
                    self.hit(K::Match);
                    let mut arms = vec![];
                    let n = w.adt(a).variants.len();
                    for (i, v) in w.adt(a).variants.iter().enumerate().take(5) {
                        let path = self.path(Item::Variant(a, i as u16));
                        let j = v.fields.iter().position(|f| matches!(f.ty, Ty::P(_)));
                        let (pat, body) = match (v.shape, j) {
                            (Shape::Unit, _) => (path.to_string(), self.lit(i.to_string())),
                            (Shape::Tuple, None) => (format!("{path}(..)"), self.lit(i.to_string())),
                            (Shape::Named, None) => (format!("{path} {{ .. }}"), self.lit(i.to_string())),
                            (s, Some(j)) => {
                                let f = &v.fields[j];
                                let rest = if j + 1 < v.fields.len() { ", .." } else { "" };
                                let pat = if s == Shape::Tuple {
                                    format!("{path}({}x{rest})", "_, ".repeat(j))
                                } else {
                                    format!("{path} {{ {}: x{} }}", f.name, if v.fields.len() > 1 { ", .." } else { "" })
                                };
                                self.hit(K::Path);
                                (pat, u(self, E::A("x")))
                            }
                        };
                        arms.push(Arm { pat: leak(pat), guard: None, body });
                    }
                    if n > 5 {
                        let x = self.lit("99".into());
                        arms.push(Arm { pat: "_", guard: None, body: x });
                    }
                    es.push(E::Match(s.bx(), arms));
                }
                Ty::Str => {
                    let e = self.place(&q, true);
                    let e = self.meth(e, "len", vec![]);
                    es.push(u(self, e));
                }
                Ty::Slice(t) | Ty::Arr(t, _) if matches!(*t, Ty::P(_)) => {
                    let e = self.place(&q, false);
                    let z = self.lit("0".into());
                    self.hit(K::Index);
                    es.push(u(self, E::I(e.bx(), z.bx())));
                }
                _ => {}
            }
        }
        for e in es {
            self.callee(mix);
            self.hit(K::Path);
            self.hit(K::Path);
            self.hit(K::Assign);
            out.push(St::Ex(E::Asg("=", E::A(acc).bx(), E::Call(mix, vec![E::A(acc), e]).bx()), true));
        }
    }

    /// Statements that call `f` with fresh arguments.
    fn exercise(&mut self, f: FnId, acc: Option<S>, out: &mut Vec<St>) {
        let fu = self.w.func(f);
        self.hoist = true;
        let mut recv = None;
        let d = if self.w.real() { 0 } else { 1 };
        let x = if fu.recv != Recv::None {
            let t = Ty::Adt(fu.of.unwrap());
            // One value per type is enough for a compiler.
            let old = if self.w.real() { self.find(48, |g, q| q.ty == t && q.n == 0 && !q.deref && (fu.recv != Recv::Mut || g.mutable(q))) } else { None };
            let i = old.map_or_else(|| self.hoisted(t, fu.recv == Recv::Mut || self.w.real()), |q| q.l as usize);
            recv = Some(i);
            let p = Pl { l: i as u16, n: 0, path: [0; 2], deref: false, ty: t };
            self.call_method(p, f, d)
        } else {
            self.call_fn(f, d)
        };
        out.append(&mut self.pre);
        let Some(acc) = acc else {
            out.push(St::Ex(x.e, true));
            return;
        };
        if fu.ret == Ty::Unit {
            out.push(St::Ex(x.e, true));
        } else {
            let name = self.fresh_name();
            out.push(St::Let(name, None, Some(x.e)));
            let i = self.push(name, fu.ret, false);
            self.locals[i].org = x.org;
            self.locals[i].org.retain(|&o| o != TEMP);
            self.locals[i].excl = x.excl;
            self.digest(i, acc, out, 1);
        }
        if let (Some(i), Recv::Mut) = (recv, fu.recv) {
            self.digest(i, acc, out, 1);
        }
    }

    /// The fn that calls all others of the module that nothing else calls.
    pub fn drivers(&mut self, budget: u64) -> String {
        let md = &self.w.mods[self.m as usize];
        let mut own: Vec<FnId> = md.free.clone();
        for i in &md.impls {
            own.extend(i.fns.iter().copied());
        }
        if self.w.real() {
            own.extend(self.w.extra(self.m as usize));
            own = own.into_iter().flat_map(|f| self.w.targets(f)).collect();
        }
        let cost = |g: &Self, f: FnId| g.sh.cost[g.w.slot(f)].load(Relaxed);
        for i in (1..own.len()).rev() {
            own.swap(i, self.rng.below(i + 1));
        }
        // Uncalled fns first, then others, as far as time allows.
        own.sort_by_key(|&f| self.sh.called[f as usize].load(Relaxed));
        let uncalled = own.iter().filter(|&&f| !self.sh.called[f as usize].load(Relaxed)).count();
        let max = if self.w.real() { md.lines as usize / 300 + 1 } else { md.lines as usize / 110 + 2 };
        let mut run = vec![];
        let mut left = budget;
        let mut rest = vec![];
        for (i, &f) in own.iter().enumerate() {
            if run.len() < max && cost(self, f) <= left {
                left -= cost(self, f);
                run.push(f);
            } else if i < uncalled {
                rest.push(f);
            }
        }
        let mut out = String::from("pub fn run_all(seed: u64) {");
        self.start(100, false, None, Ty::Unit, u64::MAX);
        let i = self.push("seed", Ty::P(P::U64), false);
        self.locals[i].param = true;
        // `acc` is not offered as an operand: it would need care around `digest`.
        let mut v = vec![St::Let("mut acc", None, Some(E::A("seed")))];
        for (n, p, m) in [("small", P::U32, 1000), ("nth", P::Usize, 17), ("tiny", P::U8, 100)] {
            v.push(St::Let(n, None, Some(E::C(E::B("%", E::A("seed").bx(), E::A(leak(m.to_string())).bx()).bx(), p.name()))));
            let i = self.push(n, Ty::P(p), false);
            self.locals[i].iv = Iv(0, m - 1);
        }
        let base = self.locals.len();
        let each = |g: &mut Self, fs: &[FnId], acc: Option<S>, v: &mut Vec<St>, out: &mut String, ind: usize| {
            for &f in fs {
                g.exercise(f, acc, v);
                g.flush(v, out, ind);
                if g.locals.len() > base + if g.w.real() { 48 } else { 16 } {
                    // Bounds the bookkeeping. The names stay in scope in the output, which is just shadowing.
                    for l in &mut g.locals[base..] {
                        l.dead = true;
                    }
                }
            }
        };
        each(self, &run, Some("acc"), &mut v, &mut out, 4);
        self.flush(&mut v, &mut out, 4);
        for f in std::mem::take(&mut self.x.macros.runs) {
            out.push_str(&format!("\n    acc = crate::mix(acc, {f}(acc));"));
            self.code_lines += 1;
        }
        out.push_str("\n    crate::print_hex(acc);\n");
        for &c in &md.children {
            out.push_str(&format!("    self::{}::run_all(acc);\n", self.w.mods[c as usize].name));
        }
        if !rest.is_empty() {
            // Compiled, but not executed.
            out.push_str("    if crate::hide(0) != 0 {");
            each(self, &rest, None, &mut v, &mut out, 8);
            out.push_str("\n    }\n");
        }
        out.push_str("}\n");
        self.code_lines += 5 + md.children.len();
        out
    }
}
