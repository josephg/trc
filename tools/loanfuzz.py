#!/usr/bin/env python3
"""loanfuzz.py --cc COMPILER [-n N] [-s SEED] [--per N] [--nll] [--tmp DIR] : loans that go a long way before they count.

Each fn borrows from an owner, sends the loan through closures, adaptors of iterators, `Option` and `Result`, async blocks, `impl Trait`, `Box<dyn ..>`
and fields, then writes to, moves or drops the owner, and uses what came out, or not. Many are errors, the others are valid.
A step takes one kind of value and gives another (STEPS), so what comes out has the right types. rustc says which fns are errors:
the nightly one with -Zpolonius=next, or with --nll that of PATH, and derust then with -C borrowck=nll.
Prints how many fns were what, and each FALSE (only derust rejects it) and MISSED (only rustc does).
"""
import argparse
import collections
import json
import os
import random
import re
import subprocess
import tempfile

import borrowcheck

PRELUDE = """#![allow(warnings)]
use std::{future::Future, rc::Rc, cell::RefCell, collections::HashMap, borrow::Cow};
fn any<T>() -> T { loop {} }
fn eat<T>(_: T) {}
fn run<F: Future>(_: F) -> F::Output { loop {} }
fn same<T>(t: T) -> T { t }
fn call<R>(f: impl FnOnce() -> R) -> R { f() }
fn with<T, R>(t: T, f: impl FnOnce(T) -> R) -> R { f(t) }
fn first<'a>(a: &'a String, _: &String) -> &'a String { a }
struct Keep<T> { t: T, n: usize }
impl<T> Keep<T> { fn new(t: T) -> Self { Keep { t, n: 0 } } fn get(self) -> T { self.t } fn map<U>(self, f: impl FnOnce(T) -> U) -> Keep<U> { Keep { t: f(self.t), n: 1 } } }
struct View<'a> { r: &'a String }
impl<'a> View<'a> { fn get(&self) -> &'a String { self.r } fn short(&self) -> &String { self.r } }
struct Edit<'a> { r: &'a mut String }
impl<'a> Edit<'a> { fn get(self) -> &'a mut String { self.r } fn short(&mut self) -> &mut String { self.r } }
struct Loud<'a>(&'a String);
impl Drop for Loud<'_> { fn drop(&mut self) {} }
trait Show { fn show(&self) -> usize; }
impl Show for &String { fn show(&self) -> usize { 0 } }
impl Show for &mut String { fn show(&self) -> usize { 0 } }
fn hide<'a>(s: &'a String) -> impl Show + 'a { s }
fn hidden(s: &String) -> impl Show + use<'_> { s }
fn all(s: &[String]) -> impl Iterator<Item = &String> { s.iter() }
fn boxed<'a>(i: impl Iterator<Item = &'a String> + 'a) -> Box<dyn Iterator<Item = &'a String> + 'a> { Box::new(i) }
async fn later(s: &String) -> &String { s }
async fn length(s: &String) -> usize { s.len() }
"""

# Owners: how it is made, what borrows from it (kind, expression), what changes it, what only reads it.
OWNERS = [
    ("Vec<String>",
     [("ref", "&{}[0]"), ("iter", "{}.iter()"), ("option", "{}.first()"), ("option", "{}.get(0)"), ("iter", "all(&{})"), ("vec", "{}.iter().collect::<Vec<_>>()"),
      ("mut", "&mut {}[0]"), ("muts", "{}.iter_mut()"), ("mutopt", "{}.first_mut()"), ("option", "{}.iter().next()")],
     ["{}.push(String::new());", "{}[0].push('a');", "drop({});", "{} = vec![];", "{}.clear();", "for x in {}.iter_mut() {{ x.clear(); }}"], "eat({}.len());"),
    ("String",
     [("ref", "&{}"), ("ref", "same(&{})"), ("closure", "|| &{}"), ("future", "async {{ &{} }}"), ("future", "later(&{})"), ("mut", "&mut {}"), ("view", "View {{ r: &{} }}"),
      ("owned", "&{}[..]"), ("owned", "{}.chars()"), ("owned", "length(&{})"), ("mutfn", "|| {}.push('a')")],
     ["{}.push('a');", "drop({});", "{} = String::new();", "{}.clear();"], "eat({}.len());"),
    ("Option<String>",
     [("option", "{}.as_ref()"), ("mutopt", "{}.as_mut()"), ("ref", "{}.as_ref().unwrap()"), ("iter", "{}.iter()"), ("ref", "match &{} {{ Some(x) => x, None => return }}"),
      ("ref", "{}.get_or_insert_with(|| String::new())")],
     ["{} = None;", "drop({});", "{}.take();"], "eat({}.is_some());"),
    ("(String, String)",
     [("ref", "&{}.0"), ("closure", "|| &{}.0"), ("mut", "&mut {}.0"), ("future", "async {{ &{}.0 }}")],
     ["{}.0.push('a');", "{}.1.push('a');", "drop({});", "drop({}.0);", "drop({}.1);"], "eat({}.0.len());"),
    ("HashMap<u32, String>",
     [("option", "{}.get(&1)"), ("iter", "{}.values()"), ("mut", "{}.entry(1).or_default()"), ("mutopt", "{}.get_mut(&1)"), ("vec", "{}.values().collect::<Vec<_>>()")],
     ["{}.insert(1, String::new());", "drop({});", "{}.clear();"], "eat({}.len());"),
    ("Rc<RefCell<String>>",
     [("owned", "{}.borrow()"), ("owned", "{}.clone()"), ("owned", "{}.borrow_mut()")],
     ["drop({});", "{} = any();"], "eat({}.borrow().len());"),
]

# (from, to, how). `owned` ends the walk: what comes out may still hold the loan, or not.
STEPS = [
    ("ref", "ref", "same({})"), ("ref", "ref", "&*{}"), ("ref", "ref", "call(|| {})"), ("ref", "ref", "with({}, |x| x)"), ("ref", "ref", "first({}, &String::new())"),
    ("ref", "ref", "View {{ r: {} }}.get()"), ("ref", "ref", "Keep::new({}).get()"), ("ref", "ref", "({}, 1).0"), ("ref", "ref", "{{ let f = |x| x; f({}) }}"),
    ("ref", "ref", "std::iter::repeat({}).nth(3).unwrap()"), ("ref", "ref", "[{}; 2][1]"), ("ref", "ref", "[1].iter().fold({}, |a, _| a)"),
    ("ref", "ref", "{{ let mut k = None; k.replace({}); k.unwrap() }}"), ("ref", "ref", "{{ let mut k = vec![]; k.push({}); k.pop().unwrap() }}"),
    ("ref", "option", "Some({})"), ("ref", "result", "Ok::<_, String>({})"), ("ref", "view", "View {{ r: {} }}"), ("ref", "vec", "vec![{}]"), ("ref", "iter", "std::iter::once({})"),
    ("ref", "iter", "std::iter::repeat({}).take(2)"), ("ref", "iter", "std::iter::repeat_with(move || same({})).take(2)"), ("ref", "closure", "move || {}"), ("ref", "future", "async move {{ {} }}"),
    ("ref", "future", "later({})"), ("ref", "owned", "hide({})"), ("ref", "owned", "hidden({})"), ("ref", "owned", "Loud({})"), ("ref", "owned", "Box::new({}) as Box<dyn Show + '_>"),
    ("ref", "owned", "{}.len()"), ("ref", "owned", "{}.clone()"), ("ref", "owned", "Cow::Borrowed({})"), ("ref", "owned", "{}.split(',').map(|x| x.trim()).collect::<Vec<_>>()"),
    ("ref", "owned", "{}.chars().filter(|c| *c == 'a').count()"), ("ref", "owned", "{}.as_str()"), ("ref", "owned", "{}.char_indices().map(|(a, _)| a)"), ("ref", "owned", "{}.lines().rev().last()"),
    ("ref", "owned", "Rc::new({})"), ("ref", "owned", "RefCell::new({})"), ("ref", "owned", "move |a: usize| a + {}.len()"), ("ref", "owned", "{}.parse::<u32>()"), ("ref", "owned", "{}.split_once(',')"),
    ("ref", "owned", "Box::new(move |a: usize| a + {}.len()) as Box<dyn Fn(usize) -> usize + '_>"), ("ref", "owned", "std::thread::scope(|s| s.spawn(move || {}.len()).join().unwrap())"),
    ("ref", "owned", "std::thread::scope(|s| s.spawn(move || {}).join().unwrap())"),
    ("iter", "iter", "{}.map(|x| x)"), ("iter", "iter", "{}.map(|x| {{ let y = x; y }})"), ("iter", "iter", "{}.map(same)"), ("iter", "iter", "{}.filter(|x| x.len() > 1)"), ("iter", "iter", "{}.filter_map(|x| Some(x))"),
    ("iter", "iter", "{}.filter_map(Some)"), ("iter", "iter", "{}.flat_map(|x| [x, x])"), ("iter", "iter", "{}.flat_map(|x| vec![x])"), ("iter", "iter", "{}.map(|x| (x, 1)).map(|(a, _)| a)"), ("iter", "iter", "{}.enumerate().map(|(_, x)| x)"),
    ("iter", "iter", "{}.zip(0..).map(|p| p.0)"), ("iter", "iter", "{}.chain(None)"), ("iter", "iter", "{}.skip(1).step_by(2)"), ("iter", "iter", "{}.peekable()"), ("iter", "iter", "{}.scan(0, |n, x| {{ *n += 1; Some(x) }})"),
    ("iter", "iter", "{}.take_while(|x| x.is_empty())"), ("iter", "iter", "{}.map_while(|x| Some(x))"), ("iter", "iter", "{}.inspect(|_| ())"), ("iter", "iter", "boxed({})"), ("iter", "iter", "{}.map(|r| View {{ r }}).map(|v| v.get())"),
    ("iter", "iter", "{}.map(Some).flatten()"), ("iter", "iter", "{}.fuse()"), ("iter", "vec", "{}.collect::<Vec<_>>()"), ("iter", "vec", "{}.partition::<Vec<_>, _>(|x| x.len() > 1).0"), ("iter", "vec", "{}.fold(vec![], |mut v, x| {{ v.push(x); v }})"),
    ("iter", "option", "{}.next()"), ("iter", "option", "{}.last()"), ("iter", "option", "{}.max()"), ("iter", "option", "{}.min_by_key(|x| x.len())"), ("iter", "option", "{}.find(|x| x.len() > 1)"), ("iter", "option", "{}.reduce(|a, b| a)"),
    ("iter", "option", "{}.nth(1)"), ("iter", "option", "{}.find_map(|x| Some(x))"), ("iter", "option", "{}.fold(None, |_, x| Some(x))"), ("iter", "owned", "{}.count()"), ("iter", "owned", "{}.cloned().collect::<Vec<_>>()"),
    ("iter", "owned", "{}.map(|x| x.len()).sum::<usize>()"), ("iter", "owned", "{}.map(|x| (x.len(), x)).collect::<HashMap<_, _>>()"), ("iter", "owned", "{}.map(|x| x.as_str()).collect::<Vec<_>>()"), ("iter", "owned", "{}.any(|x| x.is_empty())"),
    ("iter", "owned", "{}.map(|x| move || x).collect::<Vec<_>>()"), ("iter", "owned", "{}.map(|x| x.clone()).collect::<String>()"), ("iter", "result", "{}.map(|x| Ok(x)).next().unwrap_or(Err(String::new()))"),
    ("iter", "vec", "{}.map(|x| Ok::<_, String>(x)).collect::<Result<Vec<_>, _>>().unwrap()"), ("iter", "vec", "{}.map(|x| Some(x)).collect::<Option<Vec<_>>>().unwrap()"),
    ("vec", "iter", "{}.into_iter()"), ("vec", "option", "{}.pop()"), ("vec", "ref", "{}[0]"), ("vec", "owned", "{}.len()"), ("vec", "option", "{}.first().copied()"), ("vec", "vec", "{{ let mut v = {}; v.sort_by_key(|x| x.len()); v }}"),
    ("vec", "vec", "{{ let mut v = {}; v.retain(|x| x.is_empty()); v }}"), ("vec", "ref", "{}.iter().map(|x| *x).next().unwrap()"), ("vec", "option", "{}.drain(..).next()"), ("vec", "owned", "{}.into_boxed_slice()"),
    ("option", "option", "{}.map(|x| x)"), ("option", "option", "{}.and_then(|x| Some(x))"), ("option", "option", "{}.or(None)"), ("option", "option", "{}.or_else(|| None)"), ("option", "option", "{}.filter(|x| x.len() > 1)"),
    ("option", "option", "{}.map(View::<'_>::get_of)"), ("option", "option", "{}.zip(Some(1)).map(|x| x.0)"), ("option", "option", "{}.take()"), ("option", "ref", "{}.unwrap()"), ("option", "ref", "{}.expect(\"\")"), ("option", "ref", "{}.unwrap_or_else(|| loop {{}})"),
    ("option", "ref", "match {} {{ Some(x) => x, None => return }}"), ("option", "ref", "(|| {})().unwrap()"), ("option", "result", "{}.ok_or(String::new())"), ("option", "result", "{}.ok_or_else(|| String::new())"), ("option", "iter", "{}.into_iter()"),
    ("option", "owned", "{}.is_some()"), ("option", "owned", "{}.map(|x| x.len())"), ("option", "owned", "{}.map(|x| x.as_str())"), ("option", "owned", "{}.cloned()"), ("option", "owned", "{}.map_or(\"\", |x| x)"), ("option", "ref", "{}.map_or_else(|| loop {{}}, |x| x)"),
    ("option", "owned", "{}.map(|x| move || x)"), ("option", "view", "{}.map(|r| View {{ r }}).unwrap()"), ("option", "ref", "{{ let Some(x) = {} else {{ return }}; x }}"),
    ("result", "result", "{}.map(|x| x)"), ("result", "result", "{}.map_err(|e| e)"), ("result", "result", "{}.and_then(|x| Ok(x))"), ("result", "result", "{}.or_else(|e| Err::<_, String>(e))"), ("result", "option", "{}.ok()"), ("result", "ref", "{}.unwrap()"),
    ("result", "owned", "{}.err()"), ("result", "owned", "{}.is_ok()"), ("result", "ref", "(|| Ok::<_, String>({}?))().unwrap()"), ("result", "ref", "{}.unwrap_or_else(|_| loop {{}})"),
    ("closure", "ref", "({})()"), ("closure", "ref", "call({})"), ("closure", "owned", "Box::new({}) as Box<dyn Fn() -> &String + '_>".replace("&String", "_")), ("closure", "closure", "same({})"), ("closure", "owned", "Keep::new({})"),
    ("closure", "option", "Some({}).map(|f| f())"), ("closure", "option", "None.or_else(|| Some(({})()))"), ("closure", "ref", "{{ let f: &dyn Fn() -> _ = &{}; f() }}"),
    ("future", "ref", "run({})"), ("future", "future", "async move {{ {}.await }}"), ("future", "owned", "Box::pin({})"), ("future", "owned", "async move {{ {}.await.len() }}"), ("future", "owned", "run(async move {{ {}.await.len() }})"),
    ("future", "owned", "Box::pin({}) as std::pin::Pin<Box<dyn Future<Output = _> + '_>>"), ("future", "ref", "run(async {{ let x = {}.await; x }})"),
    ("view", "ref", "{}.get()"), ("view", "ref", "{}.short()"), ("view", "ref", "{}.r"), ("view", "ref", "{{ let View {{ r }} = {}; r }}"), ("view", "view", "same({})"), ("view", "option", "Keep::new({}).map(|v| Some(v.get())).get()"), ("view", "closure", "move || {}.r"),
    ("mut", "mut", "same({})"), ("mut", "mut", "&mut *{}"), ("mut", "mut", "call(|| {})"), ("mut", "mut", "with({}, |x| x)"), ("mut", "mut", "Edit {{ r: {} }}.get()"), ("mut", "mut", "Edit {{ r: {} }}.short()"), ("mut", "ref", "&*{}"), ("mut", "mutopt", "Some({})"),
    ("mut", "mut", "Keep::new({}).map(|x| x).get()"), ("mut", "owned", "{}.push('a')"), ("mut", "owned", "Box::new({}) as Box<dyn Show + '_>"), ("mut", "mutfn", "move || {}.push('a')"), ("mut", "owned", "async move {{ {}.push('a') }}"), ("mut", "owned", "{}.drain(..)"),
    ("mut", "owned", "{}.as_mut_str()"), ("mut", "muts", "std::iter::once({})"), ("mut", "owned", "std::mem::take({})"), ("mut", "owned", "{}.len()"), ("mut", "mut", "{{ let mut k = None; k.insert({}); k.unwrap() }}"),
    ("muts", "muts", "{}.map(|x| x)"), ("muts", "muts", "{}.filter(|x| x.is_empty())"), ("muts", "muts", "{}.filter_map(|x| Some(x))"), ("muts", "muts", "{}.enumerate().map(|(_, x)| x)"), ("muts", "iter", "{}.map(|x| &*x)"), ("muts", "mutopt", "{}.next()"),
    ("muts", "mutopt", "{}.find(|x| x.is_empty())"), ("muts", "owned", "{}.collect::<Vec<_>>()"), ("muts", "owned", "{}.for_each(|x| x.clear())"), ("muts", "owned", "{}.map(|x| x.len()).max()"), ("muts", "mutopt", "{}.reduce(|a, _| a)"),
    ("mutopt", "mutopt", "{}.map(|x| x)"), ("mutopt", "mutopt", "{}.and_then(|x| Some(x))"), ("mutopt", "mut", "{}.unwrap()"), ("mutopt", "option", "{}.map(|x| &*x)"), ("mutopt", "option", "{}.as_deref().map(|_| any())"), ("mutopt", "owned", "{}.map(|x| x.len())"),
    ("mutopt", "mut", "match {} {{ Some(x) => x, None => return }}"), ("mutopt", "muts", "{}.into_iter()"), ("mutfn", "owned", "({})()"), ("mutfn", "owned", "Some({})"), ("mutfn", "owned", "call({})"), ("mutfn", "owned", "Box::new({}) as Box<dyn FnMut() + '_>"),
]
STEPS = [(a, b, how.replace("View::<'_>::get_of", "|r| View {{ r }}.get()")) for a, b, how in STEPS]
BY_KIND = collections.defaultdict(list)
for a, b, how in STEPS:
    BY_KIND[a].append((b, how))

SHAPES = [
    "let mut w: {owner} = any(); {lets} {change} {use}",
    "let l; {{ let mut w: {owner} = any(); {lets_out} }} {use}",
    "let mut w: {owner} = any(); loop {{ {lets} if any() {{ {change} }} {use} }}",
    "let mut w: {owner} = any(); let mut l = None; loop {{ {change} {lets_some} }}",
    "let mut w: {owner} = any(); let mut l = None; if any() {{ {lets_some} }} {change} {use}",
    "let mut w: {owner} = any(); {lets} if any() {{ {change} return; }} {use}",
    "let mut w: {owner} = any(); {lets} let k = Keep::new(l); {change} let l = k.t;{use}",
    "let mut w: {owner} = any(); {lets} let mut f = move || {{ let x = l; }}; {change} f();",
    "let mut w: {owner} = any(); let mut f = || {{ {lets} }}; {change} f();",
    "let mut w: {owner} = any(); eat(async {{ {lets} later(&String::new()).await; {change} {use} }});",
]


def walk(rng, start):
    """The statements before the last expression, and that one."""
    kind, value = start
    before = []
    for i in range(rng.randint(0, 5)):
        if kind == "owned":
            break
        kind, how = rng.choice(BY_KIND[kind])
        if rng.random() < 0.6:
            before.append(f"let mut x{i} = {value};")
            value = f"x{i}"
        value = how.format(value)
    return " ".join(before), value


def body(rng):
    owner, starts, changes, read = rng.choice(OWNERS)
    kind, start = rng.choice(starts)
    before, value = walk(rng, (kind, start.format("w")))
    change = read if rng.random() < 0.15 else rng.choice(changes)
    shape = SHAPES[0] if rng.random() < 0.5 else rng.choice(SHAPES)
    return shape.format(owner=owner, change=change.format("w"), use="eat(l);" if rng.random() < 0.8 else "",
                        lets=f"{before} let l = {value};", lets_out=f"{before} l = {value};", lets_some=f"{before} l = Some({value});")


def write(path, fns):
    """One fn per line, so that the line of an error names it."""
    with open(path, "w") as f:
        f.write(PRELUDE + "".join(f"fn f{i}() {{ {fn} }}\n" for i, fn in enumerate(fns)) + "fn main() {}\n")


FIRST = PRELUDE.count("\n") + 1


def rustc(path, options):
    """{index of the fn: codes of its errors}"""
    run = subprocess.run(["rustc", *options, "--edition", "2021", "--emit", "metadata", "--error-format", "json", "-o", path + ".meta", path], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    found = collections.defaultdict(set)
    for line in run.stderr.splitlines():
        if not line.startswith("{"):
            raise SystemExit(f"rustc: {line}")
        message = json.loads(line)
        spans = [s for s in message["spans"] if s["is_primary"]]
        if message["level"] == "error" and spans:
            found[place(spans[0])].add((message["code"] or {}).get("code") or message["message"][:60])
    return found


def place(span):
    while span["expansion"] and not span["file_name"].endswith(".rs"):
        span = span["expansion"]["span"]
    return span["line_start"] - FIRST


BORROW = {"E0381", "E0382", "E0384", "E0373", "E0499", "E0500", "E0501", "E0502", "E0503", "E0505", "E0506", "E0507", "E0508", "E0509", "E0510", "E0515", "E0521", "E0524", "E0594", "E0596", "E0597", "E0713", "E0716",
          "lifetime may not live long enough", "captured variable cannot escape `FnMut` closure body"}


def usable(path, fns, options):
    """The fns whose types are right, and what rustc says of the loans of each."""
    while True:
        write(path, fns)
        found = rustc(path, options)
        bad = {i for i, codes in found.items() if codes - BORROW}
        if not bad:
            return fns, found
        kept = [fn for i, fn in enumerate(fns) if i not in bad]
        if len(kept) == len(fns):
            raise SystemExit(f"rustc has errors outside the fns: {dict(found)}")
        fns = kept


def derust(cc, path, options):
    run = subprocess.run([cc, "--std", "real", "--edition", "2021", *options, path, "-o", path + ".out"], capture_output=True, text=True, stdin=subprocess.DEVNULL)
    if run.returncode not in (0, 1):
        raise SystemExit(f"derust: status {run.returncode}: {run.stderr[-500:]}")
    found = collections.defaultdict(set)
    for m in re.finditer(r"^error(?:\[(\w+)\])?: ([^\n]*)\n\s*--> [^\n]*?:(\d+):\d+", run.stderr, re.M):
        found[int(m[3]) - FIRST].add(m[1] or m[2][:60])
    if run.returncode and not found:
        raise SystemExit(f"derust: {run.stderr[-500:]}")
    return found


def compare(fns, theirs, ours, counts):
    for i, fn in enumerate(fns):
        a, b = theirs.get(i), ours.get(i)
        what = "both reject" if a and b else "FALSE" if b else "MISSED" if a else "valid"
        counts[what] += 1
        if what in ("FALSE", "MISSED"):
            print(f"{what} {','.join(sorted(a or b))}: {fn}")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--cc", required=True)
    parser.add_argument("-n", type=int, default=400)
    parser.add_argument("-s", type=int, default=1)
    parser.add_argument("--per", type=int, default=200, help="fns in one file")
    parser.add_argument("--nll", action="store_true")
    parser.add_argument("--tmp")
    args = parser.parse_args()
    borrowcheck.or_not_run()
    directory = args.tmp or tempfile.mkdtemp(prefix="loanfuzz")
    os.makedirs(directory, exist_ok=True)
    counts = collections.Counter()
    for seed in range(args.s, args.s + (args.n + args.per - 1) // args.per):
        rng = random.Random(seed)
        path = f"{directory}/l{seed}.rs"
        fns, theirs = usable(path, sorted({body(rng) for _ in range(args.per)}), [] if args.nll else ["+nightly", "-Zpolonius=next"])
        compare(fns, theirs, derust(args.cc, path, ["-C", "borrowck=nll"] if args.nll else []), counts)
    print(dict(counts))
    return 1 if counts["FALSE"] or counts["MISSED"] else 0


if __name__ == "__main__":
    raise SystemExit(main())
