//! Prints a plan, for tools/plans.py, which compares it with what cargo does:
//!
//!     derust-plan [--compiler RUSTC] [--told FOLDER] build|check|run ..
//!
//! FOLDER has what the script of call N has printed, in a file N: then the calls have what follows from that too.
use derust_plan::script::{heard, Told};
use derust_plan::{plan, Around, Compiler, Error, Options, Plan, Result};
use std::path::{Path, PathBuf};

fn main() {
    match run() {
        Ok(p) => print!("{}", p.text()),
        Err(e) => {
            let code = matches!(e, Error::AskCargo(_)) as i32 + 1;
            eprintln!("error: {e}");
            std::process::exit(code);
        }
    }
}
fn run() -> Result<Plan> {
    let mut words: Vec<String> = std::env::args().skip(1).collect();
    let (mut compiler, mut told) = (PathBuf::from("rustc"), None);
    while words.len() > 1 && words[0].starts_with("--") {
        match words.remove(0).as_str() {
            "--compiler" => compiler = words.remove(0).into(),
            "--told" => told = Some(PathBuf::from(words.remove(0))),
            other => return Err(Error::Said(format!("`{other}` is not known"))),
        }
    }
    let options = Options::parse(&words)?;
    let around = Around {
        folder: std::env::current_dir().map_err(|e| Error::Said(e.to_string()))?,
        environment: std::env::vars().collect(),
        compiler: Compiler::ask(&compiler)?,
        cargo: "cargo".into(),
        rustdoc: "rustdoc".into(),
        cores: 8,
        inside: None,
    };
    let mut plan = plan(&options, &around)?;
    plan.warnings.iter().for_each(|w| eprintln!("warning: {w}"));
    if let Some(folder) = told {
        hear(&mut plan, &folder)?;
    }
    Ok(plan)
}
fn hear(plan: &mut Plan, folder: &Path) -> Result<()> {
    let mut all = vec![];
    for (i, c) in plan.calls.iter().enumerate() {
        let printed = std::fs::read_to_string(folder.join(i.to_string())).unwrap_or_default();
        all.push(Told::parse(&printed, &c.makes, &c.package)?);
    }
    for c in &mut plan.calls {
        let (words, variables) = heard(&std::mem::take(&mut c.hears), |i| &all[i]);
        c.words.extend(words);
        c.variables.extend(variables);
    }
    Ok(())
}
