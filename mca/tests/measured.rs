//! Against what a Zen 3 and a Zen 4 took, each only against its own: tests/zen3.txt and tests/zen4.txt say which machines they were.
//! Made with tools/measure.c and `tools/measure.py table`.
//! The limits are a little above what is reached, so that a change for the worse shows.

use mca::decode::decode_all;
use mca::estimate::{estimate, Processor};
use mca::forms::Forms;

struct Loop<'a> {
    name: &'a str,
    measured: f64,
    code: Vec<u8>,
}

/// Loops that take less than this are not looked at: there is nothing in them.
const LEAST: f64 = 0.4;

fn loops(text: &str) -> Vec<Loop<'_>> {
    let read = |line| {
        let [name, measured, _, hex] = str::split(line, ' ').collect::<Vec<_>>()[..].try_into().expect("four fields");
        let digits: Vec<char> = hex.chars().filter(|x| *x != '.').collect();
        let byte = |x: &[char]| u8::from_str_radix(&x.iter().collect::<String>(), 16).expect("two digits");
        let measured = measured.parse().ok().filter(|x| *x > LEAST)?;
        Some(Loop { name, measured, code: digits.chunks(2).map(byte).collect() })
    };
    text.lines().filter(|x| !x.starts_with('#')).filter_map(read).collect()
}

/// `mean`: the largest mean error, `near`: how many have to be within a tenth.
fn check(name: &str, text: &str, mean: f64, near: f64) {
    let forms = Forms::read();
    let processor = Processor::new(name, false).expect("it is known");
    let mut errors = vec![];
    for one in loops(text) {
        let (insts, failure) = decode_all(&forms, &one.code, 0);
        assert_eq!(failure, None, "{}", one.name);
        let found = estimate(&insts, &processor, 200).expect("it has all of these").cycles();
        errors.push((found - one.measured).abs() / one.measured);
    }
    let count = errors.len() as f64;
    let found_mean = errors.iter().sum::<f64>() / count;
    let found_near = errors.iter().filter(|x| **x <= 0.1).count() as f64 / count;
    assert!(count > 150.0, "only {count} loops");
    assert!(found_mean < mean, "{name}: mean error {found_mean:.3}");
    assert!(found_near > near, "{name}: {found_near:.3} of them within a tenth");
}

#[test]
fn near_zen3() {
    check("znver3", include_str!("zen3.txt"), 0.055, 0.8);
}

#[test]
fn near_zen4() {
    check("znver4", include_str!("zen4.txt"), 0.055, 0.8);
}
