//! Format strings: `format_args!` in bodies, the messages of panics, and `derive(Debug)`. The form is that of rustc: `fmt::Arguments` is a template (`fmt/mod.rs` of
//! the library says how it is encoded) and an array of `fmt::rt::Argument`, both of which are made here.
use super::*;

/// The traits, by their place in `KINDS`; then what is not a value to print but a width or a precision.
const KINDS: [La; 9] = [La::DISPLAY, La::DEBUG, La::LOWER_HEX, La::UPPER_HEX, La::OCTAL, La::BINARY, La::LOWER_EXP, La::UPPER_EXP, La::POINTER];
const COUNT: u8 = KINDS.len() as u8;
/// Flags of a placeholder without any.
const PLAIN: u32 = 0x6000_0020;
#[derive(Clone, Copy, PartialEq)]
enum Count { No, Is(u16), Arg(usize) }
enum Piece { Text(Vec<u8>), Arg { arg: usize, kind: u8, flags: u32, width: Count, prec: Count } }

/// A format string and the names it may use: those of its arguments and then those it takes from around it.
struct Parse<'a> { tk: u32, c: Vec<char>, i: usize, next: usize, given: usize, names: Vec<(String, usize)>, used: Vec<bool>, out: Vec<Piece>, all: &'a mut Vec<String> }
impl Parse<'_> {
    fn bad(&self, m: &str) -> ! { fail(self.tk, format!("invalid format string: {m}")) }
    fn at(&self, n: usize) -> char { self.c.get(self.i + n).copied().unwrap_or('\0') }
    fn eat(&mut self, c: char) -> bool { let r = self.at(0) == c && self.i < self.c.len(); self.i += r as usize; r }
    fn spaces(&mut self) { while self.at(0).is_whitespace() { self.i += 1; } }
    fn text(&mut self, c: char) { let mut b = [0; 4]; let s = c.encode_utf8(&mut b).as_bytes(); if let Some(Piece::Text(l)) = self.out.last_mut() { l.extend(s); } else { self.out.push(Piece::Text(s.to_vec())); } }
    fn int(&mut self) -> Option<usize> {
        let i = self.i;
        let mut n = 0usize;
        while let Some(d) = self.at(0).to_digit(10) { n = n * 10 + d as usize; if n > 65535 { self.bad("integer is too large"); } self.i += 1; }
        (self.i > i).then_some(n)
    }
    fn word(&mut self) -> Option<String> {
        let s: String = self.c[self.i..].iter().collect();
        if !crate::unicode::first(s.as_bytes()).is_some_and(|c| crate::unicode::starts(c.0)) && !s.starts_with('_') { return None; }
        let s = &s[..crate::unicode::more(s.as_bytes())];
        if s == "_" { self.bad("invalid argument name `_`"); }
        self.i += s.chars().count();
        if s == "r" && self.at(0) == '#' { self.bad("raw identifiers are not supported"); }
        Some(crate::unicode::nfc(s).unwrap_or(s.to_string()))
    }
    fn position(&mut self, n: usize) -> usize { if n >= self.given { fail(self.tk, if self.given == 0 { format!("invalid reference to positional argument {n} (no arguments were given)") } else { format!("invalid reference to positional argument {n} (there {} {} argument{})", if self.given == 1 { "is" } else { "are" }, self.given, if self.given == 1 { "" } else { "s" }) }); } self.used[n] = true; n }
    fn named(&mut self, s: String) -> usize {
        if let Some(x) = self.names.iter().find(|x| x.0 == s) { let n = x.1; if n < self.given { self.used[n] = true; } return n; }
        let n = self.given + self.all.len();
        self.all.push(s.clone());
        self.names.push((s, n));
        n
    }
    fn next(&mut self) -> usize { self.next += 1; self.position(self.next - 1) }
    /// A number, or an argument and `$`.
    fn count(&mut self) -> Count {
        let i = self.i;
        if let Some(n) = self.int() { return if self.eat('$') { Count::Arg(self.position(n)) } else { Count::Is(n as u16) }; }
        if let Some(s) = self.word() { if self.eat('$') { return Count::Arg(self.named(s)); } self.i = i; }
        Count::No
    }
    fn run(&mut self) {
        while self.i < self.c.len() {
            let c = self.at(0);
            self.i += 1;
            if c == '}' && !self.eat('}') { self.bad("unmatched `}` found"); }
            if c != '{' || self.eat('{') { self.text(c); continue; }
            self.spaces();
            let arg = match self.int() { Some(n) => Some(self.position(n)), None => self.word().map(|s| self.named(s)) };
            self.spaces();
            let (mut fill, mut align, mut more, mut kind) = (' ', 3, 0, 0);
            let (mut width, mut prec) = (Count::No, Count::No);
            if self.eat(':') {
                let side = |c| "<>^".find(c);
                if let Some(a) = side(self.at(1)).filter(|_| self.i + 1 < self.c.len()) { fill = self.at(0); align = a as u32; self.i += 2; } else if let Some(a) = side(self.at(0)) { align = a as u32; self.i += 1; }
                if self.eat('+') { more |= 1 << 21; } else if self.eat('-') { more |= 1 << 22; }
                if self.eat('#') { more |= 1 << 23; }
                if self.at(0) == '0' && self.at(1) != '$' { self.i += 1; more |= 1 << 24; }
                width = self.count();
                if self.eat('.') { prec = if self.eat('*') { Count::Arg(self.next()) } else { self.count() }; }
                let i = self.i;
                while !matches!(self.at(0), '}' | '\0') && !self.at(0).is_whitespace() { self.i += 1; }
                let s: String = self.c[i..self.i].iter().collect();
                kind = match s.as_str() { "" => 0, "?" => 1, "x?" => { more |= 1 << 25; 1 } "X?" => { more |= 1 << 26; 1 } "x" => 2, "X" => 3, "o" => 4, "b" => 5, "e" => 6, "E" => 7, "p" => 8, _ => fail(self.tk, format!("unknown format trait `{s}`")) };
                self.spaces();
            }
            let arg = arg.unwrap_or_else(|| self.next());
            if !self.eat('}') { if self.i >= self.c.len() { self.bad("expected `}` but string was terminated"); } let m = format!("expected `}}`, found `{}`", self.at(0)); self.bad(&m); }
            let flags = fill as u32 | more | align << 29 | ((width != Count::No) as u32) << 27 | ((prec != Count::No) as u32) << 28;
            self.out.push(Piece::Arg { arg, kind, flags, width, prec });
        }
    }
}

impl Fx<'_> {
    /// `~(message, arguments)`: evaluates the arguments and stops. Nothing is printed. `~[message, arguments]` is `format_args!`, with another `~` in front of the message `format_args_nl!`.
    pub(super) fn trap(&mut self) -> E {
        self.p += 1;
        let u = self.t() & 63;
        if u == k::LB { return self.format_args(); }
        if u != k::LP { self.err("expected `(`"); }
        let end = self.p + (self.t() >> 6);
        self.p += 1;
        let tk = self.p;
        // Without the option only what the arguments do matters. With it the texts of `assert!` and others that say what failed are still missing, and those of panics that no macro makes.
        if self.p < end || self.g.loud {
            let e = if self.p < end { let e = if self.g.edition_of(tk) < "2021" { self.any_message(tk, end) } else { None }; e.unwrap_or_else(|| self.format(end, false, self.g.loud)) } else { let d = self.memlocal(self.g.adts[self.lang(La::ARGUMENTS) as usize].ty); self.fmt_text(d, b"explicit panic".to_vec()) };
            if self.g.loud && !self.dead && !self.cmode { self.fmt_panic(e, tk - 2); }
        }
        self.p += 1;
        if !self.dead { self.raw(op::TRAP, 0, 0, 0, 0); self.dead = true; }
        self.div = true;
        Self::never()
    }
    /// Until 2018, one argument alone is a value of any type, not a format string.
    #[cold]
    fn any_message(&mut self, tk: u32, end: u32) -> Option<E> {
        let mut text = vec![];
        if self.texts(tk) {
            self.x.module = self.module; self.x.live = self.scope[*self.g.nsym];
            let q = self.x.piece(tk, false, &mut text);
            if q != end && (self.g.tok(q) != k::COMMA || q + 1 != end) { return None; }
            self.p = end;
        } else {
            let e = self.expr(NONE, ND);
            let e = self.rv(e);
            if self.cmode && self.sh(e.ty()) != t::STR | REF << 24 { fail(tk, "argument to `panic!()` in a const context must have type `&str`"); }
            if self.t() == k::COMMA { self.p += 1; }
            if self.p != end { fail(tk, "format argument must be a string literal"); }
            text.extend(b"Box<dyn Any>");
        }
        if !self.g.loud || self.dead { return Some(Self::never()); }
        let d = self.memlocal(self.g.adts[self.lang(La::ARGUMENTS) as usize].ty);
        Some(self.fmt_text(d, text))
    }
    /// Is what starts at `q` a string literal, or a macro that gives one?
    fn texts(&self, mut q: u32) -> bool {
        while self.g.tok(q) & 63 == k::NTO { q += 1; }
        let t = self.g.tok(q);
        t & 63 == k::STR && !matches!(self.g.tok(q + 1) & 63, k::DOT | k::LB) || t & 63 == k::MACID && matches!(self.g.name(t >> 6), "concat" | "stringify" | "include_str" | "env" | "file" | "module_path")
    }
    #[inline(never)]
    fn format_args(&mut self) -> E {
        let end = self.p + (self.t() >> 6);
        self.p += 1;
        let line = self.eat(odd::TRAP);
        if self.p == end && !line { self.err("requires at least a format string argument"); }
        let ns = std::mem::replace(&mut self.nostruct, false);
        let e = self.format(end, line, true);
        self.nostruct = ns;
        self.p += 1;
        e
    }
    /// The message and the arguments from the cursor to `end`. `line`: with a line feed at the end, and there may be no message. `make`: gives `fmt::Arguments`; else it is only checked.
    #[inline(never)]
    fn format(&mut self, end: u32, line: bool, make: bool) -> E {
        let g = self.g;
        let tk = self.p;
        let ext = std::mem::take(&mut self.d.ext);
        let mut text = vec![];
        if self.p < end { self.x.module = self.module; self.x.live = self.scope[*g.nsym]; self.p = self.x.piece(tk, false, &mut text); }
        // Type and address of each argument, and the text of those that are a string.
        let (mut args, mut names, mut lits): (Vec<(Ty, Ref)>, Vec<(String, usize)>, Vec<Option<u32>>) = (vec![], vec![], vec![]);
        while self.p < end {
            self.want(k::COMMA, "`,`");
            if self.p == end { break; }
            if matches!(self.t() & 63, k::IDENT | k::KW) && self.peek(1) == k::EQ {
                let s = g.name(self.t() >> 6).to_string();
                if names.iter().any(|x| x.0 == s) { self.err(format!("duplicate argument named `{s}`")); }
                names.push((s, args.len()));
                self.p += 2;
            } else if !names.is_empty() { self.err("positional arguments cannot follow named arguments"); }
            let mut q = self.p;
            while g.tok(q) & 63 == k::NTO { q += 1; }
            lits.push((g.tok(q) & 63 == k::STR && matches!(g.tok(q + 1) & 63, k::COMMA | k::NTC | k::RB) && names.is_empty()).then(|| g.tok(q) >> 6));
            let a = self.fmt_arg(ext, make);
            args.push(a);
        }
        if self.p != end { self.err("expected `,`"); }
        let mut all = vec![];
        let mut p = Parse { tk, c: String::from_utf8_lossy(&text).chars().collect(), i: 0, next: 0, given: args.len(), names, used: vec![false; args.len()], out: vec![], all: &mut all };
        p.run();
        if line { p.text('\n'); }
        if let Some(i) = p.used.iter().position(|x| !x) { fail(tk, if p.names.iter().any(|x| x.1 == i) { "named argument never used" } else { "argument never used" }); }
        let out = p.out;
        for s in all { let (a, z) = self.x.word(tk, &s); self.p = a; let e = self.fmt_arg(ext, make); if self.p != z { self.err("invalid format string"); } args.push(e); lits.push(None); }
        self.p = end;
        for x in &out { if let Piece::Arg { arg, kind, width, prec, .. } = x {
            self.oblige(self.lang(KINDS[*kind as usize]), args[*arg].0, tk);
            for c in [width, prec] { if let Count::Arg(a) = c { self.must(t::USIZE, args[*a].0); } }
        } }
        if !make || self.dead { return if make { let ty = g.adts[self.lang(La::ARGUMENTS) as usize].ty; let v = self.poison(ty); E::new(ty, v) } else { Self::unit() }; }
        // Templates and the arguments that they name in order.
        let (mut code, mut text, mut slots) = (vec![], vec![], vec![]);
        let mut slot = |x: (usize, u8)| slots.iter().position(|y| *y == x).unwrap_or_else(|| { slots.push(x); slots.len() - 1 });
        let flush = |code: &mut Vec<u8>, text: &mut Vec<u8>| {
            let mut s = &text[..];
            while !s.is_empty() {
                let mut n = s.len().min(65535);
                while n < s.len() && s[n] & 0xc0 == 0x80 { n -= 1; }
                if n < 0x80 { code.push(n as u8); } else { code.push(0x80); code.extend((n as u16).to_le_bytes()); }
                code.extend(&s[..n]);
                s = &s[n..];
            }
            text.clear();
        };
        let mut next = 0;
        for x in &out {
            match x {
                Piece::Text(s) => text.extend(s),
                Piece::Arg { arg, kind: 0, flags: PLAIN, .. } if lits[*arg].is_some() => text.extend(str_bytes(g.lit(lits[*arg].unwrap()), 0)),
                &Piece::Arg { arg, kind, flags, width, prec } => {
                    flush(&mut code, &mut text);
                    let at = code.len();
                    code.push(0xc0);
                    let i = slot((arg, kind));
                    if flags != PLAIN { code[at] |= 1; code.extend(flags.to_le_bytes()); }
                    for (c, one) in [(width, 2), (prec, 4)] {
                        let v = match c { Count::No | Count::Is(0) => continue, Count::Is(n) => n, Count::Arg(a) => { code[at] |= one << 3; slot((a, COUNT)) as u16 } };
                        code[at] |= one; code.extend(v.to_le_bytes());
                    }
                    if i != next { code[at] |= 8; code.extend((i as u16).to_le_bytes()); }
                    next = i + 1;
                }
            }
        }
        let ty = g.adts[self.lang(La::ARGUMENTS) as usize].ty;
        let d = self.memlocal(ty);
        if code.is_empty() { return self.fmt_text(d, text); }
        flush(&mut code, &mut text);
        code.push(0);
        let o = mk(OBJ, g.obj(Obj { unset: vec![], bytes: code, relocs: vec![], align: 1, cst: false, own: NONE, var: false }));
        self.store(t::USIZE, d.p, 0, o);
        let a = self.fmt_slots(&slots, &args);
        self.store(t::USIZE, d.p, g.pw, a);
        E::new(ty, L(d.p, 0))
    }
    /// `fmt::Arguments` at `d` of a text only.
    fn fmt_text(&mut self, d: Dst, text: Vec<u8>) -> E {
        let n = self.imm((text.len() << 1 | 1) as i64);
        let o = mk(OBJ, self.g.obj(Obj { unset: vec![], bytes: text, relocs: vec![], align: 1, cst: false, own: NONE, var: false }));
        self.store(t::USIZE, d.p, 0, o);
        self.store(t::USIZE, d.p, self.g.pw, n);
        E::new(self.g.adts[self.lang(La::ARGUMENTS) as usize].ty, L(d.p, 0))
    }
    /// Calls `Location::panic_fmt` with the message `e`, for the macro called at `tk`.
    fn fmt_panic(&mut self, e: E, tk: u32) {
        let g = self.g;
        let q = g.srcpos(tk);
        let (file, line, col) = g.cut(q).map_or((0, 0, 0), |c| {
            let o = *g.paths.lock().unwrap().entry(c.file as *const _ as usize).or_insert_with(|| g.obj(Obj { unset: vec![], bytes: g.shown_path(&c.file.path, q).into_bytes(), relocs: vec![], align: 1, cst: false, own: NONE, var: false }));
            let (l, n) = g.place(q); (o, l as u32, n as u32)
        });
        let n = unsafe { (*g.objs[file as usize]).bytes.len() as u64 };
        let mut b = vec![0; g.pw as usize];
        b.extend(&n.to_le_bytes()[..g.pw as usize]);
        b.extend(line.to_le_bytes()); b.extend(col.to_le_bytes());
        let at = mk(OBJ, g.obj(Obj { unset: vec![], bytes: b, relocs: vec![(0, file, 0)], align: g.pw, cst: false, own: NONE, var: false }));
        let ty = g.adts[self.lang(La::LOCATION) as usize].ty;
        let base = self.args.len();
        let e = self.rv(e);
        if let L(p, o) | M(p, o) = e.v() { let p = self.addr(p, o); self.push_mem(p, e.ty()); }
        self.push_arg(E::new(ty | REF << 24, S(at)));
        self.core_fn(ty, "panic_fmt", base, ND);
    }
    /// The argument at the cursor, as if behind `&`.
    fn fmt_arg(&mut self, ext: bool, make: bool) -> (Ty, Ref) { let r = self.fmt_arg1(ext, make); self.d.extm = false; r }
    fn fmt_arg1(&mut self, ext: bool, make: bool) -> (Ty, Ref) {
        (self.d.ext, self.d.under) = (ext, ext);
        let e = self.expr(NONE, ND);
        (self.d.ext, self.d.under, self.d.extm) = (false, false, ext);
        let ty = self.sh(e.ty());
        if ty == t::NEVER { return (ty, self.imm(0)); }
        // Nobody reads it.
        if !make && !self.incl && !self.pk && matches!(e.v(), Var(_)) { return (ty, NOREF); }
        if self.pk { self.aligned(e); }
        let v = self.addr_of(e);
        if self.incl { self.note_ref(v, REF, e.ty()); }
        let r = match v { S(r) => r, _ => self.no_size(ty, self.p - 1) };
        if !make || rk(r) != TMP { return (ty, r); }
        // What follows may have branches.
        let l = self.newlocal(t::USIZE, 0);
        self.set(l, r);
        (ty, mk(LOC, l))
    }
    /// The array of `rt::Argument`.
    fn fmt_slots(&mut self, slots: &[(usize, u8)], args: &[(Ty, Ref)]) -> Ref {
        let g = self.g;
        let ty = g.adts[self.lang(La::ARGUMENT) as usize].ty;
        let d = self.memlocal(self.g.intern(Tk::Array(ty, slots.len() as u32)));
        for (i, &(a, kind)) in slots.iter().enumerate() {
            let off = d.off + i as u32 * 2 * g.pw;
            let (at, r) = args[a];
            if kind == COUNT {
                let base = self.args.len();
                self.push_arg(E::new(t::USIZE | REF << 24, S(r)));
                let e = self.core_fn(ty, "from_usize", base, Dst { p: d.p, off });
                self.put(Dst { p: d.p, off }, e);
                continue;
            }
            // `ArgumentType::Placeholder`.
            let gv = self.ltl.len() as u32;
            self.ltl.push(at);
            let f = g.traits[self.lang(KINDS[kind as usize]) as usize].f0;
            let l = self.tuple(&[self.ltl[gv as usize]]);
            let f = self.mkfndef(f, l);
            self.store(t::USIZE, d.p, off, r);
            let f = self.raw(op::FNADDR, 0, t::USIZE, 0, f);
            self.store(t::USIZE, d.p, off + g.pw, f);
        }
        d.p
    }
    /// The body of a derived `Debug::fmt` for the value at `a`: calls of the formatter's `debug_struct_fields_finish` and others, which take the name of the type or
    /// variant and those of the fields as one string.
    #[inline(never)]
    pub(super) fn debug(&mut self, ad: &Adt, ty: Ty, a: (Ref, u32), am: Ref, f: E) {
        let g = self.g;
        let f = self.rv(f);
        let ft = g.adts[self.lang(La::FORMATTER) as usize].ty;
        let list = if ad.kind == 3 { (ad.variants..ad.variants + ad.nvariants).map(|v| { let x = &g.variants[v as usize]; (v, x.name, x.kind, x.fields, x.nfields) }).collect() } else { vec![(NONE, ad.name, ad.kind, ad.fields, ad.nfields)] };
        // The name of a variant without fields goes to where one call prints it.
        let (short, plain) = (self.label(), list.iter().filter(|x| x.4 == 0).count() > 1);
        let (p, n) = if plain { (self.newlocal(t::USIZE, 0), self.newlocal(t::USIZE, 0)) } else { (0, 0) };
        for (i, &(v, name, kind, f0, nf)) in list.iter().enumerate() {
            let next = self.label();
            if i + 1 < list.len() { let c = self.has(ty, a.0, a.1, v); self.br(false, c, next); }
            let mut text = g.name(name).as_bytes().to_vec();
            if kind == 0 { for x in g.fields.slice(f0 as usize, nf as usize) { text.push(b' '); text.extend(g.name(x.name).as_bytes()); } }
            let len = self.imm(text.len() as i64);
            let o = mk(OBJ, g.obj(Obj { unset: vec![], bytes: text, relocs: vec![], align: 1, cst: false, own: NONE, var: false }));
            if nf == 0 && plain { self.set(p, o); self.set(n, len); self.jmp(short); self.bind(next); continue; }
            let mut vals = vec![];
            for i in f0..f0 + nf {
                let (ft, v) = self.part_at(ty, a.0, a.1, i, am);
                let v = self.addr_of(E::new(ft, v));
                let ft = self.sh(ft);
                vals.push(if let S(r) = v { (r, ft) } else { let r = self.ptr_to(ft, REF); let e = self.temp(E::new(r, v)); let L(p, _) = e.v() else { unreachable!() }; (p, r) });
            }
            let base = self.args.len();
            self.push_arg(f);
            self.push_arg(E::new(t::STR | REF << 24, F(o, len)));
            let name = if nf == 0 { "write_str".to_string() } else { format!("debug_struct_field{}_finish", if nf > 5 { "s".to_string() } else { nf.to_string() }) };
            let d = self.core_def(ft, if nf == 0 { "debug_struct_field1_finish" } else { &name });
            let dynd = g.tylist[(g.fns[d].params + 2) as usize];
            let (dynt, arr) = if nf > 5 { let Tk::Slice(e) = g.tys[g.deref(dynd).1 as usize] else { unreachable!() }; (g.deref(e).1, self.memlocal(g.intern(Tk::Array(e, nf)))) } else { (g.deref(dynd).1, ND) };
            for (i, &(r, t)) in vals.iter().enumerate() {
                let l = self.tuple(&[t, dynt]);
                let m = self.raw(op::FNADDR, 0, t::USIZE, 1, l);
                if nf > 5 { let off = arr.off + i as u32 * 2 * g.pw; self.store(t::USIZE, arr.p, off, r); self.store(t::USIZE, arr.p, off + g.pw, m); } else { self.push_arg(E::new(dynd, F(r, m))); }
            }
            if nf > 5 { let n = self.imm(nf as i64); self.push_arg(E::new(dynd, F(arr.p, n))); }
            let e = self.core_fn(ft, &name, base, self.rdst);
            self.ret_(E::new(self.ret, e.v()));
            self.bind(next);
        }
        self.bind(short);
        if plain && !self.dead {
            let base = self.args.len();
            self.push_arg(f);
            self.push_arg(E::new(t::STR | REF << 24, F(mk(LOC, p), mk(LOC, n))));
            let e = self.core_fn(ft, "write_str", base, self.rdst);
            self.ret_(E::new(self.ret, e.v()));
        }
        // An enum without variants.
        if !self.dead { self.raw(op::TRAP, 0, 0, 0, 0); self.dead = true; }
    }
    /// The body of the fn that calls `main` if that has a result: `ExitCode::end(main())`.
    pub(super) fn start(&mut self) {
        let g = self.g;
        // `main` may be one of another crate.
        let f = (0..*g.start as usize).rev().find(|f| g.fns[*f].sig == g.fns[*g.start as usize].sig).unwrap();
        let base = self.args.len();
        let e = self.call_end(f, base, ND, 0, NONE);
        let gv = self.fresh_on(e.ty(), 1);
        if let L(p, o) | M(p, o) = e.v() { let p = self.addr(p, o); self.push_mem(p, e.ty()); } else { self.push_arg(e); }
        let f = self.core_def(g.adts[self.lang(La::EXIT_CODE) as usize].ty, "end");
        let e = self.call_end(f, base, ND, gv, NONE);
        self.ret_(e);
    }
    /// The fn `name` of core's type `ty`.
    fn core_def(&mut self, ty: Ty, name: &str) -> usize { let mut f = self.assoc(ty, self.g.syms.find(name).unwrap()); if dk(f) == d::CANDS { f = self.pick(f, ty, self.p); } if dk(f) != d::FN { self.err(format!("the library has no `{name}`")); } di(f) }
    fn core_fn(&mut self, ty: Ty, name: &str, base: usize, dst: Dst) -> E { let f = self.core_def(ty, name); self.call_end(f, base, dst, 0, NONE) }
}
