//! Without our additions the simulation is that of llvm-mca: the same number of cycles, to the last one.
//! tests/llvm-mca.txt is made by `tools/compare.py --write`, of tests/snippets.s.

use mca::decode::decode_all;
use mca::estimate::{estimate, Processor};
use mca::forms::Forms;

const PROCESSORS: [&str; 7] = ["haswell", "skylake", "icelake-client", "alderlake", "znver2", "znver3", "znver4"];

fn bytes(hex: &str) -> Vec<u8> {
    let digits: Vec<char> = hex.chars().filter(|x| *x != '.').collect();
    let byte = |x: &[char]| u8::from_str_radix(&x.iter().collect::<String>(), 16).expect("two digits");
    digits.chunks(2).map(byte).collect()
}

#[test]
fn same_cycles_as_llvm() {
    let forms = Forms::read();
    let text = include_str!("llvm-mca.txt");
    let processors = PROCESSORS.map(|x| Processor::new(x, true).expect("it is known"));
    let (mut compared, mut wrong) = (0, vec![]);
    for line in text.lines().filter(|x| !x.starts_with('#')) {
        let fields: Vec<&str> = line.split(' ').collect();
        let (insts, failure) = decode_all(&forms, &bytes(fields[1]), 0);
        assert!(failure.is_none(), "{}: {failure:?}", fields[0]);
        for (processor, expected) in processors.iter().zip(&fields[2..]) {
            let Ok(expected) = expected.parse::<u32>() else {
                continue;
            };
            let found = estimate(&insts, processor, 100).expect("LLVM has it").trace.cycles;
            compared += 1;
            if found != expected {
                wrong.push(format!("{} on {}: {found}, llvm-mca {expected}", fields[0], processor.name));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(compared > 900, "only {compared} compared");
}
