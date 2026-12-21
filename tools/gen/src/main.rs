use minigen::{program, Cfg};

const USAGE: &str = "\
usage: minigen --lines N [--seed S] [--profile P] [-o FILE]
       minigen --fuzz [--panics] [--lines N] [--seed S] [-o FILE]
       minigen --stats FILE
  --lines    code lines (without comments and blank lines)
  --profile  normal huge_fn tiny_fns types wide_match imports one_module";

fn die(m: &str) -> ! {
    eprintln!("minigen: {m}\n{USAGE}");
    std::process::exit(2)
}

fn main() {
    let (mut lines, mut seed, mut out, mut profile) = (None, 1u64, None, "normal".to_string());
    let (mut fuzz, mut panics) = (false, false);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        let mut val = || args.next().unwrap_or_else(|| die(&format!("{a} needs a value")));
        match a.as_str() {
            "--lines" => lines = Some(val().replace('_', "").parse().unwrap_or_else(|_| die("bad --lines"))),
            "--seed" => seed = val().parse().unwrap_or_else(|_| die("bad --seed")),
            "--profile" => profile = val(),
            "-o" => out = Some(val()),
            "--fuzz" => fuzz = true,
            "--stats" => {
                let f = val();
                let s = std::fs::read_to_string(&f).unwrap_or_else(|e| die(&format!("{f}: {e}")));
                println!("{:34} {:>9} {:>9}", f.rsplit('/').next().unwrap(), "measured", "target");
                print!("{}", minigen::stats::report(&s));
                return;
            }
            "--panics" => panics = true,
            _ => die(&format!("unknown argument {a}")),
        }
    }
    if !["normal", "huge_fn", "tiny_fns", "types", "wide_match", "imports", "one_module"].contains(&profile.as_str()) {
        die("unknown profile");
    }
    let text = if fuzz {
        minigen::fuzz(seed, lines.unwrap_or(300), panics)
    } else {
        program(Cfg { seed, lines: lines.unwrap_or_else(|| die("--lines is required")), profile: Box::leak(profile.into_boxed_str()) })
    };
    match out {
        Some(f) => std::fs::write(&f, text).unwrap_or_else(|e| die(&format!("{f}: {e}"))),
        None => print!("{text}"),
    }
}
