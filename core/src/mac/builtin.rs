//! Macros that are not `macro_rules!`: what the compiler does itself, such as `stringify!` and `include!`.
use super::*;

/// What stands for macros of `core` that say `rustc_builtin_macro`, see `X::builtin`. `~` is `odd::TRAP`, the number
/// behind it says what, see `Fx::trap`.
pub const PRELUDE: &str = r#"
macro_rules! panic { ($($t:tt)*) => { ~0 ($($t)*) } }
macro_rules! __std_panic { ($($t:tt)*) => { ~5 ($($t)*) } }
macro_rules! unreachable { ($($t:tt)*) => { ~1 ($($t)*) } }
macro_rules! assert { ($c:expr $(,)?) => { if !$c { ~4 ($c) } }; ($c:expr, $($t:tt)+) => { if !$c { ~6 ($($t)+) } } }
macro_rules! format_args { ($($t:tt)*) => { ~[$($t)*] } }
macro_rules! format_args_nl { ($($t:tt)*) => { ~[~ $($t)*] } }
macro_rules! __asm { ($($t:tt)*) => { builtin # asm($($t)*) } }
macro_rules! __naked_asm { ($($t:tt)*) => { builtin # naked_asm($($t)*) } }
macro_rules! __global_asm { ($($t:tt)*) => { const _: () = { #[rustc_global_asm] extern "C" fn global_asm_() { builtin # global_asm($($t)*) } }; } }
macro_rules! pattern_type { ($($t:tt)*) => { ~8 ($($t)*) } }
"#;

impl<'g> X<'g> {
    /// Expands the call at `call` of a macro that the compiler has itself, with the arguments in the brackets at
    /// `open`.
    pub(super) fn native(&mut self, native: Native, call: u32, open: u32) -> (u32, u32) {
        let g = self.g;
        let args = open + 1..open + g.tok(open).payload();
        let string = |bytes: &[u8]| tok(k::STR, g.new_str(bytes));
        let number = |n: usize| tok(k::INTBIG, g.new_text(format!("{n}u32").as_bytes()));
        if matches!(native, Native::Line | Native::Column | Native::File | Native::ModulePath) && !args.is_empty() {
            fail(args.start, "this macro takes no arguments");
        }
        let token = match native {
            Native::Stringify => string(g.text(args.start, args.end).as_bytes()),
            Native::Concat => string(&self.concat(args)),
            Native::ConcatBytes => tok(k::BSTR, g.new_bytes(&self.concat_bytes(call, args))),
            Native::Line => {
                g.note_lined(call);
                number(g.place(g.callpos(call)).0)
            }
            Native::Column => {
                g.note_lined(call);
                number(g.place(g.callpos(call)).1)
            }
            Native::File => {
                let q = g.srcpos(call);
                string(g.shown_path(g.cut(q).map_or(&g.path, |c| &c.file.path), q).as_bytes())
            }
            Native::ModulePath => string(g.module_path(self.module).as_bytes()),
            Native::Cfg => kw(if self.holds(args) { s::TRUE } else { s::FALSE }),
            Native::CompileError => {
                let message = self.last_string(args.start, args.end, "compile_error! takes 1 argument");
                fail(call, message)
            }
            Native::CfgSelect => return self.select(call, args),
            Native::Include => {
                let path = self.path_of_file(call, args);
                return self.include(call, &path);
            }
            Native::IncludeStr | Native::IncludeBytes => {
                let path = self.path_of_file(call, args);
                let bytes = self.file(call, &path);
                let is_text = native == Native::IncludeStr;
                if is_text && std::str::from_utf8(bytes).is_err() {
                    fail(call, format!("`{path}` wasn't a utf-8 file"))
                }
                let key = (bytes.as_ptr().addr(), bytes.len(), is_text);
                let known = g.mac.included.lock().unwrap().get(&key).copied();
                known.unwrap_or_else(|| {
                    let token = if is_text { string(bytes) } else { tok(k::BSTR, g.new_bytes(bytes)) };
                    *g.mac.included.lock().unwrap().entry(key).or_insert(token)
                })
            }
            Native::Env => string(self.env(call, args)),
            Native::OptionEnv => {
                let name = self.last_string(args.start, args.end, "option_env! takes 1 argument");
                let value = self.variable(call, &name).map(string);
                return self.option(call, value);
            }
            Native::No | Native::Item | Native::StdPanic | Native::Derive | Native::Attribute | Native::Bang => unreachable!(),
        };
        self.made(call, |x| x.own1(token))
    }
    /// The expansion of the call at `call` of a macro that has no text: `write` writes its tokens.
    pub(super) fn made(&mut self, call: u32, write: impl FnOnce(&mut Self)) -> (u32, u32) {
        self.begin(call, DefinedIn::Items, BodyOf::NO_TEXT, &[None]);
        write(self);
        self.done(1)
    }
    /// The text of all arguments together.
    fn concat(&mut self, args: Range<u32>) -> Vec<u8> {
        self.depth += 1;
        let mut text = vec![];
        for argument in arguments(self.g, args.start, args.end) {
            if self.piece(argument.start, true, &mut text) != argument.end {
                crate::fail::syntax(argument.start, "expected a literal");
            }
        }
        self.depth -= 1;
        text
    }
    fn concat_bytes(&mut self, call: u32, args: Range<u32>) -> Vec<u8> {
        let g = self.g;
        if g.own(call) && !g.feature("concat_bytes") {
            fail(call, "use of unstable library feature `concat_bytes`");
        }
        let (mut bytes, mut q) = (vec![], args.start);
        while q < args.end {
            q = self.bytes(q, false, &mut bytes);
            if q < args.end && g.tok(q) != k::COMMA {
                crate::fail::syntax(q, "expected `,`");
            }
            q += 1;
        }
        bytes
    }
    /// `cfg!(..)`
    fn holds(&self, args: Range<u32>) -> bool {
        let mut q = args.start;
        let holds = self.g.cfg(&mut q);
        if q < args.end && self.g.tok(q) == k::COMMA {
            q += 1;
        }
        if q != args.end {
            crate::fail::syntax(q, "expected `)`");
        }
        holds
    }
    /// The string at `q`, the last of the arguments up to `end`: if there is more than a comma behind it, that is the
    /// error `too_many`.
    fn last_string(&mut self, q: u32, end: u32, too_many: &str) -> String {
        let mut text = vec![];
        let behind = self.piece(q, false, &mut text);
        if behind < end && (behind + 1 != end || self.g.tok(behind) != k::COMMA) {
            fail(behind, too_many);
        }
        String::from_utf8_lossy(&text).into_owned()
    }
    /// The file that is the only argument of the call at `call`.
    fn path_of_file(&mut self, call: u32, args: Range<u32>) -> String {
        let g = self.g;
        let too_many = format!("{}! takes 1 argument", g.name(g.tok(call).payload()));
        if args.is_empty() {
            fail(call, too_many);
        }
        let path = self.last_string(args.start, args.end, &too_many);
        g.beside(call, &path)
    }
    fn file(&self, call: u32, path: &str) -> &'g [u8] {
        let asset = self
            .g
            .asset(call, &format!("{}{path}", crate::load::TEXT), None)
            .unwrap_or_else(|e| fail(call, format!("couldn't read `{path}`: {e}")));
        &self.g.src[asset.s..asset.e]
    }
    /// The variable `name` of the environment, if it is set.
    fn variable(&self, call: u32, name: &str) -> Option<&'g [u8]> {
        let asset = self
            .g
            .asset(call, &format!("{}{name}", crate::load::ENV), None)
            .unwrap_or_else(|e| fail(call, e));
        let is_set = !asset.file.path.starts_with(crate::load::UNSET);
        is_set.then(|| &self.g.src[asset.s..asset.e])
    }
    /// `env!(name)`, or `env!(name, what to say if it is not set)`
    fn env(&mut self, call: u32, args: Range<u32>) -> &'g [u8] {
        let g = self.g;
        let wrong = "`env!()` takes 1 or 2 arguments";
        let (name, say) = match &arguments(g, args.start, args.end)[..] {
            [name] => (self.last_string(name.start, args.end, wrong), String::new()),
            [name, say] => {
                let name = self.last_string(name.start, name.end, wrong);
                (name, self.last_string(say.start, args.end, wrong))
            }
            _ => fail(call, wrong),
        };
        self.variable(call, &name).unwrap_or_else(|| {
            let error = if say.is_empty() {
                format!("environment variable `{name}` not defined at compile time")
            } else {
                say
            };
            fail(call, error)
        })
    }
    /// `$crate::option::Option::Some(value)`, or `$crate::option::Option::None::<&'static str>`
    fn option(&mut self, call: u32, value: Option<u32>) -> (u32, u32) {
        let g = self.g;
        let name = |n: &str| tok(k::IDENT, g.sym_of(n, false));
        self.made(call, |x| {
            for t in [kw(g.crates[0].dollar), k::PATH, name("option"), k::PATH, name("Option"), k::PATH] {
                x.own1(t);
            }
            if let Some(value) = value {
                x.own1(name("Some"));
                let at = x.space.pos - x.space.start;
                x.own1(k::LP);
                x.own1(value);
                x.close(at, k::RP);
                return;
            }
            let (life, of) = (tok(k::LIFE, s::STATIC), tok(k::IDENT, s::TSTR));
            for t in [name("None"), k::PATH, k::LT, k::AND, life, of, k::GT] {
                x.own1(t);
            }
        })
    }
    /// What an argument of `concat_bytes!` at `q` adds to `out`; `inner`: an element of an array in there. Returns the
    /// token behind.
    #[cold]
    fn bytes(&mut self, q: u32, inner: bool, out: &mut Vec<u8>) -> u32 {
        let g = self.g;
        let t = g.tok(q);
        let close = q + t.payload();
        let whole = |end: u32, e: u32| {
            if end != e {
                crate::fail::syntax(end, "expected a byte literal")
            }
        };
        match t.kind() {
            k::NTO => {
                whole(self.bytes(q + 1, inner, out), close);
                return close + 1;
            }
            k::MACID | k::IDENT | k::PATH if at_mac(g, q) => {
                let Expansion { first: s, end: e, after } = self.call(q);
                self.depth += 1;
                whole(self.bytes(s, inner, out), e);
                self.depth -= 1;
                return after;
            }
            k::BYTE => out.push(t.payload() as u8),
            k::BSTR if !inner => out.extend(str_bytes(g.lit(t.payload()), 0)),
            k::BSTR | k::LB if inner => fail(q, "cannot concatenate doubly nested array"),
            k::LB => {
                self.byte_array(q + 1, close, out);
                return close + 1;
            }
            k::INT | k::INTBIG if !inner => fail(q, "cannot concatenate numeric literals"),
            k::INT | k::INTBIG => {
                let (v, suffix) = if t.kind() == k::INT {
                    (t.payload() as u128, 0)
                } else {
                    int_lit(g.lit(t.payload()), 0).unwrap_or_else(|| fail(q, "invalid integer literal"))
                };
                if suffix != 0 && suffix != s::U8 {
                    fail(q, "numeric literal is not a `u8`");
                }
                if v > 255 {
                    fail(q, "numeric literal is out of bounds");
                }
                out.push(v as u8);
            }
            k::STR => fail(q, "cannot concatenate string literals"),
            k::FLOAT => fail(q, "cannot concatenate float literals"),
            k::CHAR => fail(q, "cannot concatenate character literals"),
            k::KW if t == kw(s::TRUE) || t == kw(s::FALSE) => fail(q, "cannot concatenate boolean literals"),
            _ => crate::fail::syntax(q, "expected a byte literal"),
        }
        q + 1
    }
    /// The same for what is between brackets, `q..end`: elements, or one and how often.
    #[cold]
    fn byte_array(&mut self, mut q: u32, end: u32, out: &mut Vec<u8>) {
        let g = self.g;
        let mut semi = q;
        while semi < end && g.tok(semi) != k::SEMI {
            semi += if opens(g.tok(semi)) { g.tok(semi).payload() } else { 0 } + 1;
        }
        if semi < end {
            let mut n = semi + 1;
            while g.tok(n).kind() == k::NTO {
                n += 1;
            }
            let times = match g.tok(n).kind() {
                k::INT => g.tok(n).payload() as usize,
                k::INTBIG => int_lit(g.lit(g.tok(n).payload()), 0).map_or(0, |x| x.0 as usize),
                _ => fail(semi + 1, "repeat count is not a positive number"),
            };
            let mut b = vec![];
            if self.bytes(q, true, &mut b) != semi {
                crate::fail::syntax(q, "expected a byte literal");
            }
            out.extend(b.repeat(times));
            return;
        }
        while q < end {
            q = self.bytes(q, true, out);
            if q < end && g.tok(q) != k::COMMA {
                crate::fail::syntax(q, "expected `,`");
            }
            q += 1;
        }
    }
    /// The items or the expression in the file `path`.
    fn include(&mut self, call: u32, path: &str) -> (u32, u32) {
        let g = self.g;
        let has_items = self.scope.is_some() && !self.wants_expr;
        let file = g
            .asset(call, path, has_items.then_some(self.module))
            .unwrap_or_else(|e| fail(call, format!("couldn't read `{path}`: {e}")));
        let (first, mut end) = (file.base, file.base + file.n);
        if !has_items {
            if first == end || !begins_expr(g.tok(first)) {
                crate::fail::syntax(first, "expected expression");
            }
            let behind = skim(g).frag(Fragment::Expr, first);
            // A lint; what follows counts for nothing.
            if behind != end && !g.writes("incomplete_include") {
                fail(call, "include macro expected single expression in source");
            }
            end = behind;
        }
        self.made(call, |x| x.flat(first, end, None))
    }
    /// `cfg_select!`: what the first branch that holds has in its braces, or its expression.
    fn select(&mut self, call: u32, args: Range<u32>) -> (u32, u32) {
        let g = self.g;
        let (mut q, mut chosen) = (args.start, None);
        while q < args.end {
            let holds = if g.tok(q) == kw(s::UNDERSCORE) {
                q += 1;
                true
            } else {
                g.cfg(&mut q)
            };
            if q >= args.end || g.tok(q) != k::FATARROW {
                crate::fail::syntax(q, "expected `=>`");
            }
            q += 1;
            if q >= args.end {
                crate::fail::syntax(q, "expected expression, found the end of the macro call");
            }
            let open = q;
            let has_braces = g.tok(open).kind() == k::LC;
            let branch = if has_braces {
                q = g.behind_tree(open);
                open + 1..q - 1
            } else {
                q = skim(g).frag(Fragment::Expr, open);
                open..q
            };
            if q < args.end && g.tok(q) == k::COMMA {
                q += 1;
            } else if q < args.end && !has_braces && !blocklike(g.tok(open)) {
                crate::fail::syntax(q, "expected `,`");
            }
            if holds && chosen.is_none() {
                chosen = Some(branch);
            } else if has_braces {
                g.cut_group(open);
            }
        }
        let Some(branch) = chosen else {
            fail(call, "none of the predicates in this `cfg_select` evaluated to true")
        };
        self.made(call, |x| x.flat(branch.start, branch.end, None))
    }
    /// The literal at `q`, or what a macro called there expands to, as text; returns the position after it. `any`: not
    /// only strings.
    pub fn piece(&mut self, q: u32, any: bool, out: &mut Vec<u8>) -> u32 {
        let g = self.g;
        let t = g.tok(q);
        if t.kind() == k::NTO {
            let e = q + t.payload();
            if self.piece(q + 1, any, out) != e {
                crate::fail::syntax(q, "expected a literal");
            }
            return e + 1;
        }
        if t.kind() == k::MACID || matches!(t.kind(), k::IDENT | k::PATH | k::KW) && at_mac(g, q) {
            let Expansion { first: s, end: e, after } = self.call(q);
            self.depth += 1;
            if self.piece(s, any, out) != e {
                crate::fail::syntax(q, "expected a literal");
            }
            self.depth -= 1;
            return after;
        }
        if t.kind() == k::STR {
            out.extend(str_bytes(g.lit(t.payload()), 0));
            return q + 1;
        }
        if !any {
            fail(q, "argument must be a string literal");
        }
        let neg = t == k::MINUS;
        if neg {
            out.push(b'-');
        }
        let q = q + neg as u32;
        let t = g.tok(q);
        match t.kind() {
            k::INT => out.extend(t.payload().to_string().as_bytes()),
            k::INTBIG => {
                let Some((v, _)) = int_lit(g.lit(t.payload()), 0) else {
                    fail(q, "invalid integer literal")
                };
                out.extend(v.to_string().as_bytes());
            }
            k::FLOAT => {
                let Some((v, _)) = float_lit(g.lit(t.payload()), 0) else {
                    fail(q, "invalid suffix for float literal")
                };
                out.extend(v.as_bytes());
            }
            k::CHAR if !neg => out.extend(char::from_u32(t.payload()).unwrap_or('?').to_string().as_bytes()),
            k::KW if !neg && (t == kw(s::TRUE) || t == kw(s::FALSE)) => out.extend(g.name(t.payload()).as_bytes()),
            _ => crate::fail::syntax(q, "expected a literal"),
        }
        q + 1
    }
}

/// Lexes the macros of `core` behind the source: `src` is the source, `end` the end of the space for its text, `out`
/// where the tokens go. Returns the number of tokens.
pub fn lex_prelude(src: crate::atoms::Text, end: usize, out: &[AtomicU32], syms: &Syms) -> usize {
    src.put(end, PRELUDE.as_bytes());
    let all = &src[..end + PRELUDE.len() + 128];
    let n = lex(all, end, end + PRELUDE.len(), out, syms, None, None).unwrap_or_else(|e| panic!("prelude: {}", e.1.text()));
    assert!(n < PTOKS);
    for t in &out[..n] {
        if t.load(Relaxed) == odd::TILDE {
            t.store(odd::TRAP, Relaxed);
        }
    }
    n
}
/// Room for the tokens of `PRELUDE`.
pub const PTOKS: usize = 512;

/// Is `q` a token of `PRELUDE`? They lie behind those of all crates, but belong to core.
#[inline]
pub fn in_prelude(q: u32) -> bool {
    (X0 - PTOKS as u32..X0).contains(&q)
}

/// Enters the macros of `core`: `n` tokens at `p`.
pub fn prelude(g: &G, p: u32, n: u32) {
    let add = |name: u32, m: Macro| {
        g.mac.paths.row(name as usize).set(1);
        g.names
            .set(CORE, MACSYM | name, 0, mkdef(d::MACRO, g.mac.add(Box::leak(Box::new(m)))));
    };
    for (i, native) in [
        Native::Stringify,
        Native::Concat,
        Native::Line,
        Native::Column,
        Native::File,
        Native::ModulePath,
        Native::Cfg,
        Native::CompileError,
        Native::CfgSelect,
        Native::Include,
        Native::IncludeStr,
        Native::IncludeBytes,
        Native::Env,
        Native::OptionEnv,
        Native::ConcatBytes,
    ]
    .into_iter()
    .enumerate()
    {
        let name = s::STRINGIFY + i as u32;
        add(
            name,
            Macro {
                exported: true,
                ctxs: vec![None],
                ..Macro::new(name, native, 0, DefinedIn::Items)
            },
        );
    }
    g.mac.core.put(true);
    let mut q = p;
    while q < p + n {
        let Definition { name, open, after } = rules(g, q);
        add(name, define(g, name, open, DefinedIn::Items, 0));
        q = after;
    }
}
