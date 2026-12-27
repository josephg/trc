//! Against what a Zen 4 took, measured with tools/measure.c: tests/zen4.txt, made by `tools/measure.py table`.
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

#[test]
fn near_what_was_measured() {
    let forms = Forms::read();
    let processor = Processor::new("znver4", false).expect("it is known");
    let loops = loops(include_str!("zen4.txt"));
    let mut errors = vec![];
    for one in &loops {
        let (insts, failure) = decode_all(&forms, &one.code, 0);
        assert_eq!(failure, None, "{}", one.name);
        let found = estimate(&insts, &processor, 200).expect("it has all of these").cycles();
        errors.push((found - one.measured).abs() / one.measured);
    }
    let mean = errors.iter().sum::<f64>() / errors.len() as f64;
    let near = errors.iter().filter(|x| **x <= 0.1).count() as f64 / errors.len() as f64;
    assert!(loops.len() > 150, "only {} loops", loops.len());
    assert!(mean < 0.08, "mean error {mean:.3}");
    assert!(near > 0.8, "{near:.3} of them within a tenth");
}
