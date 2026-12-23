use minigen::{program, Cfg};

const USAGE: &str = "\
usage: minigen --lines N [--seed S] [--profile P] [-o FILE]
       minigen --profile real --lines N [--instances F] [--closures] [--drop] [--macros [--handwritten]] [--numbers] [--prints] [--seed S] [-o FILE]
       minigen --profile generics --lines N [--instances K] [--uses U] [--handwritten] [--seed S] [-o FILE]
       minigen --profile traits --lines N [--level L] [--instances K] [--uses U] [--handwritten]
               [--extra-impls N] [--extra-traits N] [--decoys] [--seed S] [-o FILE]
       minigen --profile closures --lines N [--instances K] [--uses U] [--handwritten] [--mix] [--seed S] [-o FILE]
       minigen --profile drop --lines N [--instances K] [--uses U] [--handwritten] [--seed S] [-o FILE]
       minigen --profile macros --lines N [--uses U] [--handwritten] [--seed S] [-o FILE]
       minigen --profile numbers --lines N [--seed S] [-o FILE]
       minigen --profile modern --lines N [--with vec,lib,alloc,async] [--seed S] [-o FILE]
       minigen --fuzz [--panics] [--ptr32] [--lines N] [--seed S] [-o FILE]
       minigen --stats FILE
  --similar-names  with any profile: most names are in long runs with a common beginning, like `field0` to `field89`
  --lines    code lines (without comments and blank lines)
  --profile  normal huge_fn tiny_fns types wide_match imports one_module generics traits closures drop
             macros numbers real
             modern: what came after r100, at the rates of real code; `Vec`, `String`, `BTreeMap` and `Rc` are stand-ins in the program,
             --with vec takes the first, lib all but `BTreeMap`, alloc all of the real ones, async adds `async fn`: for compilers that have these
             (real: the mix of normal plus traits and generics at the rates of real code)
 real only:
  --instances    factor on the number of instances per generic item, whose distribution is that of three
                 applications (default 1; 0 gives every item one instance)
  --closures     mix in closures at the rate of real code (14 per 1000 lines)
  --drop         mix in owning types with Drop impls (31 variables of such types and 0.24 impls per 1000 lines)
  --numbers      mix in floats, 128-bit integers, methods of integers and atomics (rates: extras.rs)
  --prints       derive(Debug) and println!, eprintln!, write! put into the finished program (rates: prints.rs)
                 Without any, the output is that of older versions, byte by byte
 closures only (--lines counts the generated modules, without drivers and helpers; --instances and --uses are about
 the generic items, which have closures in their bodies; the hand-written form has capture structs with methods in
 place of closures, and neither traits nor type parameters; fn pointers stay):
  --mix          print on stderr how many closures there are, and of what kinds
 drop only (--lines counts the generated modules in the form with Drop, without drivers and the base types; --instances and
 --uses are about the generic items; the hand-written form has no Drop impls, but calls of clean-up fns)
 macros only (--lines counts the generated modules in the form with macros; the hand-written form is the same with every call
 expanded; it prints the same):
  --uses          calls of each macro (default 8)
 traits only (--lines counts the generated modules, without drivers, vocabulary and extras; --instances, --uses and
 --handwritten as for generics; the hand-written form has neither traits nor type parameters):
  --level         1: required, provided and static methods, supertraits, bounds, where-clauses, generic impls (default)
                  2: also associated types and consts, traits with parameters, blanket impls, impls on primitives,
                  references and tuples, Copy and Clone, types fixed only by a later statement
  --extra-impls   impls added to each local trait, for types nothing else uses (default 0)
  --extra-traits  traits added to the scope of every module, one in four sharing a method name (default 0)
  --decoys        control for the two: the same text, but the impls go to uncalled copies of the traits, and the
                  traits are not imported
 generics only (--lines counts the generic items, not their uses):
  --instances    distinct type arguments each generic item is used with, 1 to 16 (default 4)
  --uses         uses of each item, cycling through the type arguments (default: as --instances). With U fixed,
                 K changes only type arguments, so time differences are due to instances alone
  --handwritten  the same program with every instance written out as non-generic items
  --paren-commas also emit `(x as *const P<T, U>)`, which core used to misread as a tuple;
                 without it such expressions are written `({ .. })`";

fn die(m: &str) -> ! {
    eprintln!("minigen: {m}\n{USAGE}");
    std::process::exit(2)
}

fn main() {
    let (mut lines, mut seed, mut out, mut profile) = (None, 1u64, None, "normal".to_string());
    let (mut fuzz, mut panics) = (false, false);
    let (mut instances, mut uses, mut handwritten, mut paren_commas) = (None, None, false, false);
    let (mut level, mut extra_impls, mut extra_traits, mut decoys) = (None, 0, 0, false);
    let mut mix = false;
    let mut later = minigen::modern::Later::default();
    let (mut with_closures, mut with_drop, mut with_macros, mut with_numbers, mut with_prints) = (false, false, false, false, false);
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
            "--instances" => instances = Some(val().parse().unwrap_or_else(|_| die("bad --instances"))),
            "--uses" => uses = Some(val().parse().unwrap_or_else(|_| die("bad --uses"))),
            "--level" => level = Some(val().parse().unwrap_or_else(|_| die("bad --level"))),
            "--extra-impls" => extra_impls = val().parse().unwrap_or_else(|_| die("bad --extra-impls")),
            "--extra-traits" => extra_traits = val().parse().unwrap_or_else(|_| die("bad --extra-traits")),
            "--decoys" => decoys = true,
            "--closures" => with_closures = true,
            "--macros" => with_macros = true,
            "--drop" => with_drop = true,
            "--numbers" => with_numbers = true,
            "--prints" => with_prints = true,
            "--mix" => mix = true,
            "--with" => for x in val().split(',') { match x { "alloc" => later.alloc = true, "vec" => later.vec = true, "lib" => (later.vec, later.lib) = (true, true), "async" => later.asyn = true, _ => die("--with takes vec, lib, alloc and async") } },
            "--handwritten" => handwritten = true,
            "--paren-commas" => paren_commas = true,
            "--panics" => panics = true,
            "--similar-names" => minigen::names::SIMILAR.store(true, std::sync::atomic::Ordering::Relaxed),
            "--ptr32" => minigen::world::PTR.store(32, std::sync::atomic::Ordering::Relaxed),
            _ => die(&format!("unknown argument {a}")),
        }
    }
    if !["normal", "huge_fn", "tiny_fns", "types", "wide_match", "imports", "one_module", "generics", "traits", "closures", "drop", "macros", "numbers", "real", "modern"].contains(&profile.as_str()) {
        die("unknown profile");
    }
    let generics = profile == "generics" && !fuzz;
    let traits = profile == "traits" && !fuzz;
    let real = profile == "real" && !fuzz;
    if real && (uses.is_some() || handwritten && !with_macros || paren_commas) {
        die("of the options for generics, profile real has only --instances, and --handwritten with --macros");
    }
    let closures = profile == "closures" && !fuzz;
    let drops = profile == "drop" && !fuzz;
    let macros = profile == "macros" && !fuzz;
    if (with_closures || with_drop || with_macros || with_numbers || with_prints) && !real {
        die("--closures, --drop, --macros, --numbers and --prints need --profile real");
    }
    if mix && !closures {
        die("--mix needs --profile closures");
    }
    if !traits && (level.is_some() || extra_impls + extra_traits > 0 || decoys) {
        die("--level, --extra-impls, --extra-traits and --decoys need --profile traits");
    }
    if macros && instances.is_some() {
        die("profile macros has --uses, the calls per macro, but no --instances");
    }
    if (traits || closures || drops || macros) && paren_commas {
        die("--paren-commas needs --profile generics");
    }
    if !generics && !traits && !closures && !drops && !macros && !real && (instances.is_some() || uses.is_some() || handwritten || paren_commas) {
        die("--instances, --uses, --handwritten and --paren-commas need --profile generics, traits, closures, drop or macros");
    }
    let text = if fuzz {
        minigen::fuzz(seed, lines.unwrap_or(300), panics)
    } else if generics {
        // Without --instances, few uses mean few instances.
        let instances = instances.unwrap_or(uses.unwrap_or(4).clamp(1, 4));
        let uses = uses.unwrap_or(instances);
        if !(1..=minigen::generics::MAX_INSTANCES).contains(&instances) || uses < instances {
            die(&format!("--instances must be 1 to {} and at most --uses", minigen::generics::MAX_INSTANCES));
        }
        let lines = lines.unwrap_or_else(|| die("--lines is required"));
        minigen::generics::program(&minigen::generics::Cfg { seed, lines, instances, uses, handwritten, paren_commas })
    } else if traits {
        let instances = instances.unwrap_or(uses.unwrap_or(4).clamp(1, 4));
        let uses = uses.unwrap_or(instances);
        let level = level.unwrap_or(1);
        if !(1..=minigen::traits::MAX_INSTANCES).contains(&instances) || uses < instances {
            die(&format!("--instances must be 1 to {} and at most --uses", minigen::traits::MAX_INSTANCES));
        }
        if !(1..=2).contains(&level) {
            die("--level must be 1 or 2");
        }
        let lines = lines.unwrap_or_else(|| die("--lines is required"));
        minigen::traits::program(&minigen::traits::Cfg { seed, lines, level, instances, uses, handwritten, extra_impls, extra_traits, decoys })
    } else if closures {
        let instances = instances.unwrap_or(uses.unwrap_or(4).clamp(1, 4));
        let uses = uses.unwrap_or(instances);
        if !(1..=minigen::closures::MAX_INSTANCES).contains(&instances) || uses < instances {
            die(&format!("--instances must be 1 to {} and at most --uses", minigen::closures::MAX_INSTANCES));
        }
        let lines = lines.unwrap_or_else(|| die("--lines is required"));
        let (text, what) = minigen::closures::program(&minigen::closures::Cfg { seed, lines, instances, uses, handwritten });
        if mix {
            eprint!("{what}");
        }
        text
    } else if drops {
        let instances = instances.unwrap_or(uses.unwrap_or(4).clamp(1, 4));
        let uses = uses.unwrap_or(instances);
        if !(1..=minigen::drop::MAX_INSTANCES).contains(&instances) || uses < instances {
            die(&format!("--instances must be 1 to {} and at most --uses", minigen::drop::MAX_INSTANCES));
        }
        let lines = lines.unwrap_or_else(|| die("--lines is required"));
        minigen::drop::program(&minigen::drop::Cfg { seed, lines, instances, uses, handwritten })
    } else if macros {
        let uses = uses.unwrap_or(8);
        if uses == 0 {
            die("--uses must be at least 1");
        }
        let lines = lines.unwrap_or_else(|| die("--lines is required"));
        minigen::macros::program(&minigen::macros::Cfg { seed, lines, uses, handwritten })
    } else if profile == "modern" {
        minigen::modern::program(&minigen::modern::Cfg { seed, lines: lines.unwrap_or_else(|| die("--lines is required")), later })
    } else if profile == "numbers" {
        minigen::numbers::program(seed, lines.unwrap_or_else(|| die("--lines is required")))
    } else {
        let text = program(Cfg { seed, lines: lines.unwrap_or_else(|| die("--lines is required")), instances: instances.map_or(1.0, |n| n as f64), closures: with_closures, drops: with_drop, macros: with_macros, numbers: with_numbers, profile: Box::leak(profile.into_boxed_str()) });
        let text = if with_macros && handwritten { minigen::macros::expand::expand(&text) } else { text };
        if with_prints { minigen::prints::add(&text, seed) } else { text }
    };
    match out {
        Some(f) => std::fs::write(&f, text).unwrap_or_else(|e| die(&format!("{f}: {e}"))),
        None => print!("{text}"),
    }
}
