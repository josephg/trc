//! The few fns that the linker makes.
use super::{format::*, library::*, numbers::FnNumbers};
use crate::{glob::*, wasm::*};

/// The fns that the linker makes, by their places in `OWN`.
pub(super) mod own {
    pub const TRAP: usize = 0;
    pub const START: usize = 1;
    pub const MEMORY_GROW: usize = 2;
    pub const MEMORY_SIZE: usize = 3;
    pub const HEAP_BASE: usize = 4;
    pub const MEMORY_COPY: usize = 5;
    pub const MEMORY_FILL: usize = 6;
    pub const OVERFLOW: usize = 7;
    pub const STOP: usize = 8;
}

/// Their names, for the runtime, which calls them, and for `-g`.
pub(super) const OWN: [&str; 9] = [
    "__trap",
    "_start",
    "__memory_grow",
    "__memory_size",
    "__heap_base",
    "__memory_copy",
    "__memory_fill",
    "__over",
    "__stop",
];

pub(super) const OWNSIG: [Sig; OWN.len()] = [0, 0, 1 | 1 << 3, 1, 1, 3 << 3, 3 << 3, 0, 0];

/// How the program starts.
pub(super) struct Start {
    pub wasi: bool,
    /// There is a `main` that `_start` or, without WASI, `main` calls.
    pub main: bool,
    /// That goes through `lang_start` of the real std.
    pub real: bool,
}

impl Start {
    pub fn new(g: &G) -> Start {
        let main = g.main.peek().is_some();
        let wasi = g.target.name == "wasm32-wasip1";
        Start {
            wasi,
            // Without WASI, whoever calls `main` gets the number. Unless a fn of the program has that name, with
            // `#![no_main]`.
            main: main && (wasi || !g.exported().iter().any(|&f| g.export_name(f) == "main")),
            real: main && g.real_std("rt", "lang_start", 1).is_some(),
        }
    }
}

/// How the code begins: how many fns have some, and that of `OWN`.
pub(super) fn own_code(g: &G, numbers: &FnNumbers, runtime: &Runtime, start: &Start, heap: usize) -> Vec<u8> {
    let mut code = vec![];
    leb(&mut code, numbers.coded());
    for i in 0..OWN.len() {
        let body = own_body(g, i, numbers, runtime, start, heap);
        leb(&mut code, body.len());
        code.extend(body);
    }
    code
}

/// The body of that one of `OWN`. What nothing leads to is not there, and not called: see `roots`.
fn own_body(g: &G, i: usize, numbers: &FnNumbers, runtime: &Runtime, start: &Start, heap: usize) -> Vec<u8> {
    let call = |f: &mut Vec<u8>, callee: Option<FnId>| {
        if let Some(n) = callee.map(|c| numbers.of_fn[c.row()]).filter(|n| *n != 0) {
            f.push(op::CALL);
            leb(f, n as usize);
        }
    };
    let main = g.main.peek();
    // No variables.
    let mut f = vec![0];
    match i {
        own::STOP => f.push(op::UNREACHABLE),
        // Nobody calls it: `main` is exported itself.
        own::START if start.real && !start.wasi => {}
        own::START if start.real => {
            // What `lang_start` returns is how the program ends: it is kept in a variable, one of type i32.
            f = vec![1, 1, TYPE_I32];
            call(&mut f, main);
            f.extend([op::LOCAL_SET, 0]);
            call(&mut f, runtime.find("__end"));
            f.extend([op::LOCAL_GET, 0, op::IF, NO_VALUE, op::LOCAL_GET, 0]);
            call(&mut f, runtime.find("exit"));
            f.extend([op::UNREACHABLE, op::END]);
        }
        own::START => {
            call(&mut f, main);
            call(&mut f, runtime.find("__end"));
        }
        own::TRAP | own::OVERFLOW if quiet(g) => f.push(op::UNREACHABLE),
        own::TRAP | own::OVERFLOW => {
            match runtime.find("__report").filter(|_| g.loud) {
                Some(report) => {
                    let overflow = (i == own::OVERFLOW) as u8;
                    f.extend([op::GLOBAL_GET, WHAT, op::GLOBAL_GET, WHERE]);
                    f.extend([op::I64_CONST, overflow, op::I64_CONST, 0]);
                    call(&mut f, Some(report));
                }
                None => call(&mut f, runtime.find("__panic")),
            }
            f.push(op::UNREACHABLE);
        }
        own::MEMORY_GROW => f.extend([op::LOCAL_GET, 0, op::MEMORY_GROW, 0]),
        own::MEMORY_SIZE => f.extend([op::MEMORY_SIZE, 0]),
        own::MEMORY_COPY | own::MEMORY_FILL => {
            f.extend([op::LOCAL_GET, 0, op::LOCAL_GET, 1, op::LOCAL_GET, 2, op::MORE]);
            if i == own::MEMORY_COPY {
                f.extend([op::MEMORY_COPY, 0, 0]);
            } else {
                f.extend([op::MEMORY_FILL, 0]);
            }
        }
        own::HEAP_BASE => i32_const(&mut f, heap),
        _ => unreachable!(),
    }
    f.push(op::END);
    f
}
