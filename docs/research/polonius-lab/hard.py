"""hard.py OUT : programs that press the solver, each in several sizes, one directory a program with its facts as ui_facts.py makes them.
Several are patterns after the names in rust-lang/rust#166954 (guards, chains, ladders, tables that a build script fills), written anew."""
import concurrent.futures, os, sys
import ui_facts_lib as facts

HEAD = "use std::collections::HashMap;\npub struct Node { pub value: u32, pub next: Option<Box<Node>> }\npub fn cond() -> bool { std::hint::black_box(true) }\n"


def lines(n, text):
    return "\n".join(text.replace("#", str(i)) for i in range(n))


def lookup(n):
    """Only Polonius: the lookup that inserts when nothing is found, n times in one body."""
    return "pub fn f<'m>(m: &'m mut HashMap<u32, String>) -> &'m mut String {\n" + lines(n, "    if let Some(x) = m.get_mut(&#) { return x; }\n    m.insert(#, String::new());") + "\n    m.get_mut(&0).unwrap()\n}"


def lookup_in_large(n):
    """Only Polonius: one such lookup at the start of a body with n other statements that borrow."""
    return "pub fn f<'m>(m: &'m mut HashMap<u32, String>, v: &mut Vec<u32>) -> &'m mut String {\n    if let Some(x) = m.get_mut(&1) { return x; }\n    m.insert(1, String::new());\n" + lines(n, "    let a# = &mut *v; a#.push(#); if a#.len() > # { v.clear(); }") + "\n    m.get_mut(&0).unwrap()\n}"


def lookup_in_loop(n):
    """Only Polonius: a loop with n ways to return early with a borrow."""
    return "pub fn f<'m>(m: &'m mut HashMap<u32, String>, mut i: u32) -> &'m mut String {\n    loop {\n        i += 1;\n        match i {\n" + lines(n, "            # => { if let Some(x) = m.get_mut(&i) { return x; } m.remove(&#); }") + "\n            _ => { m.clear(); }\n        }\n    }\n}"


def lending(n):
    """Only Polonius: the filter over an iterator that lends from itself, n in a row."""
    trait = "pub trait Lend { type Item<'a> where Self: 'a; fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>; }\npub struct Filter<I, P> { iter: I, p: P }\n"
    body = lines(n, "        while let Some(x) = self.iter.next() { if (self.p)(&x) { return Some(x); } }")
    return trait + "impl<I: Lend, P> Lend for Filter<I, P> where P: FnMut(&I::Item<'_>) -> bool {\n    type Item<'a> = I::Item<'a> where Self: 'a;\n    fn next<'a>(&'a mut self) -> Option<I::Item<'a>> {\n" + body + "\n        None\n    }\n}"


def cursor(n):
    """Valid: n walks down a list with a cursor; assigning to it ends the loans, though the lifetime goes on."""
    return "pub fn f(mut list: &mut Node) {\n" + lines(n, "    while list.next.is_some() { list.value += #; if list.value == 7 { break; } list = list.next.as_mut().unwrap(); }") + "\n    list.value = 1;\n}"


def reborrow(n):
    """Valid: a chain of reborrows, given back in the opposite order."""
    uses = "\n".join(f"    *x{i} += 1;" for i in range(n, 0, -1))
    return "pub fn f(x0: &mut u32) {\n" + "\n".join(f"    let x{i + 1} = &mut *x{i};" for i in range(n)) + "\n" + uses + "\n    *x0 = 2;\n}"


def ladder(n):
    """Valid: a reference that may point to one more place after each condition."""
    return "pub fn f(a: &mut [u32; 4]) -> u32 {\n" + lines(n, "    let mut v# = #;") + "\n    let mut p = &mut a[0];\n" + lines(n, "    if cond() { p = &mut v#; }\n    *p += 1;") + "\n    *p\n}"


def ladder_used(n):
    """Invalid: the same, and each variable is read while the reference may still point to it."""
    return ladder(n).replace("    *p += 1;", "    *p += 1;", 1).replace("\n    *p\n}", "\n" + lines(n, "    let _r# = v#;") + "\n    *p\n}")


def guards(n):
    """Valid: a match with n guards that look at the value."""
    return "pub fn f(mut x: Option<String>) -> usize {\n    let r = match x {\n" + lines(n, "        Some(ref s) if s.len() == # => s.len() + #,") + "\n        Some(ref mut s) => { s.clear(); 0 }\n        None => 1,\n    };\n    x = None;\n    drop(x);\n    r\n}"


def table(n):
    """Valid: what build scripts do: n calls in one body, each with temporaries."""
    return "pub fn f(m: &mut HashMap<String, Vec<String>>) {\n" + lines(n, '    m.entry("k#".to_string()).or_default().push(format!("{}", m_len(&"v#".to_string())));') + "\n}\nfn m_len(s: &str) -> usize { s.len() }"


def collect(n):
    """Valid: n loans that all go into one vector, which is used at the end; then each lender is changed."""
    return "pub fn f() -> usize {\n" + lines(n, "    let mut a# = String::new();") + "\n    let mut v: Vec<&mut String> = Vec::new();\n" + lines(n, "    v.push(&mut a#);") + "\n    let k = v.len();\n    v[0].clear();\n" + lines(n, "    a#.clear();") + "\n    k\n}"


def collect_loop(n):
    """Valid: a loop in which n loans go into a vector made in the loop."""
    return "pub fn f() -> usize {\n" + lines(n, "    let mut a# = String::new();") + "\n    let mut k = 0;\n    while cond() {\n    let mut v: Vec<&mut String> = Vec::new();\n" + lines(n, "    v.push(&mut a#);") + "\n    k += v.len();\n" + lines(n, "    a#.clear();") + "\n    }\n    k\n}"


def arms(n):
    """Valid: a loop around a match with n arms that each borrow the same state."""
    return "pub struct S { a: Vec<u32>, b: String }\npub fn f(s: &mut S, input: &[u32]) {\n    for i in input {\n        match *i {\n" + lines(n, "            # => { let a = &mut s.a; a.push(#); let l = a.len(); s.b.clear(); if l > 9 { s.a.clear(); } }") + "\n            _ => s.a.clear(),\n        }\n    }\n}"


def lifetimes(n):
    """Valid: a struct with n lifetimes, passed on and changed."""
    params = ", ".join(f"'a{i}" for i in range(n))
    fields = ", ".join(f"f{i}: &'a{i} mut u32" for i in range(n))
    fill = ", ".join(f"f{i}: &mut v{i}" for i in range(n))
    return f"pub struct S<{params}> {{ {fields} }}\nfn id<{params}>(s: S<{params}>) -> S<{params}> {{ s }}\npub fn f() -> u32 {{\n" + lines(n, "    let mut v# = #;") + f"\n    let s = S {{ {fill} }};\n    let s = id(s);\n    let s = if cond() {{ id(s) }} else {{ s }};\n" + lines(n, "    *s.f# += 1;") + "\n    drop(s);\n" + lines(n, "    v# += 1;") + "\n    v0\n}"


def errors(n):
    """Invalid: n places that each break the rules in a simple way."""
    return "pub fn f(v: &mut Vec<u32>) {\n" + lines(n, "    let a# = &v[0]; v.push(#); let _u# = *a#;") + "\n}"


SIZES = {lookup: (1, 4, 16, 64, 128), lookup_in_large: (1, 10, 100, 400), lookup_in_loop: (1, 10, 50, 150), lending: (1, 4, 16, 48), cursor: (1, 4, 16, 64), reborrow: (4, 32, 128, 256),
         ladder: (4, 32, 128, 256), ladder_used: (4, 32, 128), guards: (4, 32, 128, 256), table: (4, 32, 128, 400), collect: (4, 32, 128, 256), collect_loop: (4, 32, 128), arms: (4, 32, 128, 300),
         lifetimes: (4, 16, 48), errors: (1, 16, 128)}


def main():
    out = os.path.abspath(sys.argv[1])
    os.makedirs(f"{out}/src", exist_ok=True)
    jobs = []
    for make, sizes in SIZES.items():
        for n in sizes:
            path = f"{out}/src/{make.__name__}_{n:03}.rs"
            with open(path, "w") as f:
                f.write("//@ edition: 2021\n" + HEAD + make(n) + "\n")
            jobs.append((path, f"{out}/facts/{make.__name__}_{n:03}"))
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for (path, _), (old, new, other) in zip(jobs, pool.map(lambda j: facts.one(*j), jobs)):
            print(os.path.basename(path), "errors with NLL", len(old), "Polonius", len(new), "others", other[:3])


main()
