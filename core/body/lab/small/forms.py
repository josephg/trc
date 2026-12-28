#!/usr/bin/env python3
"""On leaf: forms.py : writes forms.txt, the forms of Rust that `derust-body-lab .. read` must not call wrong, one in a line, as they stand in a
function. rustc is the judge: a form counts if it takes it behind a `cfg` that cuts it out, where names and types mean nothing."""
import concurrent.futures
import os
import re
import subprocess
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
TOOL = os.path.join(HERE, "../../../../tools/skipcheck.py")
# Beside those of skipcheck.py, whose arms are cut apart at each `|`.
ARMS = """1 | 2 => a,; 1 => |a, b| a,; 1 => move |a, b| { a },; 1 if |a, b| c => d,; a @ (1 | 2) => b,; _ => |a: V<A, B>| -> V<A, B> { c },; | 1 | 2 => a,
_ => a == |b, c| d,; 1 if let Some(x) = a && b => c,; 1 if a && let Some(x) = b => c,; 1 if (let_ == 1) => c,; A | B if c => {}; &(A | B) => c,; (A | B, C) => d,
[A | B, ..] => c,; A { a: B | C, .. } => d,; ref a @ B(_) => c,; mut a @ (1 | 2) => b,; a @ 1.. => b,; 1.. => b,; A::B..=A::C => d,; <A>::B => c,; -1.0..=1.0 => a,
box_ => a,; _ => 'a: while b { }; _ => const { 1 },; _ => async { 1 },; _ => &raw const a,; _ => ..,; _ => a..,; _ => break 'a b,; _ => return a..b,"""
MORE = """if a && let Some(b) = c { }; if let Some(a) = b && let Some(c) = d && e { }; while a && let Some(b) = c { }; let Some(a) = b else { return }; let (a | b) = c
let A { a, ref b, mut c, ref mut d, .. } = e; let [a, b @ .., c] = d; let [a, ..] = b; let (.., a) = b; let &(ref a, _) = b; let a @ B { .. } = c; let 1..=2 = a else { return }
a.0.0; a.0 .0; a.b.0.c(); a[b][c].d; a?.b?.c()?; *a.b; -a.b; !a.b(); &*a; &mut *a; &&mut a; *&a; **a; - -a; !!a; (a)(b); a()(b); a.b()(c); (a.b)(c); [a; 3]; [a; N]; [a, b,]; (a,)
a as u8 as u16; a as *const _ as *mut B; a as usize < b; a as fn() -> B; a as &dyn Fn(A) -> B; a & b == c; a | b & c ^ d; a << b >> c; a == b && c != d || e; a = b = c; a += b * c; a = |b| c
(a, b) = (c, d); [a, b] = c; A { a: b, .. } = c; A(a, _) = b; (a.b, c[0]) = d; ((a, b), c) = d; (.., a) = b; _ = a; a[b] += c; *a += b; a.b <<= c; a..=b; (a..b).c(); a..b == c..d
return; return a; break; break a; continue 'a; break 'a; return return a; || return; |a| break; loop { break loop { } }; 'a: for b in c { }; 'a: while b { }; 'a: { break 'a }
if a { } else if let B = c { } else { }; if a { b } else { c } as d; match a { } ; match (a) { _ => { } }; match a { b => { } c => { } }; match a { _ if b => c, _ => d, }
unsafe { a } + b; { a }.b(); { a } ; (match a { _ => b }).c; match a { _ => b }.c = d; if a { b } else { c }.d()?; loop { }.a; -{ a }; &{ a }; a + { b }; a + if b { c } else { d }
|a, b: &C| -> D { e }; |&a, &(b, c)| d; |A { a, .. }| b; |_| (); |[a, b]: [C; 2]| d; |mut a| a; |a @ B(_)| c; move || a; || || a; |a| |b| c; || { a }; || -> A { b }; || async { a }
A::<B>::c::<D>(e); A::<'a, B, 3>::c(); <A as B>::C; <A as B>::C { d: e }; <A>::b::<C>(d); <[A]>::b(c); <&A>::b(c); <dyn A>::b(c); <A as B<C>>::D::<E>::f(g); <(A, B)>::c(); <fn(A) -> B>::c()
A::B { c, d: e, ..f }; A::<B> { c }; Self::A(b); Self(a); Self { a, ..b }; crate::a::b(c); self::a(b); super::super::a(b); ::a::b(c); a::b!{ c }; a!(b).c; a![b][c]; a!{ b } ; a!(b)?
"a"; b"a"; c"a"; r"a"; r#"a"#; br"a"; br#"a"#; 'a'; b'a'; '\\n'; '\\u{1f600}'; "\\x41"; 1; 1u8; 1_000; 0xff_u8; 0b1; 0o7; 1.0; 1.; 1e3; 1e-3; 1.0f32; 1f64; 1_f32; true
let a: fn(b: C, _: D) -> E = f; let a: extern "C" fn(B, ...) = c; let a: for<'b> fn(&'b C) -> &'b D = e; let a: &'static mut B = c; let a: *mut B = c; let a: [B; 3] = c; let a: [B; { 3 }] = c
let a: impl_ = b; let a: B<'_, C, 3, D = E> = f; let a: Box<dyn A + B + 'static> = c; let a: &(dyn A + B) = c; let a: <B as C>::D<E> = f; let a: B::C::D = e; let a: ! = b; let a: _ = b; let a: () = b; let a: (B,) = c
let a: Box<dyn for<'b> Fn(&'b C) -> D> = e; let a: B<{ C + 1 }> = d; let a: B<-1> = c; let a: B<true, 'c'> = d; let a: unsafe extern "C" fn() = b; let a: &dyn Fn() = b; let a: B<dyn C<D = E>> = f
yield_; union; auto; default; raw; safe; a.await?; a.await.b; a.b.await; async { a.await }; async move { a }; async || a; async move |a| b; const { a } + 1; unsafe { a.b() }.c
fn f() { } a; struct A; a; const A: B = c; a; use a::b; c; impl A { fn b(&self) { } } c; macro_rules! a { () => { } } a!(); static A: B = c; a; enum A { B } a; let a; a = b; ;; ; let a = b; ;"""


def candidates():
    """Statements and arms, the good and the bad."""
    with open(TOOL) as f:
        source = f.read()
    names = {}
    exec(source[source.index("exprs='''") : source.index("fields=[")], names)
    forms = names["stmts"] + names["items"] + names["exprs"]
    # `;` also separates here, so some of these are cut in two; both may be Rust.
    forms += [x.strip() for line in MORE.split("\n") for x in line.split("; ")]
    arms = names["arms"] + [x.strip() for line in ARMS.split("\n") for x in line.split("; ")]
    for arm in arms:
        forms += [f"match 3 {{ {arm} 3 => 4, _ => 5 }}", f"match 3 {{ 3 => 4, _ => 5, {arm.rstrip(',')} }}"]
    return list(dict.fromkeys(x for x in forms if x))


def is_rust(form, folder, i):
    path = f"{folder}/{i}.rs"
    with open(path, "w") as f:
        f.write(f"#![allow(unused)]\nfn main() {{ #[cfg(off)] {{ {form} }} }}\n")
    command = ["rustc", "+1.101.0", "--edition", "2024", "--cap-lints=allow", "--emit=metadata", "-o", f"{path}.meta", path]
    return subprocess.run(command, capture_output=True).returncode == 0


def main():
    forms = candidates()
    with tempfile.TemporaryDirectory() as folder, concurrent.futures.ThreadPoolExecutor(int(os.environ.get("CORES", 4))) as pool:
        valid = list(pool.map(lambda x: is_rust(x[1], folder, x[0]), enumerate(forms)))
    good = [x for x, ok in zip(forms, valid) if ok]
    out = os.environ.get("OUT", "/scratch/derust/core-body/small") + "/forms.txt"
    with open(out, "w") as f:
        f.write("// Forms that rustc takes: written by forms.py.\n" + "".join(re.sub(r"\s+", " ", x) + "\n" for x in good))
    print(f"{len(good)} of {len(forms)} forms are Rust: {out}")


if __name__ == "__main__":
    main()
