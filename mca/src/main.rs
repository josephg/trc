//! The command. `mca --help` says how to use it.

use mca::decode::{decode_all, Inst};
use mca::elf::Elf;
use mca::estimate::{estimate, Processor, NAMES};
use mca::forms::Forms;
use mca::loops::body;
use mca::print::{finding, listing, pressure, table, timeline, waits, Row};
use mca::program::Program;
use std::collections::BTreeMap;
use std::io::{BufRead, Write};
use std::process::{Command, ExitCode};

const HELP: &str = "mca: how many cycles x86-64 machine code takes, estimated for several processors at once

    mca [OPTIONS] FILE.s             a loop body, as text for the assembler `cc` (AT&T)
    mca [OPTIONS] --hex BYTES        the same as machine code
    mca [OPTIONS] ELF --function F   a function of a program: its innermost loops, and with --straight all of it once
    mca [OPTIONS] ELF --range A..B   the code between two addresses, in hexadecimal
    mca lint ELF [--function F]      all places that a processor charges for more than it looks (OPTIONS: --cpu)
    mca loops ELF                    each innermost loop as `FUNCTION+OFFSET HEX`, for tools/measure.py
    mca batch                        reads `NAME HEX`, writes `NAME CPU CYCLES TOTAL`, for the tests

  --cpu A,B      processors, by default all: haswell skylake icelake-client alderlake znver2 znver3 znver4 znver5
  --straight     run once, and not as a loop
  --rounds N     of a loop, by default 200
  --plain        only what llvm-mca knows
  --ports        how long each instruction has each unit
  --timeline     when each instruction is taken in, runs and retires, for the first rounds
  --waits        what held instructions up

The columns: `cycles` is the estimate, `llvm-mca` the same without our additions, `units` and `front end` are bounds by
what has to be executed and taken in, `path` is the longest chain within a round, `loop` the longest one over rounds.";

#[derive(Default)]
struct Options {
    files: Vec<String>,
    hex: Option<String>,
    function: Option<String>,
    range: Option<String>,
    processors: Vec<String>,
    straight: bool,
    rounds: Option<u32>,
    plain: bool,
    ports: bool,
    timeline: bool,
    waits: bool,
}

type Outcome<T> = Result<T, String>;

fn options(mut args: impl Iterator<Item = String>) -> Outcome<Options> {
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        let mut value = || args.next().ok_or(format!("{arg} needs a value"));
        match &arg[..] {
            "--hex" => options.hex = Some(value()?),
            "--function" => options.function = Some(value()?),
            "--range" => options.range = Some(value()?),
            "--cpu" => options.processors = value()?.split(',').map(str::to_string).collect(),
            "--rounds" => {
                let rounds = value()?.parse().ok().filter(|x| *x > 0);
                options.rounds = Some(rounds.ok_or("--rounds needs a number above 0")?);
            }
            "--straight" => options.straight = true,
            "--plain" => options.plain = true,
            "--ports" => options.ports = true,
            "--timeline" => options.timeline = true,
            "--waits" => options.waits = true,
            _ if arg.starts_with('-') => return Err(format!("unknown option {arg}, see --help")),
            _ => options.files.push(arg),
        }
    }
    if options.processors.is_empty() || options.processors == ["all"] {
        options.processors = NAMES.map(str::to_string).to_vec();
    }
    Ok(options)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || args.iter().any(|x| x == "--help" || x == "-h") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("mca: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Outcome<()> {
    let forms = Forms::read();
    let command = args[0].clone();
    let rest = || options(args.iter().skip(1).cloned());
    match &command[..] {
        "lint" => lint(&forms, &rest()?),
        "loops" => loops(&forms, &rest()?),
        "batch" => batch(&forms, &rest()?),
        "decode" => list(&forms, &rest()?),
        _ => show(&forms, &options(args.into_iter())?),
    }
}

fn processors(options: &Options) -> Outcome<Vec<Processor>> {
    let one =
        |name: &String| Processor::new(name, options.plain).ok_or(format!("unknown processor {name}, see --help"));
    options.processors.iter().map(one).collect()
}

fn bytes(hex: &str) -> Outcome<Vec<u8>> {
    let digits: Vec<u8> = hex.bytes().filter(|x| !x.is_ascii_whitespace() && *x != b'.').collect();
    let pair = |x: &[u8]| {
        std::str::from_utf8(x)
            .ok()
            .filter(|x| x.len() == 2)
            .and_then(|x| u8::from_str_radix(x, 16).ok())
    };
    digits
        .chunks(2)
        .map(pair)
        .collect::<Option<_>>()
        .ok_or("--hex needs pairs of hexadecimal digits".to_string())
}

fn known(forms: &Forms, code: &[u8], address: u64) -> Outcome<Vec<Inst>> {
    match decode_all(forms, code, address) {
        (insts, None) => Ok(insts),
        (_, Some((at, failure))) => {
            let from = (at - address) as usize;
            let some: Vec<String> = code[from..].iter().take(8).map(|x| format!("{x:02x}")).collect();
            Err(format!("{failure} at {at:#x}: {}", some.join(" ")))
        }
    }
}

fn read_elf(path: &str) -> Outcome<Elf> {
    let bytes = std::fs::read(path).map_err(|x| format!("{path}: {x}"))?;
    Elf::read(bytes).map_err(|x| format!("{path}: {x}"))
}

/// The machine code of a text for the assembler, by the C compiler of this machine.
fn assemble(path: &str) -> Outcome<Vec<u8>> {
    let object = std::env::temp_dir().join(format!("mca-{}.o", std::process::id()));
    let target: &[&str] = if cfg!(target_os = "macos") {
        &["-target", "x86_64-unknown-linux-gnu"]
    } else {
        &[]
    };
    let status = Command::new("cc")
        .args(target)
        .args(["-c", "-x", "assembler", "-o"])
        .arg(&object)
        .arg(path)
        .status();
    if !status.map_err(|x| format!("cc: {x}"))?.success() {
        return Err(format!("{path}: the assembler failed"));
    }
    let read = std::fs::read(&object).map_err(|x| x.to_string());
    let _ = std::fs::remove_file(&object); // It is a temporary file, and may as well stay.
    let elf = Elf::read(read?).map_err(|x| x.to_string())?;
    elf.section(".text").map(|x| x.1.to_vec()).ok_or(format!("{path}: no code"))
}

fn show(forms: &Forms, options: &Options) -> Outcome<()> {
    if let Some(hex) = &options.hex {
        return report(&known(forms, &bytes(hex)?, 0)?, options);
    }
    let [path] = &options.files[..] else {
        return Err("one file is needed, see --help".to_string());
    };
    if options.function.is_none() && options.range.is_none() {
        return report(&known(forms, &assemble(path)?, 0)?, options);
    }
    let elf = read_elf(path)?;
    if let Some(range) = &options.range {
        let number = |x: &str| u64::from_str_radix(x.trim_start_matches("0x"), 16).ok();
        let ends = range
            .split_once("..")
            .and_then(|(a, b)| Some(number(a)?..number(b)?))
            .filter(|x| x.start < x.end);
        let range = ends.ok_or("--range needs two addresses, 0x1000..0x1020")?;
        let code = elf.code(range.clone()).ok_or("no code is there")?;
        return report(&known(forms, code, range.start)?, options);
    }
    let name = options.function.as_deref().unwrap_or_default();
    let function = elf
        .functions
        .iter()
        .find(|x| x.name == name)
        .ok_or(format!("{path} has no function {name}"))?;
    let body = body(forms, &elf, function);
    if options.straight {
        return report(&body.insts, options);
    }
    let loops = body.loops();
    if loops.is_empty() {
        return Err(format!("{name} has no innermost loop without other jumps; --straight takes all of it"));
    }
    for range in loops {
        println!("loop at {name}+{:#x}", body.insts[range.start].address - function.address);
        report(&body.insts[range], options)?;
    }
    Ok(())
}

fn report(insts: &[Inst], options: &Options) -> Outcome<()> {
    if insts.is_empty() {
        return Err("there is no code".to_string());
    }
    let rounds = if options.straight {
        1
    } else {
        options.rounds.unwrap_or(200)
    };
    let processors = processors(options)?;
    println!("{}", listing(insts));
    let mut rows = vec![];
    for processor in &processors {
        let plain = Processor::new(&processor.name, true).expect("it is known");
        rows.push((processor, estimate(insts, processor, rounds), estimate(insts, &plain, rounds)));
    }
    let shown: Vec<_> = rows
        .iter()
        .map(|(processor, own, plain)| match (own, plain) {
            (Ok(estimate), Ok(plain)) => (*processor, Row::Known { estimate, plain }),
            (Err(missing), _) | (_, Err(missing)) => (*processor, Row::NotThere(missing.inst)),
        })
        .collect();
    print!("{}", table(&shown, !options.straight));
    // The same finding on several processors is told once.
    let mut findings: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for (processor, own, _) in &rows {
        for one in own.iter().flat_map(|x| &x.findings) {
            findings.entry(finding(one)).or_default().push(&processor.name);
        }
    }
    if !findings.is_empty() {
        println!();
    }
    for (text, names) in findings {
        println!("{text} ({})", names.join(", "));
    }
    for (processor, own, _) in &rows {
        let Ok(own) = own else { continue };
        let program = Program::new(insts, &processor.model, processor.extra).map_err(|_| "it was there before")?;
        if options.waits {
            println!("\n{}:\n{}", processor.name, waits(processor, own));
        }
        if options.ports {
            println!("\n{}:\n{}", processor.name, pressure(&program, processor, own));
        }
        if options.timeline {
            println!("\n{}:\n{}", processor.name, timeline(&program, own, 3));
        }
    }
    println!();
    Ok(())
}

/// Each block of each function once, and innermost loops as such.
fn lint(forms: &Forms, options: &Options) -> Outcome<()> {
    let [path] = &options.files[..] else {
        return Err("lint needs one program".to_string());
    };
    let elf = read_elf(path)?;
    let processors = processors(options)?;
    let (mut functions, mut unknown, mut found) = (0, 0, 0);
    for function in elf
        .functions
        .iter()
        .filter(|x| options.function.as_ref().is_none_or(|name| x.name == *name))
    {
        functions += 1;
        let body = body(forms, &elf, function);
        unknown += body.unknown.len();
        let loops = body.loops();
        for block in body.blocks() {
            let is_loop = loops.contains(&block);
            let insts = &body.insts[block];
            let mut findings: BTreeMap<_, Vec<&str>> = BTreeMap::new();
            for processor in &processors {
                let Ok(program) = Program::new(insts, &processor.model, processor.extra) else {
                    continue;
                };
                let mut arrivals = program.arrivals(if is_loop { 3 } else { 1 });
                arrivals.by_ref().for_each(drop);
                for one in arrivals.findings {
                    findings.entry(one).or_default().push(&processor.name);
                }
            }
            for (one, names) in &findings {
                found += 1;
                let inst = &insts[one.inst()];
                let place = format!("{}+{:#x}", function.name, inst.address - function.address);
                let place_of = |n: usize| format!("{:#x}", insts[n].address - function.address);
                let kind = if is_loop { "in a loop: " } else { "" };
                println!("{place}: {kind}{inst}: {} ({})", one.describe("instruction", place_of), names.join(", "));
            }
        }
    }
    println!("{functions} functions, {found} findings, {unknown} places with unknown instructions");
    Ok(())
}

fn loops(forms: &Forms, options: &Options) -> Outcome<()> {
    let mut out = std::io::stdout().lock();
    for path in &options.files {
        let elf = read_elf(path)?;
        for function in &elf.functions {
            let body = body(forms, &elf, function);
            for range in body.loops() {
                let start = body.insts[range.start].address - function.address;
                let written = writeln!(out, "{}+{start:#x} {}", function.name, hex(&elf, &body.insts[range]));
                if written.is_err() {
                    return Ok(()); // Nobody reads on.
                }
            }
        }
    }
    Ok(())
}

/// The bytes, with a point between instructions.
fn hex(elf: &Elf, insts: &[Inst]) -> String {
    let one = |x: &Inst| {
        let code = elf.code(x.address..x.address + x.length as u64).unwrap_or(&[]);
        code.iter().map(|x| format!("{x:02x}")).collect::<String>()
    };
    insts.iter().map(one).collect::<Vec<_>>().join(".")
}

fn batch(forms: &Forms, options: &Options) -> Outcome<()> {
    let processors = processors(options)?;
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|x| x.to_string())?;
        let (name, hex) = line.split_once(' ').ok_or("batch reads lines of `NAME HEX`")?;
        let insts = match known(forms, &bytes(hex)?, 0) {
            Ok(insts) if !insts.is_empty() => insts,
            Ok(_) => continue,
            Err(why) => {
                println!("{name} - {why}");
                continue;
            }
        };
        for processor in &processors {
            match estimate(&insts, processor, options.rounds.unwrap_or(200)) {
                Ok(x) => println!("{name} {} {:.3} {}", processor.name, x.cycles(), x.trace.cycles),
                Err(missing) => println!("{name} {} does not have {}", processor.name, insts[missing.inst].form.name),
            }
        }
    }
    Ok(())
}

/// `HEX NAME-OF-LLVM TEXT` for each line of code in hexadecimal, for the tests of the decoder.
fn list(forms: &Forms, _: &Options) -> Outcome<()> {
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|x| x.to_string())?;
        let text = match mca::decode::decode(forms, &bytes(&line)?, 0) {
            Ok(inst) => format!("{line} {} {} {}", inst.length, inst.form.name, inst),
            Err(why) => format!("{line} - {why}"),
        };
        writeln!(out, "{text}").map_err(|x| x.to_string())?;
    }
    Ok(())
}
