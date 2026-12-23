//! Word lists and identifier construction.
use crate::ast::{leak, S};
use crate::rng::Rng;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

pub const NOUNS: &[S] = &[
    "arg", "array", "attr", "batch", "bit", "block", "body", "bound", "buf", "byte", "cache", "case", "cell", "chunk",
    "class", "code", "column", "config", "context", "count", "cursor", "data", "def", "delta", "depth", "digit",
    "edge", "end", "entry", "epoch", "error", "event", "expr", "extent", "field", "filter", "flag", "frame", "graph", "group",
    "guard", "handle", "hash", "head", "header", "id", "index", "info", "inst", "item", "join", "key", "kind", "label", "layer",
    "layout", "len", "level", "limit", "line", "link", "list", "lock", "mark", "mask", "meta", "node", "offset", "op",
    "option", "order", "owner", "packet", "page", "pair", "parent", "part", "path", "peer", "phase", "plan", "point", "pool",
    "port", "pos", "prefix", "range", "rank", "rate", "record", "region", "request", "result", "role", "root", "route", "row",
    "scale", "schema", "scope", "score", "segment", "shape", "shard", "side", "size", "slot", "source", "span", "stack", "stage",
    "state", "step", "stream", "suffix", "symbol", "table", "tail", "target", "task", "term", "text", "tick", "token", "total",
    "trace", "tree", "unit", "value", "version", "view", "weight", "width", "window", "word", "worker", "zone",
];
pub const ADJS: &[S] = &[
    "active", "base", "block", "cached", "child", "cur", "current", "default", "empty", "extra", "final", "first", "fixed",
    "free", "full", "global", "inner", "input", "last", "left", "local", "lower", "main", "max", "min", "next", "old", "open",
    "outer", "output", "packed", "pending", "prev", "raw", "ready", "remote", "right", "shared", "sorted", "start", "stored",
    "sub", "temp", "top", "total", "upper", "used", "valid", "visible", "wide",
];
pub const VERBS: &[S] = &[
    "add", "advance", "alloc", "apply", "bind", "build", "check", "clear", "collect", "compute", "convert", "copy", "decode",
    "emit", "encode", "eval", "expand", "extend", "fill", "find", "flush", "fold", "get", "init", "insert", "is", "load", "lookup",
    "make", "merge", "move", "parse", "peek", "pop", "probe", "push", "read", "reduce", "remove",
    "reset", "resolve", "scan", "select", "set", "shift", "skip", "split", "store", "swap", "sync", "take", "to", "trim",
    "update", "visit", "with", "write",
];
/// Words for modules. Not verbs or prefixes used by fns, so a module never shares a name with a fn.
const MODS: &[S] = &[
    "arena", "ast", "backend", "buffer", "builder", "cfg", "client", "codec", "common", "conn", "dialect", "driver", "engine",
    "fmt", "frontend", "io", "ir", "iter", "lexer", "logical", "memory", "net", "optimizer", "parser", "passes", "physical",
    "planner", "proto", "query", "registry", "render", "runtime", "schema", "server", "session", "stats", "storage", "sync",
    "syntax", "table", "time", "transform", "types", "util", "visitor", "writer",
];

/// `--similar-names`: most names belong to long runs that differ only in their last few characters, as in bindings to C libraries and in SIMD code.
pub static SIMILAR: AtomicBool = AtomicBool::new(false);
/// What such names begin with: of 5 to 45 characters, on both sides of the sizes of machine words.
const RUNS: &[S] = &["field", "reg_ctl", "mm256_ep", "hal_flag_", "cipher_suite_tls", "device_descriptor", "vk_physical_device_feat", "ngtcp2_transport_", "opentelemetry_exporter_configuration_attribute", "x86_avx512_mask_", "winapi_um_", "error_code_"];
/// With the option, two of three times: a name in place of `s`.
fn similar(rng: &mut Rng, verb: S, s: String) -> String {
    if !SIMILAR.load(Relaxed) || rng.below(3) == 0 { return s; }
    let n = rng.below(9000) as u32;
    let run = rng.pick(RUNS);
    // Some end in numbers, some in letters, and some differ in the middle.
    match rng.below(4) {
        0 | 1 => format!("{verb}{run}{n}"),
        2 => format!("{verb}{run}_{}", String::from_utf8((0..4).map(|i| b'a' + (n / 26u32.pow(3 - i) % 26) as u8).collect()).unwrap()),
        _ => format!("{verb}{run}_{n}_{}", rng.pick(NOUNS)),
    }
}

pub fn camel(s: &str) -> String {
    let mut r = String::new();
    for w in s.split('_') {
        let mut c = w.chars();
        if let Some(f) = c.next() {
            r.push(f.to_ascii_uppercase());
            r.push_str(c.as_str());
        }
    }
    r
}

/// Names for locals, fields and methods: a Zipf-popular vocabulary shared by the whole program.
pub fn vocabulary(rng: &mut Rng, n: usize) -> Vec<S> {
    let mut v: Vec<S> = NOUNS.to_vec();
    for i in (1..v.len()).rev() {
        v.swap(i, rng.below(i + 1));
    }
    let mut seen: std::collections::HashSet<S> = v.iter().copied().collect();
    let mut tries = 0;
    while v.len() < n && tries < 4 * n {
        tries += 1;
        let a = rng.pick(NOUNS);
        let s = match rng.below(10) {
            0..=3 => format!("{}_{}", rng.pick(ADJS), a),
            4..=6 => format!("{}_{}", rng.pick(NOUNS), a),
            _ => format!("{}_{}_{}", rng.pick(ADJS), rng.pick(NOUNS), a),
        };
        if !seen.contains(s.as_str()) {
            let s = leak(s);
            seen.insert(s);
            v.push(s);
        }
    }
    if SIMILAR.load(Relaxed) {
        seen.clear();
        for x in &mut v {
            let mut s = similar(rng, "", x.to_string());
            while seen.contains(s.as_str()) { s = similar(rng, "", x.to_string()); }
            *x = leak(s);
            seen.insert(x);
        }
    }
    v
}

pub fn type_name(rng: &mut Rng) -> String {
    let a = camel(rng.pick(NOUNS));
    let s = match rng.below(10) {
        0..=1 => format!("{}{}", camel(rng.pick(ADJS)), a),
        2..=5 => format!("{}{}", camel(rng.pick(NOUNS)), a),
        6..=7 => format!("{}{}{}", camel(rng.pick(ADJS)), camel(rng.pick(NOUNS)), a),
        _ => format!("{}{}", camel(rng.pick(VERBS)), a),
    };
    if SIMILAR.load(Relaxed) { camel(&similar(rng, "", s)) } else { s }
}
/// Always contains a verb and an underscore, so it cannot be captured by a local.
pub fn fn_name(rng: &mut Rng) -> String {
    let v = rng.pick(VERBS);
    let n = rng.pick(NOUNS);
    let s = match rng.below(10) {
        0..=5 => format!("{v}_{n}"),
        6..=7 => format!("{v}_{}_{n}", rng.pick(ADJS)),
        _ => format!("{v}_{}_{n}", rng.pick(NOUNS)),
    };
    similar(rng, "get_", s)
}
pub fn const_name(rng: &mut Rng) -> String {
    let n = rng.pick(NOUNS).to_uppercase();
    let s = match rng.below(3) {
        0 => format!("{}_{n}", rng.pick(ADJS).to_uppercase()),
        1 => format!("{}_{n}", rng.pick(NOUNS).to_uppercase()),
        _ => format!("{}_{}_{n}", rng.pick(ADJS).to_uppercase(), rng.pick(NOUNS).to_uppercase()),
    };
    if SIMILAR.load(Relaxed) { similar(rng, "", s).to_uppercase() } else { s }
}
pub fn mod_name(rng: &mut Rng) -> String {
    if rng.pct(75) {
        rng.pick(MODS).to_string()
    } else {
        format!("{}_{}", rng.pick(NOUNS), rng.pick(MODS))
    }
}
pub fn sentence(rng: &mut Rng, words: usize) -> String {
    const GLUE: &[S] = &["the", "of", "for", "to", "a", "in", "is", "when", "and", "with", "from", "this", "that", "by"];
    let mut s = String::new();
    for i in 0..words {
        let w = match rng.below(5) {
            0 | 1 => rng.pick(GLUE),
            2 => rng.pick(VERBS),
            3 => rng.pick(ADJS),
            _ => rng.pick(NOUNS),
        };
        if i == 0 {
            s.push(w.as_bytes()[0].to_ascii_uppercase() as char);
            s.push_str(&w[1..]);
        } else {
            s.push(' ');
            s.push_str(w);
        }
    }
    s
}
