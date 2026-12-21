//! minibase: a conventional compiler for Mini Tier 0, producing arm64 macOS executables.
mod arm64;
mod ast;
mod codegen;
mod consteval;
mod data;
mod ir;
mod lexer;
mod lower;
mod macho;
mod parser;
mod program;
mod resolve;
mod sha256;
mod typeck;
mod types;
mod util;

use program::{Def, Program};
use std::io::Write;
use std::mem::ManuallyDrop;
use std::os::unix::fs::OpenOptionsExt;
use std::time::{Duration, Instant};
use util::{bail, Error, Interner, Res};

/// Wall time per phase.
struct Timer {
    last: Instant,
    phases: Vec<(&'static str, Duration)>,
}
impl Timer {
    fn lap(&mut self, name: &'static str) {
        let now = Instant::now();
        self.phases.push((name, now - self.last));
        self.last = now;
    }
}

struct Output {
    image: Vec<u32>,
    code_bytes: usize,
}

fn compile(src: &str, timer: &mut Timer) -> Res<Output> {
    if src.len() >= 1 << 29 {
        bail!(0, "source file is too large");
    }
    let mut names = Interner::default();
    lexer::intern_keywords(&mut names);
    let lexed = lexer::lex(src, &mut names)?;
    timer.lap("lex");
    let (items, strs) = parser::parse(lexed, &mut names)?;
    timer.lap("parse");
    // The process exits after this compilation, so do not spend time on freeing the big structures.
    let items = ManuallyDrop::new(items);
    let mut p = ManuallyDrop::new(resolve::resolve(&items, strs, names)?);
    p.check_signatures()?;
    let main = find_main(&mut p)?;
    timer.lap("resolve");
    let mut bodies = ManuallyDrop::new(Vec::with_capacity(p.fns.len()));
    for id in 0..p.fns.len() as u32 {
        let has_body = p.fns[id as usize].ast.body.is_some();
        bodies.push(if has_body { Some(typeck::FnCx::check_fn(&mut p, id)?) } else { None });
    }
    timer.lap("typecheck");

    // Lowering and code generation alternate, so that the IR buffer is reused.
    let mut data = data::build(&mut p);
    let mut imports = lower::Imports::default();
    let exit = p.names.intern("exit");
    let exit = imports.add(exit);
    let mut gen = codegen::CodeGen::new(p.fns.len(), macho::HEADER_WORDS);
    let entry = gen.runtime(main, exit);
    let mut ir = ir::IrFn::default();
    let (mut lower_time, mut codegen_time) = (Duration::ZERO, Duration::ZERO);
    let mut last = timer.last;
    let mut split = |total: &mut Duration| {
        let now = Instant::now();
        *total += now - last;
        last = now;
    };
    for (id, body) in bodies.iter().enumerate() {
        if let Some(body) = body {
            lower::lower_fn(&mut p, &mut data, &mut imports, id as u32, body, &mut ir)?;
            split(&mut lower_time);
            gen.function(id as u32, &ir);
            split(&mut codegen_time);
        }
    }
    gen.finish();
    split(&mut codegen_time);
    timer.phases.push(("lower", lower_time));
    timer.phases.push(("codegen", codegen_time));
    timer.last = last;

    let code_bytes = (gen.code.len() - macho::HEADER_WORDS) * 4;
    let import_names: Vec<&str> = imports.names.iter().map(|&s| p.names.name(s)).collect();
    let image = macho::link(gen, data.rodata, data.data, &import_names, entry);
    timer.lap("link");
    Ok(Output { image, code_bytes })
}

fn find_main(p: &mut Program) -> Res<u32> {
    let name = p.names.intern("main");
    let Some(program::Binding { def: Def::Fn(id), .. }) = p.modules[0].values.get(&name).copied() else {
        bail!(0, "no `main` fn in the crate root");
    };
    let f = &p.fns[id as usize];
    if !f.params.is_empty() || f.ret != types::Ty::UNIT || f.ast.body.is_none() {
        bail!(f.pos, "`main` must have no parameters and no result");
    }
    Ok(id)
}

/// Never writes into an existing executable: the kernel caches signatures per file.
fn write_output(path: &str, image: &[u8]) -> std::io::Result<()> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o755).open(path)?;
    f.write_all(image)
}

fn run() -> Result<(), String> {
    let (mut input, mut output, mut time) = (None, None, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "-o" => output = args.next(),
            "--time" => time = true,
            _ => input = Some(a),
        }
    }
    let (Some(input), Some(output)) = (input, output) else {
        return Err("usage: minibase input.rs -o output [--time]".into());
    };
    let start = Instant::now();
    let mut timer = Timer { last: start, phases: Vec::new() };
    let src = std::fs::read_to_string(&input).map_err(|e| format!("error: {input}: {e}"))?;
    timer.lap("read");
    let out = compile(&src, &mut timer).map_err(|e| {
        let Error { pos, msg } = *e;
        let before = &src.as_bytes()[..pos as usize];
        let line = before.iter().filter(|&&b| b == b'\n').count() + 1;
        let col = before.iter().rev().take_while(|&&b| b != b'\n').count() + 1;
        format!("{input}:{line}:{col}: error: {msg}")
    })?;
    write_output(&output, macho::as_bytes(&out.image)).map_err(|e| format!("error: {output}: {e}"))?;
    timer.lap("write");
    if time {
        let total = start.elapsed();
        let ms = |d: Duration| d.as_secs_f64() * 1e3;
        for (name, d) in &timer.phases {
            println!("{name:<10} {:9.3} ms", ms(*d));
        }
        let lines = src.bytes().filter(|&b| b == b'\n').count();
        println!("{:<10} {:9.3} ms", "total", ms(total));
        println!("{lines} raw lines, {:.0} lines/s, {} code bytes", lines as f64 / total.as_secs_f64(), out.code_bytes);
    }
    Ok(())
}

fn main() {
    // Every pass is recursive over the AST; give deeply nested programs room.
    let worker = std::thread::Builder::new().stack_size(4 << 30).spawn(run).expect("cannot start thread");
    let code = match worker.join().unwrap() {
        Ok(()) => 0,
        Err(msg) => {
            eprintln!("{msg}");
            1
        }
    };
    std::process::exit(code);
}
