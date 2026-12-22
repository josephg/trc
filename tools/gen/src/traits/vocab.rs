//! Module `vocab`: traits that nearly all types implement, and a few types around them. Also derives the impls of
//! these traits from the fields of a type.
use super::model::*;

/// Ids of the vocabulary. Those of level 2 are `usize::MAX` in level 1, and `dup` in level 2.
pub struct Vocab {
    pub level: u8,
    pub sink: usize,
    pub make: usize,
    pub digest: usize,
    pub rank: usize,
    pub dup: usize,
    pub tagged: usize,
    pub conv: usize,
    pub stream: usize,
    pub fold: usize,
    pub tally: usize,
    pub seq: usize,
    pub step: usize,
    pub count: usize,
    pub drain: usize,
    pub take: usize,
    pub pairs: usize,
    pub seq_new: usize,
    pub seq_push: usize,
}
/// First level free for other traits.
pub const LEVELS: u32 = 20;

/// Memory for `Seq`; in the root.
pub const SUPPORT: &str = r#"
extern "C" {
    fn malloc(size: usize) -> *mut u8;
}

static CELLS: [u32; 4] = [11, 222, 3333, 44444];

/// Uninitialised memory; never freed.
pub fn grab(size: usize) -> *mut u8 {
    unsafe { malloc(size) }
}

pub fn cell_at(i: u64) -> &'static u32 {
    &CELLS[(i % 4) as usize]
}
"#;

pub fn sig(name: &str, recv: Recv, params: &[(&str, Ty)], ret: Ty, cost: u64, level: u32) -> Sig {
    Sig { name: name.into(), recv, gens: Gens::default(), params: params.iter().map(|(n, t)| (n.to_string(), t.clone())).collect(), ret, life: false, cost, level }
}
fn method(sig: Sig, body: Option<R>) -> Method {
    Method { sig, body, doc: String::new() }
}
pub fn gens(params: &[u8], preds: Vec<Pred>) -> Gens {
    Gens { params: params.to_vec(), preds, wher: false }
}
fn me() -> Ty {
    Ty::Param(SELF)
}

impl World {
    /// Call of a trait method; the receiver is given with its kind.
    #[allow(clippy::too_many_arguments)]
    pub fn mc(&self, tr: usize, name: &str, me: &Ty, targs: Vec<Ty>, v: Option<Ty>, recv: Option<(R, Pk)>, args: Vec<R>) -> R {
        let m = self.method(tr, name);
        let style = if recv.is_some() { Style::Dot } else { Style::Path };
        vec![P::Call(Box::new(Call { f: Callee::Method { tr, args: targs, me: me.clone(), m, v }, style, infer: true, recv, args }))]
    }
    fn module(&mut self, name: &str) -> usize {
        self.mods.push(Mod { name: name.into(), items: vec![] });
        self.mods.len() - 1
    }
    #[allow(clippy::too_many_arguments)]
    fn vocab_trait(&mut self, name: &str, x: bool, supers: Vec<usize>, assoc: Vec<(String, Vec<usize>)>, consts: Vec<(String, Ty, Option<R>)>, methods: Vec<Method>, level: u32, doc: &str) -> usize {
        let id = self.traits.len();
        self.traits.push(Trait {
            name: name.into(), module: 1, gens: gens(if x { &[X] } else { &[] }, vec![]), supers, assoc, consts, methods, level, blanket: false,
            doc: format!("/// {doc}\n"),
        });
        self.mods[1].items.push(Item::Trait(id));
        id
    }
    fn vocab_adt(&mut self, name: &str, arity: usize, kind: Kind, fields: Vec<(&str, Ty)>, doc: &str) -> usize {
        let id = self.adts.len();
        let v = Variant { name: String::new(), shape: Shape::Named, fields: fields.into_iter().map(|(n, t)| (n.to_string(), t)).collect() };
        self.adts.push(Adt {
            name: name.into(), module: 1, arity, kind, variants: vec![v], clone: false, copy: false, inh: gens(&[T, U][..arity], vec![]),
            doc: format!("/// {doc}\n"),
        });
        self.mods[1].items.push(Item::Adt(id));
        id
    }
    /// An impl with these methods; all others must be provided.
    pub fn plain_impl(&mut self, module: usize, tr: usize, args: Vec<Ty>, me: Ty, g: Gens, assoc: Vec<Ty>, consts: Vec<Option<R>>, bodies: Vec<(&str, R)>) -> usize {
        let mut b: Vec<Option<R>> = vec![None; self.traits[tr].methods.len()];
        for (n, r) in bodies {
            b[self.method(tr, n)] = Some(r);
        }
        let i = self.add_impl(Impl { tr, args, me, gens: g, assoc, consts, bodies: b, module, projs: true });
        self.mods[module].items.push(Item::Impl(i));
        i
    }
}

pub fn build(w: &mut World, level: u8) -> Vocab {
    let two = level == 2;
    let none = usize::MAX;
    for (name, supers) in [("Clone", vec![]), ("Copy", vec![CLONE])] {
        w.traits.push(Trait {
            name: name.into(), module: 0, gens: Gens::default(), supers, assoc: vec![], consts: vec![], methods: vec![], level: 0, blanket: false, doc: String::new(),
        });
    }
    w.module("");
    w.module("vocab");
    w.module("kinds");

    // Sink
    let absorb = |w: &World, tr: usize, e: &str| w.mc(tr, "absorb", &me(), vec![], None, Some((vec![P::This], Pk::Mut)), vec![rp![e]]);
    let sink = w.vocab_trait("Sink", false, vec![], vec![], vec![], vec![
        method(sig("absorb", Recv::Mut, &[("word", U64)], Ty::Unit, 2, 1), None),
        method(sig("total", Recv::Ref, &[], U64, 2, 1), None),
        method(sig("absorb_pair", Recv::Mut, &[("a", U64), ("b", U64)], Ty::Unit, 6, 2), Some(vec![])),
    ], 1, "Takes words, like a hasher.");
    let b = fill("$0;\n$1;\n", &[absorb(w, sink, "a"), absorb(w, sink, "b")]);
    w.traits[sink].methods[2].body = Some(b);

    // Make
    let make = w.vocab_trait("Make", false, vec![], vec![], vec![], vec![method(sig("make", Recv::None, &[("seed", U64)], me(), 8, 3), None)], 3, "Values from a number.");

    // Digest
    let mut feed = sig("feed", Recv::Ref, &[("out", mt(&Ty::Param(V)))], Ty::Unit, 10, 5);
    feed.gens = gens(&[V], vec![pred(V, sink)]);
    let digest = w.vocab_trait("Digest", false, vec![], vec![], vec![], vec![method(feed, None), method(sig("digest", Recv::Ref, &[], U64, 16, 6), Some(vec![]))], 5, "Values that can be hashed.");
    let fold = w.vocab_adt("Fold", 0, Kind::Opaque, vec![("acc", U64)], "The usual `Sink`.");
    let tally = w.vocab_adt("Tally", 0, Kind::Opaque, vec![("count", U64), ("sum", U64)], "A `Sink` that also counts.");
    let (tf, tt) = (Ty::Adt(fold, vec![]), Ty::Adt(tally, vec![]));
    let b = fill("let mut fold = $0;\n$1;\n$2\n", &[
        w.mc(make, "make", &tf, vec![], None, None, vec![rp!["17"]]),
        w.mc(digest, "feed", &me(), vec![], Some(tf.clone()), Some((vec![P::This], Pk::Ref)), vec![rp!["&mut fold"]]),
        w.mc(sink, "total", &tf, vec![], None, Some((rp!["fold"], Pk::Value)), vec![]),
    ]);
    w.traits[digest].methods[1].body = Some(b);
    let none_g = Gens::default;
    w.plain_impl(1, sink, vec![], tf.clone(), none_g(), vec![], vec![], vec![("absorb", fill("$s.acc = mix($s.acc, word);\n", &[])), ("total", fill("$s.acc\n", &[]))]);
    w.plain_impl(1, make, vec![], tf.clone(), none_g(), vec![], vec![], vec![("make", rp![P::Ctor(tf.clone(), None, true), " { acc: seed }\n"])]);
    w.plain_impl(1, sink, vec![], tt.clone(), none_g(), vec![], vec![], vec![
        ("absorb", fill("$s.count = $s.count.wrapping_add(1);\n$s.sum = $s.sum.wrapping_add(word);\n", &[])),
        ("total", fill("mix($s.count, $s.sum)\n", &[])),
        ("absorb_pair", fill("$s.count = $s.count.wrapping_add(2);\n$s.sum = $s.sum.wrapping_add(a ^ b);\n", &[])),
    ]);
    w.plain_impl(1, make, vec![], tt.clone(), none_g(), vec![], vec![], vec![("make", rp![P::Ctor(tt.clone(), None, true), " { count: 0, sum: seed }\n"])]);

    // Rank
    let mut top = sig("top", Recv::Ref, &[("other", rf(&me()))], rf(&me()), 50, 8);
    top.life = true;
    let rank = w.vocab_trait("Rank", false, vec![digest], vec![], vec![], vec![
        method(sig("rank", Recv::Ref, &[], U32, 4, 7), None),
        method(sig("outranks", Recv::Ref, &[("other", rf(&me()))], BOOL, 44, 8), Some(vec![])),
        method(top, Some(vec![])),
    ], 7, "Values with an order.");
    let on = |w: &World, tr: usize, m: &str, r: &str, args: Vec<R>| w.mc(tr, m, &me(), vec![], None, Some((if r == "self" { vec![P::This] } else { rp![r] }, Pk::Ref)), args);
    let (r1, r2) = (on(w, rank, "rank", "self", vec![]), on(w, rank, "rank", "other", vec![]));
    let b = fill("if $0 != $1 {\n    return $0 > $1;\n}\n$2 > $3\n", &[r1, r2, on(w, digest, "digest", "self", vec![]), on(w, digest, "digest", "other", vec![])]);
    w.traits[rank].methods[1].body = Some(b);
    let b = fill("if $0 {\n    other\n} else {\n    $s\n}\n", &[on(w, rank, "outranks", "other", vec![vec![P::This]])]);
    w.traits[rank].methods[2].body = Some(b);

    let dup = if two { CLONE } else {
        w.vocab_trait("Dup", false, vec![], vec![], vec![], vec![method(sig("dup", Recv::Ref, &[], me(), 8, 9), None)], 9, "Values that can be copied.")
    };

    // Seq
    let t = Ty::Param(T);
    let seq = w.vocab_adt("Seq", 1, Kind::Opaque, vec![("ptr", Ty::Ptr(Box::new(t.clone()))), ("len", USIZE), ("cap", USIZE)], "A growable array.");
    let st = Ty::Adt(seq, vec![t.clone()]);
    let first = w.funcs.len();
    let mut get = sig("get", Recv::Ref, &[("i", USIZE)], rf(&t), 2, 0);
    get.level = u32::MAX; // panics if out of range: only for code written here
    let mut grow = sig("grow", Recv::Mut, &[], Ty::Unit, 12, 0);
    grow.level = u32::MAX;
    let mut first_or = sig("first_or", Recv::Ref, &[("other", rf(&t))], rf(&t), 3, 0);
    first_or.life = true;
    let bodies = [
        (sig("new", Recv::None, &[], st.clone(), 3, 0), fill("$0 { ptr: grab(2 * core::mem::size_of::<$1>()) as *mut $1, len: 0, cap: 2 }\n", &[vec![P::Ctor(st.clone(), None, true)], rp![&t]])),
        (sig("push", Recv::Mut, &[("item", t.clone())], Ty::Unit, 10, 0), fill("if $s.len == $s.cap {\n    $s.grow();\n}\nunsafe {\n    $s.ptr.add($s.len).write(item);\n}\n$s.len += 1;\n", &[])),
        (grow, fill("let cap = $s.cap * 2;\nlet ptr = grab(cap * core::mem::size_of::<$0>()) as *mut $0;\nfor i in 0..$s.len {\n    unsafe {\n        ptr.add(i).write($s.ptr.add(i).read());\n    }\n}\n$s.ptr = ptr;\n$s.cap = cap;\n", &[rp![&t]])),
        (sig("len", Recv::Ref, &[], USIZE, 1, 0), fill("$s.len\n", &[])),
        (get, fill("if i >= $s.len {\n    stop();\n}\nunsafe { &*$s.ptr.add(i) }\n", &[])),
        (first_or, fill("if $s.len == 0 {\n    other\n} else {\n    unsafe { &*$s.ptr }\n}\n", &[])),
    ];
    for (s, body) in bodies {
        w.funcs.push(Func { sig: s, adt: Some(seq), module: 1, body, doc: String::new(), called: true });
    }
    w.mods[1].items.push(Item::Inherent(seq));
    // Calls inside `Seq` go through ropes as well, since instances are found by them.
    let inherent = |f: usize, t: &Ty, recv: Option<(R, Pk)>, args: Vec<R>| -> R {
        vec![P::Call(Box::new(Call { f: Callee::Func(f, sub(&[(T, t.clone())])), style: Style::Path, infer: true, recv, args }))]
    };
    let (new, push, grow, len, get) = (first, first + 1, first + 2, first + 3, first + 4);
    w.funcs[push].body = fill("if $s.len == $s.cap {\n    $0;\n}\nunsafe {\n    $s.ptr.add($s.len).write(item);\n}\n$s.len += 1;\n", &[inherent(grow, &t, Some((vec![P::This], Pk::Mut)), vec![])]);
    let this_get = |i: &str| inherent(get, &t, Some((vec![P::This], Pk::Ref)), vec![rp![i]]);
    let this_len = inherent(len, &t, Some((vec![P::This], Pk::Ref)), vec![]);
    let made = w.mc(make, "make", &t, vec![], None, None, vec![rp!["seed ^ i"]]);
    w.plain_impl(1, make, vec![], st.clone(), gens(&[T], vec![pred(T, make)]), vec![], vec![], vec![(
        "make", fill("let mut seq = $0;\nfor i in 0..seed % 4 {\n    $1;\n}\nseq\n", &[inherent(new, &t, None, vec![]), inherent(push, &t, Some((rp!["seq"], Pk::Value)), vec![made])]),
    )]);
    let out = |w: &World, e: R| w.mc(sink, "absorb", &Ty::Param(V), vec![], None, Some((rp!["out"], Pk::Mut)), vec![e]);
    let feed_on = |w: &World, t: &Ty, r: R, pk: Pk| w.mc(digest, "feed", t, vec![], Some(Ty::Param(V)), Some((r, pk)), vec![rp!["out"]]);
    let b = fill("$0;\nfor i in 0..$1 {\n    $2;\n}\n", &[out(w, rp![&this_len, " as u64"]), this_len.clone(), feed_on(w, &t, this_get("i"), Pk::Ref)]);
    w.plain_impl(1, digest, vec![], st.clone(), gens(&[T], vec![pred(T, digest)]), vec![], vec![], vec![("feed", b)]);
    if !two {
        let copy = w.mc(dup, "dup", &t, vec![], None, Some((this_get("i"), Pk::Ref)), vec![]);
        let b = fill("let mut seq = $0;\nfor i in 0..$1 {\n    $2;\n}\nseq\n", &[inherent(new, &t, None, vec![]), this_len.clone(), inherent(push, &t, Some((rp!["seq"], Pk::Value)), vec![copy])]);
        w.plain_impl(1, dup, vec![], st.clone(), gens(&[T], vec![pred(T, dup)]), vec![], vec![], vec![("dup", b)]);
    }

    let mut voc = Vocab {
        level, sink, make, digest, rank, dup, tagged: none, conv: none, stream: none, fold, tally, seq, step: none, count: none, drain: none, take: none, pairs: none,
        seq_new: new, seq_push: push,
    };
    if !two {
        return voc;
    }

    // Tagged, Conv
    let tagged = w.vocab_trait("Tagged", false, vec![], vec![], vec![("TAG".into(), U64, None), ("WIDTH".into(), U32, Some(rp!["8"]))], vec![
        method(sig("tag", Recv::Ref, &[], U64, 2, 12), Some(vec![])),
    ], 11, "Types with a number.");
    w.traits[tagged].methods[0].body = Some(rp!["(", P::Const(me(), tagged, 0), " << 3) ^ ", P::Const(me(), tagged, 1), " as u64\n"]);
    let conv = w.vocab_trait("Conv", true, vec![], vec![], vec![], vec![method(sig("conv", Recv::Ref, &[], Ty::Param(X), 20, 13), None)], 13, "Conversion to another type.");

    // Stream
    let step = w.vocab_adt("Step", 1, Kind::Enum, vec![], "What a `Stream` gives.");
    w.adts[step].variants = vec![
        Variant { name: "Done".into(), shape: Shape::Unit, fields: vec![] },
        Variant { name: "Yield".into(), shape: Shape::Tuple, fields: vec![(String::new(), t.clone())] },
    ];
    let stream = w.traits.len();
    let item = |t: &Ty| Ty::Proj(Box::new(t.clone()), stream, 0);
    let step_of = |t: &Ty| Ty::Adt(step, vec![t.clone()]);
    w.vocab_trait("Stream", false, vec![], vec![("Item".into(), vec![digest])], vec![], vec![
        method(sig("next", Recv::Mut, &[], step_of(&item(&me())), 12, 15), None),
        method(sig("tally", Recv::Mut, &[], U64, 200, 16), Some(vec![])),
        method(sig("skip_some", Recv::Mut, &[("n", USIZE)], BOOL, 60, 16), Some(vec![])),
    ], 15, "A sequence of values, all of them finite.");
    let next = w.mc(stream, "next", &me(), vec![], None, Some((vec![P::This], Pk::Mut)), vec![]);
    let variant = |t: &Ty, v: &str| vec![P::Ctor(step_of(t), Some(v.into()), true)];
    let b = fill("let mut acc = 1;\nwhile let $0(item) = $1 {\n    acc = mix(acc, $2);\n}\nacc\n", &[
        variant(&item(&me()), "Yield"), next.clone(), w.mc(digest, "digest", &item(&me()), vec![], None, Some((rp!["item"], Pk::Value)), vec![]),
    ]);
    w.traits[stream].methods[1].body = Some(b);
    let b = fill("for _ in 0..n {\n    if let $0 = $1 {\n        return false;\n    }\n}\ntrue\n", &[variant(&item(&me()), "Done"), next]);
    w.traits[stream].methods[2].body = Some(b);

    let u = Ty::Param(U);
    let count = w.vocab_adt("Count", 0, Kind::Opaque, vec![("at", U64), ("end", U64)], "Counts up.");
    let drain = w.vocab_adt("Drain", 1, Kind::Opaque, vec![("seq", st.clone()), ("at", USIZE)], "The items of a `Seq`.");
    let take = w.vocab_adt("Take", 1, Kind::Opaque, vec![("inner", t.clone()), ("left", USIZE)], "The first items of a stream.");
    let pairs = w.vocab_adt("Pairs", 2, Kind::Opaque, vec![("left", t.clone()), ("right", u.clone())], "Two streams side by side.");
    let ty = |a: usize, v: Vec<Ty>| Ty::Adt(a, v);
    let (tc, td, tk, tp) = (ty(count, vec![]), ty(drain, vec![t.clone()]), ty(take, vec![t.clone()]), ty(pairs, vec![t.clone(), u.clone()]));
    let mk = |w: &World, t: &Ty, e: &str| w.mc(make, "make", t, vec![], None, None, vec![rp![e]]);
    let done = |t: &Ty| variant(t, "Done");
    w.plain_impl(1, make, vec![], tc.clone(), none_g(), vec![], vec![], vec![("make", rp![P::Ctor(tc.clone(), None, true), " { at: 0, end: seed % 5 }\n"])]);
    w.plain_impl(1, stream, vec![], tc.clone(), none_g(), vec![U64], vec![], vec![("next", fill("if $s.at >= $s.end {\n    return $0;\n}\n$s.at += 1;\n$1($s.at)\n", &[done(&U64), variant(&U64, "Yield")]))]);
    let b = rp![P::Ctor(td.clone(), None, true), " { seq: ", mk(w, &st, "seed"), ", at: 0 }\n"];
    w.plain_impl(1, make, vec![], td.clone(), gens(&[T], vec![pred(T, make)]), vec![], vec![], vec![("make", b)]);
    let seq_at = |f: usize, args: Vec<R>| inherent(f, &t, Some((rp![P::This, ".seq"], Pk::Value)), args);
    let clone = vec![P::Call(Box::new(Call { f: Callee::Clone(t.clone()), style: Style::Dot, infer: true, recv: Some((seq_at(get, vec![fill("$s.at - 1", &[])]), Pk::Ref)), args: vec![] }))];
    let b = fill("if $s.at >= $0 {\n    return $1;\n}\n$s.at += 1;\n$2($3)\n", &[seq_at(len, vec![]), done(&t), variant(&t, "Yield"), clone]);
    w.plain_impl(1, stream, vec![], td.clone(), gens(&[T], vec![pred(T, digest), pred(T, CLONE)]), vec![t.clone()], vec![], vec![("next", b)]);
    let b = rp![P::Ctor(tk.clone(), None, true), " { inner: ", mk(w, &t, "seed >> 1"), ", left: (seed % 3) as usize }\n"];
    w.plain_impl(1, make, vec![], tk.clone(), gens(&[T], vec![pred(T, make)]), vec![], vec![], vec![("make", b)]);
    let b = fill("if $s.left == 0 {\n    return $0;\n}\n$s.left -= 1;\n$1\n", &[done(&item(&t)), w.mc(stream, "next", &t, vec![], None, Some((rp![P::This, ".inner"], Pk::Value)), vec![])]);
    w.plain_impl(1, stream, vec![], tk, gens(&[T], vec![pred(T, stream)]), vec![item(&t)], vec![], vec![("next", b)]);
    let b = rp![P::Ctor(tp.clone(), None, true), " { left: ", mk(w, &t, "seed"), ", right: ", mk(w, &u, "seed ^ 5"), " }\n"];
    w.plain_impl(1, make, vec![], tp.clone(), gens(&[T, U], vec![pred(T, make), pred(U, make)]), vec![], vec![], vec![("make", b)]);
    let both = Ty::Tup(vec![item(&t), item(&u)]);
    let b = fill("match ($0, $1) {\n    ($2(a), $3(b)) => $4((a, b)),\n    _ => $5,\n}\n", &[
        w.mc(stream, "next", &t, vec![], None, Some((rp![P::This, ".left"], Pk::Value)), vec![]),
        w.mc(stream, "next", &u, vec![], None, Some((rp![P::This, ".right"], Pk::Value)), vec![]),
        variant(&item(&t), "Yield"), variant(&item(&u), "Yield"), variant(&both, "Yield"), done(&both),
    ]);
    w.plain_impl(1, stream, vec![], tp, gens(&[T, U], vec![pred(T, stream), pred(U, stream)]), vec![both], vec![], vec![("next", b)]);
    (voc.tagged, voc.conv, voc.stream, voc.step, voc.count, voc.drain, voc.take, voc.pairs) = (tagged, conv, stream, step, count, drain, take, pairs);

    // Primitives, references and tuples.
    for (i, p) in ["u8", "i16", "u16", "u32", "u64", "i64", "bool", "char"].into_iter().enumerate() {
        let t = Ty::Prim(p);
        let value = match p { "bool" => "seed % 2 == 1".into(), "char" => "(b'a' + (seed % 26) as u8) as char".into(), "u64" => "seed".into(), p => format!("seed as {p}") };
        w.plain_impl(1, make, vec![], t.clone(), none_g(), vec![], vec![], vec![("make", rp![value, "\n"])]);
        let word = if p == "u64" { "*$s" } else { "*$s as u64" };
        let e = out(w, fill(word, &[]));
        w.plain_impl(1, digest, vec![], t.clone(), none_g(), vec![], vec![], vec![("feed", rp![e, ";\n"])]);
        w.plain_impl(1, rank, vec![], t.clone(), none_g(), vec![], vec![], vec![("rank", fill(if p == "u32" { "*$s\n" } else { "*$s as u32\n" }, &[]))]);
        w.plain_impl(1, tagged, vec![], t.clone(), none_g(), vec![], vec![Some(rp![(i + 1).to_string()]), (i % 3 == 0).then(|| rp![(i + 9).to_string()])], vec![]);
        w.plain_impl(1, conv, vec![U64], t.clone(), none_g(), vec![], vec![], vec![("conv", fill(&format!("{word}\n"), &[]))]);
        w.plain_impl(1, conv, vec![U32], t.clone(), none_g(), vec![], vec![], vec![("conv", fill(if p == "u32" { "*$s\n" } else { "*$s as u32\n" }, &[]))]);
    }
    let sref = Ty::Ref(Box::new(U32), true);
    w.plain_impl(1, make, vec![], sref, none_g(), vec![], vec![], vec![("make", rp!["cell_at(seed)\n"])]);
    let rt = rf(&t);
    let inner = || (fill("(**$s)", &[]), Pk::Value);
    let b = feed_on(w, &t, inner().0, Pk::Value);
    w.plain_impl(1, digest, vec![], rt.clone(), gens(&[T], vec![pred(T, digest)]), vec![], vec![], vec![("feed", rp![b, ";\n"])]);
    let b = w.mc(rank, "rank", &t, vec![], None, Some(inner()), vec![]);
    w.plain_impl(1, rank, vec![], rt.clone(), gens(&[T], vec![pred(T, rank)]), vec![], vec![], vec![("rank", rp![b, "\n"])]);
    w.plain_impl(1, tagged, vec![], rt.clone(), gens(&[T], vec![pred(T, tagged)]), vec![], vec![Some(rp![P::Const(t.clone(), tagged, 0), " | 0x100"]), None], vec![]);
    for x in [U64, U32] {
        let p = Pred { ty: t.clone(), tr: conv, args: vec![x.clone()] };
        let b = w.mc(conv, "conv", &t, vec![x.clone()], None, Some(inner()), vec![]);
        w.plain_impl(1, conv, vec![x], rt.clone(), gens(&[T], vec![p]), vec![], vec![], vec![("conv", rp![b, "\n"])]);
    }
    let tt = Ty::Tup(vec![t.clone(), u.clone()]);
    let both = |tr: usize| gens(&[T, U], vec![pred(T, tr), pred(U, tr)]);
    let at = |i: usize| (fill(&format!("$s.{i}"), &[]), Pk::Value);
    let b = rp!["(", mk(w, &t, "seed"), ", ", mk(w, &u, "seed >> 3"), ")\n"];
    w.plain_impl(1, make, vec![], tt.clone(), both(make), vec![], vec![], vec![("make", b)]);
    let b = rp![feed_on(w, &t, at(0).0, Pk::Value), ";\n", feed_on(w, &u, at(1).0, Pk::Value), ";\n"];
    w.plain_impl(1, digest, vec![], tt.clone(), both(digest), vec![], vec![], vec![("feed", b)]);
    let b = rp![w.mc(rank, "rank", &t, vec![], None, Some(at(0)), vec![]), " ^ ", w.mc(rank, "rank", &u, vec![], None, Some(at(1)), vec![]), "\n"];
    w.plain_impl(1, rank, vec![], tt.clone(), both(rank), vec![], vec![], vec![("rank", b)]);
    w.plain_impl(1, tagged, vec![], tt.clone(), both(tagged), vec![], vec![Some(rp!["(", P::Const(t.clone(), tagged, 0), " << 5) ^ ", P::Const(u.clone(), tagged, 0)]), None], vec![]);
    for x in [U64, U32] {
        let p = |q: u8| Pred { ty: Ty::Param(q), tr: conv, args: vec![x.clone()] };
        let call = |w: &World, t: &Ty, i: usize| w.mc(conv, "conv", t, vec![x.clone()], None, Some(at(i)), vec![]);
        let b = rp![call(w, &t, 0), " ^ ", call(w, &u, 1), "\n"];
        w.plain_impl(1, conv, vec![x.clone()], tt.clone(), gens(&[T, U], vec![p(T), p(U)]), vec![], vec![], vec![("conv", b)]);
    }
    voc
}
