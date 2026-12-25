#!/usr/bin/env python3
"""stdfuzz.py DERUST [-j JOBS] [-s FIRST_SEED] [-n PROGRAMS] [--flags=-O] [-v] | -s SEED --print

Random programs that use the library as people do: chains of iterators, collections, strings, formatting, closures and small traits, mostly without
types, so that inference has to find them. Each is compiled with rustc and with derust; both must accept or reject it, and print the same.
A program that rustc rejects and derust accepts is reported as LAX, any other difference as BAD, with its seed."""
import argparse
import collections
import concurrent.futures
import os
import random
import resource
import subprocess
import sys
import tempfile
import rustversion  # rustc of the version that we follow

HEAD = '''#![allow(warnings)]
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashMap, HashSet, VecDeque};
use std::fmt::{self, Debug, Display, Write as _};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
enum Kind { #[default] Small, Big(u8), Named { id: u16, on: bool } }

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
struct Item { name: String, kind: Kind, tags: Vec<u8> }

impl Item {
    fn new(name: impl Into<String>, kind: Kind) -> Self { Item { name: name.into(), kind, ..Default::default() } }
    fn tagged(mut self, tags: impl IntoIterator<Item = u8>) -> Self { self.tags.extend(tags); self }
}
impl Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}#{:?}", self.name, self.kind)?;
        self.tags.iter().try_for_each(|t| write!(f, "+{t:02x}"))
    }
}
trait Score { fn score(&self) -> u64; fn twice(&self) -> u64 { self.score().wrapping_mul(2) } }
impl Score for u8 { fn score(&self) -> u64 { *self as u64 + 1 } }
impl Score for String { fn score(&self) -> u64 { self.bytes().map(u64::from).sum() } }
impl Score for Kind { fn score(&self) -> u64 { match self { Kind::Small => 1, Kind::Big(n) => 2 + *n as u64, Kind::Named { id, .. } => *id as u64 } } }
impl<T: Score> Score for Vec<T> { fn score(&self) -> u64 { self.iter().map(T::score).fold(0, |a, b| a.wrapping_mul(31).wrapping_add(b)) } }
impl<T: Score + ?Sized> Score for Box<T> { fn score(&self) -> u64 { (**self).score() ^ 1 } }
fn every<T, I: IntoIterator<Item = T>>(i: I, n: usize) -> impl Iterator<Item = T> { i.into_iter().enumerate().filter(move |(k, _)| k % n == 0).map(|(_, x)| x) }
fn twice<T>(f: impl Fn(T) -> T) -> impl Fn(T) -> T { move |x| f(f(x)) }
fn is<T>(t: T) -> T { t }
fn show<T: Debug>(n: usize, t: T) { println!("{n}: {t:?}"); }
'''

INTS = ['u8', 'u16', 'i32', 'u64', 'usize', 'i64']
SMALL = INTS + ['bool', 'char', 'String', 'Kind']
WORDS = ['', 'a', 'Zeile', 'über', 'one two', ' x ', '12', '-7', '3.5', 'a,b,,c', 'ß→é', 'tab\\tnew\\n', 'AbC', 'aaa']


def name(t):
    """A type as Rust writes it."""
    if isinstance(t, str):
        return t
    if t[0] == 'Tuple':
        return '(' + ', '.join(name(x) for x in t[1:]) + ')'
    return t[0] + '<' + ', '.join(name(x) for x in t[1:]) + '>'


def is_copy(t):
    if isinstance(t, str):
        return t != 'String' and t != 'Item'
    return t[0] in ('Tuple', 'Option') and all(is_copy(x) for x in t[1:])


class Program:
    def __init__(self, seed):
        self.random = random.Random(seed)
        self.count = 0
        self.vars = []  # (name, type, is it a reference)

    def pick(self, choices):
        return self.random.choice(choices)

    def fresh(self):
        self.count += 1
        return f'v{self.count}'

    def type(self, depth=2):
        r = self.random.random()
        if depth == 0 or r < 0.45:
            return self.pick(SMALL)
        inner = self.type(depth - 1)
        if r < 0.65:
            return ('Vec', inner)
        if r < 0.75:
            return ('Option', inner)
        if r < 0.85:
            return ('Tuple', inner, self.type(depth - 1))
        return self.pick([('BTreeMap', self.type(0), inner), ('BTreeSet', inner), ('VecDeque', inner), ('Box', inner), ('Rc', inner), 'Item'])

    # ---- expressions: each method gives one of the type in its name ----

    def with_var(self, t, reference, body):
        """The parameter of a closure and its body, which `body` makes with the parameter in scope."""
        n = self.fresh()
        self.vars.append((n, t, reference))
        text = body(n)
        self.vars.pop()
        return n, text

    def closure(self, t, reference, result, depth):
        n, text = self.with_var(t, reference, lambda n: self.of(result, depth))
        annotated = f'{n}: {"&" if reference else ""}{name(t)}' if self.random.random() < 0.15 else n
        return f'{self.pick(["", "", "move "])}|{annotated}| {text}'

    def typed(self, t, reference, result, depth):
        """A closure whose result has a type that can be seen."""
        n, text = self.with_var(t, reference, lambda n: self.known(result, depth))
        return f'|{n}| {text}' if self.random.random() < 0.7 else f'|{n}| -> {name(result)} {{ {text} }}'

    def var(self, t):
        """A variable of this type, as a value, if there is one."""
        found = [(n, reference) for n, x, reference in self.vars if x == t]
        if not found:
            return None
        n, reference = self.pick(found)
        if is_copy(t):
            return f'*{n}' if reference else n
        return f'{n}.clone()' if not reference or self.random.random() < 0.7 else f'(*{n}).clone()'

    def borrowed(self, t, depth):
        """An expression from which methods with `&self` can be called."""
        found = [n for n, x, _ in self.vars if x == t]
        if found and self.random.random() < 0.8:
            return self.pick(found)
        return self.known(t, depth)

    def known(self, t, depth):
        """An expression whose type can be seen without what is around it."""
        text = self.of(t, depth)
        plain = text.split('.')[0].strip('*(')
        return f'({text})' if plain in [n for n, _, _ in self.vars] and len(text) < 16 else f'is::<{name(t)}>({text})'

    def of(self, t, depth):
        text = self.var(t) if self.random.random() < 0.45 or depth <= 0 else None
        if text:
            return text
        if self.random.random() < 0.06 and depth > 0:
            return self.block(t, depth - 1)
        if isinstance(t, str):
            made = {'bool': self.bool, 'char': self.char, 'String': self.string, 'Kind': self.kind, 'Item': self.item}.get(t)
            return made(depth) if made else self.int(t, depth)
        return getattr(self, t[0].lower())(t, depth)

    def block(self, t, depth):
        kind = self.random.randrange(4)
        if kind == 0:
            return f'if ({self.bool(depth)}) {{ {self.of(t, depth)} }} else {{ {self.of(t, depth)} }}'
        if kind == 1:
            u = self.type(1)
            value = self.known(u, depth)
            n, rest = self.with_var(u, False, lambda n: self.of(t, depth))
            return f'{{ let {n} = {value}; {rest} }}'
        if kind == 2:
            u = self.type(1)
            value = self.known(('Option', u), depth)
            n, rest = self.with_var(u, False, lambda n: self.of(t, depth))
            return f'match {value} {{ Some({n}) => {rest}, None => {self.of(t, depth)} }}'
        value = f'({self.of("Kind", depth)})'
        n, big = self.with_var('u8', False, lambda n: self.of(t, depth))
        return f'match {value} {{ Kind::Big({n}) if {n} > 3 => {big}, Kind::Named {{ on: true, .. }} | Kind::Small => {self.of(t, depth)}, _ => {self.of(t, depth)} }}'

    def int(self, t, depth):
        if depth <= 0:
            return self.pick([str(self.random.randrange(100)), f'{self.random.randrange(100)}{t}', f'{t}::MAX', f'{t}::default()'])
        d = depth - 1
        a = lambda: self.of(t, d)
        items = self.type(1)
        simple = [
            lambda: f'{self.receiver(t, d)}.wrapping_{self.pick(["add", "sub", "mul"])}({a()})',
            lambda: f'{self.receiver(t, d)}.{self.pick(["min", "max", "saturating_sub", "saturating_add"])}({a()})',
            lambda: f'{self.receiver(t, d)}.checked_{self.pick(["div", "rem", "add", "mul"])}({a()}).unwrap_or({a()})',
            lambda: f'{self.receiver(t, d)}.rotate_left({self.random.randrange(8)})',
            lambda: f'({self.of(self.pick(INTS), d)} as {t})',
            lambda: f'{self.iter(t, d)}.fold({self.receiver(t, d)}, |a, b| a.wrapping_mul(3) ^ b)',
            lambda: f'{self.iter(t, d)}.{self.pick(["max", "min", "last"])}().unwrap_or_default()',
            lambda: f'{self.iter(t, d)}.{self.pick(["map(|x| x / 16).take(9).sum", "map(|x| x % 2 + 1).take(5).product"])}::<{t}>()',
            lambda: f'{self.string(d)}.trim().parse::<{t}>().unwrap_or({a()})',
            lambda: f'{self.string(d)}.parse().unwrap_or_else(|_| {self.receiver(t, d)})',
            lambda: f'{t}::try_from({self.of(self.pick(INTS), d)}).unwrap_or({a()})',
            lambda: f'{self.borrowed(("Vec", t), d)}.iter().copied().{self.pick(["max", "min"])}().unwrap_or({a()})',
            lambda: f'{self.borrowed(("Vec", t), d)}.first().copied().unwrap_or_default()',
            lambda: f'twice({self.closure(t, False, t, d)})({self.receiver(t, d)})',
            lambda: f'{{ let c = Cell::new({self.receiver(t, d)}); c.set(c.get() / 2); c.replace({a()}).max(c.get()) }}',
        ]
        if t == 'usize':
            simple += [
                lambda: f'{self.iter(items, d)}.count()',
                lambda: f'{self.string(d)}.{self.pick(["len()", "chars().count()", "split(char::is_whitespace).count()", "matches(char::is_alphabetic).count()"])}',
                lambda: f'{self.borrowed(("Vec", items), d)}.len()',
                lambda: f'{self.borrowed(("BTreeSet", items), d)}.len()',
                lambda: f'{self.iter(items, d)}.position({self.closure(items, False, "bool", d)}).unwrap_or(77)',
                lambda: f'{self.iter(items, d)}.collect::<HashSet<_>>().len()',
                lambda: f'{self.borrowed(("Vec", items), d)}.partition_point({self.closure(items, True, "bool", d)})',
            ]
        if t == 'u64':
            simple += [
                lambda: f'{self.borrowed(self.pick(["String", "Kind", "u8", ("Vec", "String"), ("Vec", "Kind"), ("Vec", ("Vec", "u8"))]), d)}.{self.pick(["score", "twice"])}()',
                lambda: f'{self.scores(d)}.iter().map(|s| s.score() % 1000).sum::<u64>()',
                lambda: f'{self.iter(items, d)}.fold(HashMap::new(), |mut m, x| {{ *m.entry(x).or_insert(0) += 1; m }}).into_values().max().unwrap_or(0)',
            ]
        return self.pick(simple)()

    def receiver(self, t, depth):
        """A number on which a method can be called: its type must be known there."""
        text = self.of(t, depth)
        return f'({text})' if text in [n for n, _, _ in self.vars] else f'({text} as {t})'

    def scores(self, depth):
        l = ', '.join(f'Box::new({self.of(self.pick(["u8", "String", "Kind"]), depth)}) as Box<dyn Score>' for _ in range(self.random.randrange(1, 4)))
        return f'[{l}]'

    def bool(self, depth):
        if depth <= 0:
            return self.pick(['true', 'false'])
        d = depth - 1
        t = self.type(1)
        v = lambda t=t: self.borrowed(t, d)
        return self.pick([
            lambda: f'({self.known(t, d)} {self.pick(["==", "!=", "<", ">="])} {self.of(t, d)})',
            lambda: f'!{self.bool(d)}',
            lambda: f'({self.bool(d)} {self.pick(["&&", "||", "^"])} {self.bool(d)})',
            lambda: f'{self.iter(t, d)}.{self.pick(["any", "all"])}({self.closure(t, False, "bool", d)})',
            lambda: f'{v(("Vec", t))}.contains(&{self.of(t, d)})',
            lambda: f'{v(("Vec", t))}.is_empty()',
            lambda: f'{v(("Option", t))}.is_some_and({self.closure(t, False, "bool", d)})' if is_copy(t) else f'{v(("Option", t))}.is_none()',
            lambda: f'{v("String")}.{self.pick(["starts_with", "contains", "ends_with"])}({self.pattern(d)})',
            lambda: f'{v("char")}.{self.pick(["is_alphanumeric", "is_uppercase", "is_ascii_digit", "is_whitespace"])}()',
            lambda: f'matches!({self.of("Kind", d)}, Kind::Big(1..=9) | Kind::Named {{ .. }})',
            lambda: f'{v(("BTreeMap", "u8", t))}.contains_key(&{self.of("u8", d)})',
            lambda: f'{self.iter(t, d)}.lt({self.iter(t, d)})',
        ])()

    def pattern(self, depth):
        return self.pick(['"a"', "'b'", 'char::is_numeric', "['a', 'e', '→']", "|c: char| c > 'm'", '&String::from("o")'])

    def char(self, depth):
        if depth <= 0:
            return self.pick(["'a'", "'Z'", "'→'", "'\\n'", "'7'"])
        d = depth - 1
        return self.pick([
            lambda: f'{self.string(d)}.chars().{self.pick(["next()", "last()", "max()", "rev().nth(1)"])}.unwrap_or({self.char(d)})',
            lambda: f'char::from({self.of("u8", d)})',
            lambda: f'char::from_digit({self.random.randrange(20)}, 16).unwrap_or({self.char(d)})',
            lambda: f'{self.borrowed("char", d)}.to_ascii_uppercase()',
            lambda: f'{self.borrowed("char", d)}.to_uppercase().next().unwrap()',
        ])()

    def string(self, depth):
        word = self.pick(WORDS)
        if depth <= 0:
            return self.pick([f'"{word}".to_string()', f'String::from("{word}")', f'"{word}".to_owned()'])
        d = depth - 1
        t = self.type(1)
        s = lambda: self.borrowed('String', d)
        spec = self.pick(['{:?}', '{:#?}', '{0:?}{0:?}'])
        number = self.pick(['{}', '{:>6}', '{:<5}|', '{:^+7}', '{:#x}', '{:08b}', '{:_>4}'])
        return self.pick([
            lambda: f'format!("{spec}", {self.of(t, d)})',
            lambda: f'format!("{number}", {self.receiver(self.pick(INTS), d)})',
            lambda: f'format!("{self.pick(["{:>8}", "{:-^9.3}", "{:.2}", "{:?}"])}", {self.string(d)})',
            lambda: f'{self.item(d)}.to_string()',
            lambda: f'{s()}.{self.pick(["to_uppercase()", "to_lowercase()", "trim().to_string()", "repeat(2)", "chars().rev().collect::<String>()", "replace(char::is_alphabetic, \"*\")"])}',
            lambda: f'{s()}.replacen({self.pattern(d)}, "<>", {self.random.randrange(3)})',
            lambda: f'{self.iter("String", d)}.collect::<Vec<_>>().{self.pick(["join(\", \")", "concat()"])}',
            lambda: f'{self.iter("char", d)}.{self.pick(["collect()", "collect::<String>()", "filter(|c| c.is_ascii()).collect::<String>()"])}' if self.random.random() < 0.7 else f'String::from_iter({self.iter("char", d)})',
            lambda: f'{s()}.split({self.pattern(d)}).map(|p| p.trim()).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("/")',
            lambda: f'{s()}.split_once({self.pattern(d)}).map(|(a, b)| format!("{{b}}{{a}}")).unwrap_or_default()',
            lambda: f'{s()}.char_indices().filter(|(i, _)| i % 2 == 0).map(|(_, c)| c).collect::<String>()',
            lambda: f'{{ let mut s = {self.string(d)}; {self.pick(["s.push_str(\"!\")", "s.insert(0, \'#\')", "write!(s, \"{:03}\", 7).unwrap()", "s.retain(|c| c != \'a\')", "s.extend([\'x\', \'y\'])", "s += \"z\""])}; s }}',
            lambda: f'{self.iter(self.pick(INTS), d)}.map(|n| n.to_string()).collect::<Vec<_>>().join("-")',
            lambda: f'String::from_utf8_lossy(&{self.of(("Vec", "u8"), d)}).into_owned()',
            lambda: f'match ({self.bool(d)}) {{ true => Cow::Borrowed("cow"), false => Cow::Owned({self.string(d)}) }}.into_owned()',
        ])()

    def kind(self, depth):
        d = depth - 1
        return self.pick([
            lambda: 'Kind::Small',
            lambda: f'Kind::Big({self.of("u8", d)})',
            lambda: f'Kind::Named {{ id: {self.of("u16", d)}, on: {self.of("bool", d)} }}',
            lambda: 'Kind::default()',
        ])()

    def item(self, depth):
        d = depth - 1
        return self.pick([
            lambda: f'Item::new({self.of("String", d)}, {self.of("Kind", d)})',
            lambda: f'Item::new("{self.pick(WORDS)}", Kind::Small).tagged({self.of(("Vec", "u8"), d)})',
            lambda: f'Item {{ tags: {self.of(("Vec", "u8"), d)}, ..Item::default() }}',
        ])()

    # ---- types with parameters ----

    def vec(self, t, depth):
        e = t[1]
        if depth <= 0:
            return self.pick(['vec![]', 'Vec::new()', f'vec![{self.of(e, 0)}, {self.of(e, 0)}]', f'vec![{self.of(e, 0)}; 3]'])
        d = depth - 1
        change = self.pick([
            lambda: 'v.reverse()',
            lambda: 'v.sort()',
            lambda: 'v.sort_by(|a, b| b.cmp(a))',
            lambda: f'v.sort_by_key({self.typed(e, True, self.pick(SMALL), d)})',
            lambda: f'v.sort_unstable_by_key(|x| Reverse(x.clone()))',
            lambda: 'v.dedup()',
            lambda: f'v.retain({self.closure(e, True, "bool", d)})',
            lambda: f'v.extend({self.iter(e, d)})',
            lambda: f'v.push({self.of(e, d)})',
            lambda: f'v.insert(0, {self.of(e, d)})',
            lambda: 'v.truncate(2)',
            lambda: f'if let Some(x) = v.last_mut() {{ *x = {self.of(e, d)}; }}',
            lambda: 'if v.len() > 2 { v.swap(0, 2); v.rotate_left(1); }',
            lambda: 'if !v.is_empty() { v.swap_remove(0); }',
            lambda: 'let n = v.len() / 2; let w = v.split_off(n); v.splice(0..0, w);',
            lambda: 'let w: Vec<_> = v.drain(..v.len() / 3).collect(); v.extend(w.into_iter().rev());',
        ])
        v = lambda: self.borrowed(t, d)
        return self.pick([
            lambda: f'{self.iter(e, d)}.collect()' if self.random.random() < 0.3 else f'{self.iter(e, d)}.collect::<Vec<_>>()',
            lambda: f'{self.iter(e, d)}.collect::<Vec<_>>()',
            lambda: f'vec![{", ".join(self.of(e, d) for _ in range(self.random.randrange(4)))}]',
            lambda: f'{{ let mut v = {self.known(t, d)}; {change()}; v }}',
            lambda: f'{v()}.iter().{self.pick(["cloned()", "rev().cloned()", "skip(1).cloned()"])}.collect()',
            lambda: f'{v()}.{self.pick(["windows(2)", "chunks(2)"])}.map(|w| w[0].clone()).collect()',
            lambda: f'{v()}.split_first().map(|(_, r)| r.to_vec()).unwrap_or_default()',
            lambda: f'{self.iter(e, d)}.partition::<Vec<_>, _>({self.closure(e, True, "bool", d)}).{self.random.randrange(2)}',
            lambda: f'{self.iter(e, d)}.collect::<BinaryHeap<_>>().into_sorted_vec()',
            lambda: f'[{self.known(t, d)}, {self.of(t, d)}].concat()',
        ])()

    def option(self, t, depth):
        e = t[1]
        if depth <= 0:
            return self.pick(['None', f'Some({self.of(e, 0)})'])
        d = depth - 1
        u = self.type(1)
        return self.pick([
            lambda: f'Some({self.of(e, d)})',
            lambda: f'{self.iter(e, d)}.{self.pick(["next()", "last()", "max()", "min()", "nth(1)", "reduce(|a, b| if a < b { a } else { b })"])}',
            lambda: f'{self.iter(e, d)}.find({self.closure(e, True, "bool", d)})',
            lambda: f'{self.iter(u, d)}.find_map({self.closure(u, False, t, d)})',
            lambda: f'{self.known(("Option", u), d)}.{self.pick(["map", "map", "map"])}({self.closure(u, False, e, d)})',
            lambda: f'{self.known(("Option", u), d)}.and_then({self.closure(u, False, t, d)})',
            lambda: f'{self.known(t, d)}.{self.pick(["or", "xor"])}({self.of(t, d)})',
            lambda: f'{self.known(t, d)}.filter({self.closure(e, True, "bool", d)})',
            lambda: f'{self.bool(d)}.then(|| {self.of(e, d)})',
            lambda: f'{self.borrowed(("Vec", e), d)}.{self.pick(["first()", "get(1)", "iter().max()", "last()"])}.cloned()',
            lambda: f'{self.borrowed(("BTreeMap", "u8", e), d)}.get(&{self.of("u8", d)}).cloned()',
            lambda: f'(|| {{ let x = {self.known(("Option", u), d)}?; {self.with_known("x", u, lambda: self.of(t, d))} }})()',
            lambda: f'{{ let mut o = {self.known(t, d)}; let p = o.take(); p.or(o) }}',
        ])()

    def with_known(self, n, t, body):
        self.vars.append((n, t, False))
        text = body()
        self.vars.pop()
        return text

    def tuple(self, t, depth):
        return f'({self.of(t[1], depth - 1)}, {self.of(t[2], depth - 1)})'

    def box(self, t, depth):
        return f'Box::new({self.of(t[1], depth - 1)})'

    def rc(self, t, depth):
        return self.pick([f'Rc::new({self.of(t[1], depth - 1)})', f'Rc::from(Box::new({self.of(t[1], depth - 1)}))'])

    def btreeset(self, t, depth):
        if depth <= 0:
            return 'BTreeSet::new()'
        d = depth - 1
        return self.pick([
            lambda: f'{self.iter(t[1], d)}.collect::<BTreeSet<_>>()',
            lambda: f'BTreeSet::from([{self.of(t[1], d)}, {self.of(t[1], d)}])',
            lambda: f'{{ let (a, b) = ({self.known(t, d)}, {self.known(t, d)}); &a {self.pick(["|", "&", "-", "^"])} &b }}',
        ])()

    def btreemap(self, t, depth):
        k, v = t[1:]
        if depth <= 0:
            return 'BTreeMap::new()'
        d = depth - 1
        pair = ('Tuple', k, v)
        return self.pick([
            lambda: f'{self.iter(pair, d)}.collect::<BTreeMap<_, _>>()',
            lambda: f'{self.iter(k, d)}.zip({self.iter(v, d)}).collect::<BTreeMap<_, _>>()',
            lambda: f'BTreeMap::from([{self.of(pair, d)}])',
            lambda: f'{{ let mut m = {self.known(t, d)}; m.entry({self.of(k, d)}).or_insert_with(|| {self.of(v, d)}); m }}',
            lambda: f'{{ let mut m = BTreeMap::new(); for (k, v) in {self.iter(pair, d)} {{ m.entry(k).and_modify(|x| *x = v.clone()).or_insert(v); }} m }}',
        ])()

    def vecdeque(self, t, depth):
        if depth <= 0:
            return 'VecDeque::new()'
        d = depth - 1
        return self.pick([
            lambda: f'{self.iter(t[1], d)}.collect::<VecDeque<_>>()',
            lambda: f'VecDeque::from({self.of(("Vec", t[1]), d)})',
            lambda: f'{{ let mut q = {self.known(t, d)}; q.push_front({self.of(t[1], d)}); if q.len() > 2 {{ q.pop_back(); }} q }}',
        ])()

    # ---- iterators, of values ----

    def iter(self, e, depth):
        """An expression that is an iterator over `e`."""
        if depth <= 0:
            return self.pick([
                f'{self.known(("Vec", e), 0)}.into_iter()',
                f'std::iter::repeat({self.known(e, 0)}).take(2)',
                f'std::iter::once({self.known(e, 0)})',
            ])
        d = depth - 1
        u = self.type(1)
        i = lambda: self.iter(e, d)
        choices = [
            lambda: f'{self.iter(u, d)}.map({self.typed(u, False, e, d)})',
            lambda: f'{self.iter(u, d)}.filter_map({self.typed(u, False, ("Option", e), d)})',
            lambda: f'{self.iter(u, d)}.flat_map({self.typed(u, False, ("Vec", e), d)})',
            lambda: f'{i()}.filter({self.closure(e, True, "bool", d)})',
            lambda: f'{i()}.{self.pick(["take", "skip", "step_by"])}({self.random.randrange(1, 4)})',
            lambda: f'{i()}.{self.pick(["take_while", "skip_while"])}({self.closure(e, True, "bool", d)})',
            lambda: f'{i()}.chain({i()})',
            lambda: f'{i()}.zip({self.iter(u, d)}).map(|(a, _)| a)',
            lambda: f'{i()}.enumerate().filter(|(i, _)| i % 2 == 0).map(|p| p.1)',
            lambda: f'{i()}.scan(0, |s, x| {{ *s += 1; (*s < 4).then_some(x) }})',
            lambda: f'every({i()}, {self.random.randrange(1, 4)})',
            lambda: f'{self.known(("Vec", e), d)}.into_iter().rev()',
            lambda: f'{self.known(("VecDeque", e), d)}.into_iter()',
            lambda: f'{self.known(("Option", e), d)}.into_iter()',
            lambda: f'{self.known(("BTreeSet", e), d)}.into_iter()',
            lambda: f'{self.known(("BTreeMap", "u8", e), d)}.into_values()',
            lambda: f'(0..{self.random.randrange(5)}).map(|_| {self.known(e, d)})',
            lambda: f'(Box::new({i()}) as Box<dyn Iterator<Item = {name(e)}>>)',
            lambda: f'{i()}.collect::<HashSet<_>>().into_iter().collect::<BTreeSet<_>>().into_iter()',
            lambda: f'{self.known(("Vec", ("Vec", e)), d)}.into_iter().flatten()',
            lambda: f'{i()}.inspect(|_| {{}}).fuse()',
            lambda: f'{{ let mut p = {i()}.peekable(); if p.peek().is_some() {{ p.next(); }} p }}',
        ]
        if e in ('u8', 'u16', 'i32', 'u64', 'usize', 'i64'):
            choices.append(lambda: f'({self.random.randrange(4)}{e}..{self.pick(["", "="])}{self.random.randrange(9)})')
        if e == 'char':
            choices.append(lambda: f'{self.string(d)}.chars().collect::<Vec<_>>().into_iter()')
        if e == 'u8':
            choices.append(lambda: f'{self.string(d)}.into_bytes().into_iter()')
        if e == 'String':
            choices.append(lambda: f'{self.string(d)}.split({self.pattern(d)}).map({self.pick(["str::to_string", "String::from", "|s| s.to_owned()", "Into::<String>::into"])}).collect::<Vec<_>>().into_iter()')
        if isinstance(e, tuple) and e[0] == 'Tuple':
            choices.append(lambda: f'{self.iter(e[1], d)}.zip({self.iter(e[2], d)})')
        return self.pick(choices)()

    # ---- the program ----

    def function(self, number):
        parameters = [(self.fresh(), self.type(1)) for _ in range(self.random.randrange(1, 4))]
        self.vars = [(n, t, False) for n, t in parameters]
        lines = []
        for _ in range(self.random.randrange(1, 4)):
            t = self.type(2)
            annotated = self.random.random() < 0.6
            text = self.of(t, 3) if annotated else f'is::<{name(t)}>({self.of(t, 3)})'
            n = self.fresh()
            lines.append(f'    let {n}{": " + name(t) if annotated else ""} = {text};')
            self.vars.append((n, t, False))
        result = self.type(2)
        lines.append('    ' + self.of(result, 3))
        self.vars = []
        head = f'fn f{number}({", ".join(f"{n}: {name(t)}" for n, t in parameters)}) -> {name(result)} {{'
        call = lambda: f'    show({number}, f{number}({", ".join(self.of(t, 1) for _, t in parameters)}));'
        return '\n'.join([head, *lines, '}']), [call(), call()]

    def text(self):
        functions, calls = [], []
        for number in range(4):
            f, c = self.function(number)
            functions.append(f)
            calls += c
        return HEAD + '\n'.join(functions) + '\nfn main() {\n' + '\n'.join(calls) + '\n}\n'


# Errors that derust does not look for yet: take them out when it does. All are of loans but E0282, for an open type that only a cast to `dyn` tells.
LATER = 'E0282 E0373 E0499 E0502 E0503 E0505 E0506 E0515 E0521 E0597 E0713 E0716'.split()


def limits():
    resource.setrlimit(resource.RLIMIT_CPU, (20, 20))
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))


def run(command, directory):
    try:
        done = subprocess.run(command, cwd=directory, capture_output=True, timeout=60, preexec_fn=limits)
        return done.returncode, done.stdout, done.stderr.decode(errors='replace')
    except subprocess.TimeoutExpired:
        return 'timeout', b'', ''


def first_error(text):
    lines = text.splitlines()
    at = next((i for i, line in enumerate(lines) if line.startswith('error') or 'panicked' in line), 0)
    return ' '.join(line.strip() for line in lines[at:at + 2])[:220]


def compare(options, seed):
    """What came of the program: `ok`, `rejected` by both, `LAX` or `BAD`, and what there is to say."""
    text = Program(seed).text()
    with tempfile.TemporaryDirectory(prefix='stdfuzz') as directory:
        source = os.path.join(directory, 'p.rs')
        with open(source, 'w') as f:
            f.write(text)
        common = ['--edition', '2021', 'p.rs', '-o']
        theirs = run(['rustc', '-Copt-level=0', '-Cdebuginfo=0', *common, './r'], directory)
        ours = run([options.derust, *options.flags.split(), *common, './d'], directory)
        if theirs[0] == 'timeout':
            return 'rejected', ''
        if ours[0] not in (0, 1):
            return 'BAD', f'the compiler ends with {ours[0]}: {first_error(ours[2])}'
        if theirs[0] != 0:
            error = first_error(theirs[2])
            if ours[0] != 0:
                return 'rejected', error
            return 'later' if error[6:11] in LATER else 'LAX', error
        if ours[0] != 0:
            return 'BAD', 'rejected: ' + first_error(ours[2])
        a, b = run(['./r'], directory), run(['./d'], directory)
        if a[:2] != b[:2]:
            return 'BAD', f'exit {a[0]} and {b[0]}, output {"the same" if a[1] == b[1] else "differs"}: {first_error(b[2])}'
        return 'ok', ''


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('derust')
    parser.add_argument('-j', type=int, default=4)
    parser.add_argument('-s', type=int, default=0)
    parser.add_argument('-n', type=int, default=20)
    parser.add_argument('--flags', default='')
    parser.add_argument('--print', action='store_true', help='only print the program of the first seed')
    parser.add_argument('-v', action='store_true', help='also say why programs are rejected by both')
    options = parser.parse_args()
    if options.print:
        print(Program(options.s).text())
        return
    options.derust = os.path.abspath(options.derust)
    counts = collections.Counter()
    with concurrent.futures.ThreadPoolExecutor(options.j) as pool:
        seeds = range(options.s, options.s + options.n)
        for seed, (status, message) in zip(seeds, pool.map(lambda s: compare(options, s), seeds)):
            counts[status] += 1
            if status in ('BAD', 'LAX') or options.v and status == 'rejected':
                print(f'{status} seed {seed}: {message}', flush=True)
    bad = counts['BAD'] + counts['LAX']
    print(f'{options.n} programs, {counts["rejected"] + counts["later"]} rejected by rustc, {bad} bad')
    sys.exit(bad != 0)


if __name__ == '__main__':
    main()
