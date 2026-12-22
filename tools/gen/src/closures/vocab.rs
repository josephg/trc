//! Module `combi`: the generic helpers that closures are passed to, `Opt`, and a struct that is not `Copy`; and module
//! `kinds`: the types that stand for the type parameter of generic items.
use super::model::{Ty::*, *};
use std::rc::Rc;

pub const M: i64 = 1_000_003;

/// Fns by what they do; `T`, `U`, `A` and so on are in the order of the type parameters.
pub struct Vocab {
    pub each: usize,
    pub each_at: usize,
    pub fold: usize,
    pub sum: usize,
    pub count: usize,
    pub any: usize,
    pub all: usize,
    pub find: usize,
    pub top: usize,
    pub map_into: usize,
    pub keep_into: usize,
    pub sort: usize,
    pub update: usize,
    pub zip: usize,
    pub with: usize,
    pub times: usize,
    pub fill: usize,
    pub opt_map: usize,
    pub opt_or: usize,
    pub opt_filter: usize,
    pub opt_map_or: usize,
    pub opt_then: usize,
    pub buf: usize,
    pub buf_new: usize,
    pub buf_push: usize,
    pub buf_done: usize,
    /// Type, `make`, `num`.
    pub kinds: Vec<(usize, usize, usize)>,
}

/// Text in which `~f(..)` calls the variable `f`, `~x` uses `x`, `~!x` changes it, and `$0` is `holes[0]`.
pub fn tpl(s: &str, vars: &[(&str, Ty)], holes: &[R]) -> R {
    let b = s.as_bytes();
    let (mut r, mut i, mut from): (R, usize, usize) = (vec![], 0, 0);
    while i < b.len() {
        if b[i] != b'~' && b[i] != b'$' {
            i += 1;
            continue;
        }
        s[from..i].add(&mut r);
        if b[i] == b'$' {
            holes[(b[i + 1] - b'0') as usize].clone().add(&mut r);
            i += 2;
            from = i;
            continue;
        }
        let u = if b[i + 1] == b'!' { Use::Mut } else { Use::Read };
        let a = i + 1 + (u == Use::Mut) as usize;
        let e = a + s[a..].find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(s.len() - a);
        let name = &s[a..e];
        let ty = vars.iter().find(|v| v.0 == name).unwrap_or_else(|| panic!("{name} in {s}")).1.clone();
        let v = P::V(name.into(), ty.clone(), u);
        i = e;
        if b.get(e) == Some(&b'(') {
            let (mut depth, mut at, mut args) = (0, e + 1, vec![]);
            loop {
                match b[i] {
                    b'(' | b'[' => depth += 1,
                    b')' | b']' => depth -= 1,
                    _ => {}
                }
                if (b[i] == b',' && depth == 1) || depth == 0 {
                    if at < i { args.push(tpl(s[at..i].trim(), vars, holes)); }
                    at = i + 1;
                }
                i += 1;
                if depth == 0 { break; }
            }
            P::Value(vec![v], ty, args).add(&mut r);
        } else {
            v.add(&mut r);
        }
        from = i;
    }
    s[from..].add(&mut r);
    r
}

pub struct Builder<'a> {
    pub w: &'a mut World,
    pub clos: &'a mut usize,
}
impl Builder<'_> {
    fn clo(&mut self, params: &[(&str, Ty)], ret: Ty, body: R) -> R {
        *self.clos += 1;
        let params = params.iter().map(|(n, t)| CloParam { pat: vec![P::Bind(n.to_string())], ty: t.clone(), annotated: false }).collect();
        vec![P::Clo(Rc::new(Closure { id: *self.clos, params, ret, show_ret: false, body, by_move: false, pointer: false }))]
    }
    fn f(&mut self, owner: Owner, name: &str, tparams: Vec<TParam>, params: Vec<(&str, Ty, bool)>, ret: Ty, body: R) -> usize {
        let params = params.into_iter().map(|(n, t, m)| (n.to_string(), t, m)).collect();
        self.w.funcs.push(Func { name: name.into(), module: 1, owner, doc: String::new(), tparams, params, ret, body, wher: false, cost: 10 });
        self.w.funcs.len() - 1
    }
}

fn plain(name: &'static str) -> TParam {
    TParam { name, bound: Bound::None }
}
fn copy(name: &'static str) -> TParam {
    TParam { name, bound: Bound::Copy }
}
fn call(name: &'static str, k: Kind, a: Vec<Ty>, r: Ty) -> TParam {
    TParam { name, bound: Bound::Call(k, a, r, false) }
}

/// Fills modules 1 and 2.
pub fn build(w: &mut World, clos: &mut usize, kinds: usize) -> Vocab {
    let mut b = Builder { w, clos };
    let t = || Param(0);
    let own = Owner::None;
    use Kind::*;
    let f1 = || ("f", Param(1), true);
    let items = || ("items", slice(t()), false);
    let v1 = [("f", Param(1)), ("items", slice(t()))];
    let v2 = [("f", Param(2)), ("items", slice(t()))];
    let each = b.f(own, "each_item", vec![plain("T"), call("F", Mut, vec![rf(t())], Unit)], vec![items(), f1()], Unit,
        tpl("for i in 0..items.len() {\n~!f(&items[i]);\n}", &v1, &[]));
    let each_at = b.f(own, "each_at", vec![plain("T"), call("F", Mut, vec![Usize, rf(t())], Unit)], vec![items(), f1()], Unit,
        tpl("let mut i = 0;\nwhile i < items.len() {\n~!f(i, &items[i]);\ni += 1;\n}", &v1, &[]));
    let fold = b.f(own, "fold_items", vec![plain("T"), plain("A"), call("F", Mut, vec![Param(1), rf(t())], Param(1))],
        vec![items(), ("start", Param(1), false), ("f", Param(2), true)], Param(1),
        tpl("let mut acc = start;\nfor i in 0..items.len() {\nacc = ~!f(acc, &items[i]);\n}\nacc", &v2, &[]));
    let num = |b: &mut Builder, name: &str, r: Ty, body: &str| {
        let c = b.clo(&[("total", I64), ("x", rf(t()))], I64, tpl(body, &v1, &[]));
        let call_ = vec![P::Call(fold, vec![t(), I64, Clo(match &c[0] { P::Clo(c) => c.clone(), _ => unreachable!() }, vec![t(), Param(1)])], vec![rope!["items"], rope!["0i64"], c])];
        b.f(own, name, vec![plain("T"), call("F", Fn, vec![rf(t())], r)], vec![items(), ("f", Param(1), false)], I64, call_)
    };
    let sum = num(&mut b, "sum_by", I64, "total + ~f(x)");
    let count = num(&mut b, "count_if", Bool, "if ~f(x) { total + 1 } else { total }");
    let pred = || vec![plain("T"), call("F", Fn, vec![rf(t())], Bool)];
    let any = b.f(own, "any_of", pred(), vec![items(), ("f", Param(1), false)], Bool,
        tpl("for i in 0..items.len() {\nif ~f(&items[i]) {\nreturn true;\n}\n}\nfalse", &v1, &[]));
    let c = b.clo(&[("x", rf(t()))], Bool, tpl("!~f(x)", &v1, &[]));
    let P::Clo(cr) = c[0].clone() else { unreachable!() };
    let all = b.f(own, "all_of", pred(), vec![items(), ("f", Param(1), false)], Bool,
        rope!["!", P::Call(any, vec![t(), Clo(cr, vec![t(), Param(1)])], vec![rope!["items"], c])]);
    let find = b.f(own, "find_index", pred(), vec![items(), ("f", Param(1), false)], opt(Usize),
        rope![tpl("for i in 0..items.len() {\nif ~f(&items[i]) {\nreturn ", &v1, &[]), P::Opt(true, Usize), "(i);\n}\n}\n", P::Opt(false, Usize)]);
    let top = b.f(own, "max_by_key", vec![copy("T"), call("F", Fn, vec![rf(t())], I64)], vec![items(), ("f", Param(1), false)], opt(t()),
        rope![tpl("if items.len() == 0 {\nreturn $0;\n}\nlet mut best = 0;\nlet mut top = ~f(&items[0]);\nfor i in 1..items.len() {\n\
            let key = ~f(&items[i]);\nif key > top {\ntop = key;\nbest = i;\n}\n}\n", &v1, &[rope![P::Opt(false, t())]]), P::Opt(true, t()), "(items[best])"]);
    let two = |f: TParam| vec![copy("T"), plain("U"), f];
    let map_into = b.f(own, "map_into", vec![plain("T"), plain("U"), call("F", Mut, vec![rf(t())], Param(1))],
        vec![items(), ("out", Slice(Box::new(Param(1)), true), false), ("f", Param(2), true)], Usize,
        tpl("let mut n = 0;\nwhile n < items.len() && n < out.len() {\nout[n] = ~!f(&items[n]);\nn += 1;\n}\nn", &v2, &[]));
    let keep_into = b.f(own, "keep_into", vec![copy("T"), call("F", Mut, vec![rf(t())], Bool)],
        vec![items(), ("out", Slice(Box::new(t()), true), false), f1()], Usize,
        tpl("let mut n = 0;\nfor i in 0..items.len() {\nif n < out.len() && ~!f(&items[i]) {\nout[n] = items[i];\nn += 1;\n}\n}\nn", &v1, &[]));
    let ms = || Slice(Box::new(t()), true);
    let sort = b.f(own, "sort_by", vec![copy("T"), call("F", Mut, vec![rf(t()), rf(t())], Bool)], vec![("items", ms(), false), f1()], Unit,
        tpl("for i in 1..items.len() {\nlet mut j = i;\nwhile j > 0 && ~!f(&items[j], &items[j - 1]) {\nlet x = items[j];\n\
            items[j] = items[j - 1];\nitems[j - 1] = x;\nj -= 1;\n}\n}", &[("f", Param(1))], &[]));
    let update = b.f(own, "update_all", vec![plain("T"), call("F", Mut, vec![Ref(Box::new(t()), true)], Unit)], vec![("items", ms(), false), f1()], Unit,
        tpl("for i in 0..items.len() {\n~!f(&mut items[i]);\n}", &[("f", Param(1))], &[]));
    let zip = b.f(own, "zip_each", vec![plain("T"), plain("U"), call("F", Mut, vec![rf(t()), rf(Param(1))], Unit)],
        vec![("left", slice(t()), false), ("right", slice(Param(1)), false), ("f", Param(2), true)], Unit,
        tpl("let mut i = 0;\nwhile i < left.len() && i < right.len() {\n~!f(&left[i], &right[i]);\ni += 1;\n}", &[("f", Param(2))], &[]));
    let with = b.f(own, "with_value", vec![plain("T"), plain("R"), call("F", Once, vec![t()], Param(1))], vec![("value", t(), false), ("f", Param(2), false)], Param(1),
        rope![P::Value(vec![P::V("f".into(), Param(2), Use::Move)], Param(2), vec![rope!["value"]])]);
    let times = b.f(own, "run_times", vec![call("F", Mut, vec![Usize], Unit)], vec![("n", Usize, false), ("f", t(), true)], Unit,
        tpl("for i in 0..n {\n~!f(i);\n}", &[("f", t())], &[]));
    let fill = b.f(own, "fill_with", vec![plain("T"), call("F", Mut, vec![], t())], vec![("items", ms(), false), f1()], Unit,
        tpl("for i in 0..items.len() {\nitems[i] = ~!f();\n}", &[("f", Param(1))], &[]));
    // Methods of Opt.
    let me = || ("self", opt(t()), false);
    let once = |i: usize, a: Vec<R>| rope![P::Value(vec![P::V("f".into(), Param(i), Use::Move)], Param(i), a)];
    let arms = |some: R, none: R| rope!["match self {\n", P::Opt(true, t()), "(x) => ", some, ",\n", P::Opt(false, t()), " => ", none, ",\n}"];
    let x = || rope!["x"];
    let mut u = two(call("F", Once, vec![t()], Param(1)));
    u[0] = plain("T");
    let opt_map = b.f(Owner::Opt, "map", u, vec![me(), ("f", Param(2), false)], opt(Param(1)),
        arms(rope![P::Opt(true, Param(1)), "(", once(2, vec![x()]), ")"], rope![P::Opt(false, Param(1))]));
    let opt_or = b.f(Owner::Opt, "unwrap_or_else", vec![plain("T"), call("F", Once, vec![], t())], vec![me(), ("f", Param(1), false)], t(), arms(x(), once(1, vec![])));
    let opt_filter = b.f(Owner::Opt, "filter", vec![plain("T"), call("F", Once, vec![rf(t())], Bool)], vec![me(), ("f", Param(1), false)], opt(t()),
        rope!["if let ", P::Opt(true, t()), "(x) = self {\nif ", once(1, vec![rope!["&x"]]), " {\nreturn ", P::Opt(true, t()), "(x);\n}\n}\n", P::Opt(false, t())]);
    let opt_map_or = b.f(Owner::Opt, "map_or", vec![plain("T"), plain("U"), call("F", Once, vec![t()], Param(1))],
        vec![me(), ("other", Param(1), false), ("f", Param(2), false)], Param(1), arms(once(2, vec![x()]), rope!["other"]));
    let opt_then = b.f(Owner::Opt, "and_then", vec![plain("T"), plain("U"), call("F", Once, vec![t()], opt(Param(1)))],
        vec![me(), ("f", Param(2), false)], opt(Param(1)), arms(once(2, vec![x()]), rope![P::Opt(false, Param(1))]));
    // Not Copy, so closures that use it up are only FnOnce.
    b.w.adts.push(AdtDef { name: "Buf".into(), module: 1, fields: vec![("data".into(), Arr(Box::new(I64), 8)), ("len".into(), Usize)], copy: false });
    let buf = b.w.adts.len() - 1;
    let o = Owner::Adt(buf);
    let buf_new = b.f(o, "new", vec![], vec![("first", I64, false)], Adt(buf), rope!["Buf { data: [first; 8], len: 1 }"]);
    let buf_push = b.f(o, "push", vec![], vec![("self", Ref(Box::new(Adt(buf)), true), false), ("value", I64, false)], Unit, rope!["self.data[self.len & 7] = value;\nself.len += 1;"]);
    let buf_done = b.f(o, "finish", vec![], vec![("self", Adt(buf), false)], I64,
        rope![format!("let mut total = self.len as i64;\nfor i in 0..self.data.len() {{\ntotal = (total * 7 + self.data[i]) % {M};\n}}\ntotal")]);
    let mut v = Vocab {
        each, each_at, fold, sum, count, any, all, find, top, map_into, keep_into, sort, update, zip, with, times, fill, opt_map, opt_or, opt_filter,
        opt_map_or, opt_then, buf, buf_new, buf_push, buf_done, kinds: vec![],
    };
    for i in 0..kinds {
        let words = i % 3;
        let mut fields = vec![("key".to_string(), I64), ("code".to_string(), [U8, U32, I64, Usize][i % 4].clone())];
        if words > 0 { fields.push(("words".into(), Arr(Box::new(I64), words * 2))); }
        let extra = if words > 0 { format!(", words: [seed % 77; {}]", words * 2) } else { String::new() };
        b.w.adts.push(AdtDef { name: format!("Kind{i}"), module: 2, fields, copy: true });
        let a = b.w.adts.len() - 1;
        let cast = ["u8", "u32", "i64", "usize"][i % 4];
        let make = b.f(Owner::Adt(a), "make", vec![], vec![("seed", I64, false)], Adt(a), rope![P::Adt(a), format!(" {{ key: seed % {M}, code: (seed & {}) as {cast}{extra} }}", 63 + i)]);
        let num = b.f(Owner::Adt(a), "num", vec![], vec![("self", rf(Adt(a)), false)], I64,
            rope![format!("self.key + self.code as i64 * {}{}", i + 2, if words > 0 { " + self.words[1]" } else { "" })]);
        for f in [make, num] { b.w.funcs[f].module = 2; }
        v.kinds.push((a, make, num));
    }
    v
}
