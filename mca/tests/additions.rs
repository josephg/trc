//! What llvm-mca does not see.

use mca::decode::{decode_all, Inst};
use mca::estimate::{estimate, Estimate, Processor};
use mca::forms::Forms;
use mca::program::Finding;

/// Two writes of 16 bytes, a read of both, and `vpcmpeqb` for the next round.
const HALVES: &str = "0f110424 0f11442410 c5fc100c24 c5ed74c1";
/// The same with one write, behind `vinserti128`.
const WHOLE: &str = "c4e37d38c001 c5fc110424 c5fc100c24 c5ed74c1";
/// `vpaddb` with 32 bytes, then SSE: two loads, two shifts, `por`, `movaps`.
const MIXED: &str = "c5edfc1e 0f1006 0f104e10 660f73d80d 660f73f903 660febc1 0f28f0";
/// The same in the form of AVX.
const VEX: &str = "c5edfc1e c5f81006 c5f8104e10 c5f973d80d c5f173f903 c5f9ebc1 c5f828f0";

fn insts(hex: &str) -> Vec<Inst> {
    let digits: String = hex.split(' ').collect();
    let byte = |n: usize| u8::from_str_radix(&digits[n..n + 2], 16).expect("two digits");
    let code: Vec<u8> = (0..digits.len()).step_by(2).map(byte).collect();
    let (insts, failure) = decode_all(&Forms::read(), &code, 0);
    assert_eq!(failure, None);
    insts
}

fn on(processor: &str, hex: &str) -> Estimate {
    let processor = Processor::new(processor, false).expect("it is known");
    estimate(&insts(hex), &processor, 200).expect("it has all of these")
}

/// Within a tenth, or half a cycle.
fn near(found: f64, measured: f64) -> bool {
    (found - measured).abs() <= f64::max(measured / 10.0, 0.5)
}

#[test]
fn text() {
    let text: Vec<String> = insts(HALVES).iter().map(Inst::to_string).collect();
    assert_eq!(
        text,
        ["movups [rsp], xmm0", "movups [rsp + 0x10], xmm0", "vmovups ymm1, [rsp]", "vpcmpeqb ymm0, ymm2, ymm1"]
    );
}

#[test]
fn as_measured_on_zen4() {
    for (hex, measured) in [(HALVES, 22.0), (WHOLE, 12.0), (VEX, 1.5), (MIXED, 4.5)] {
        let found = on("znver4", hex).cycles();
        assert!(near(found, measured), "{hex}: {found}, measured {measured}");
    }
}

#[test]
fn blocked_read_is_found() {
    let blocked = Finding::BlockedRead { read: 2, bytes: 32, writes: vec![0, 1] };
    assert!(on("skylake", HALVES).findings.contains(&blocked));
    assert_eq!(on("skylake", WHOLE).findings, []);
}

#[test]
fn sse_beside_avx() {
    let is_transition = |x: &Finding| matches!(x, Finding::Transition { .. });
    let is_merge = |x: &Finding| matches!(x, Finding::Merge { .. });
    assert!(on("haswell", MIXED).findings.iter().any(is_transition));
    assert!(on("skylake", MIXED).findings.iter().any(is_merge));
    assert_eq!(on("znver2", MIXED).findings, []);
    for processor in ["haswell", "skylake", "znver3", "znver4", "znver5"] {
        assert_eq!(on(processor, VEX).findings, [], "{processor}");
    }
}

#[test]
fn unknown_is_told() {
    let (insts, failure) = decode_all(&Forms::read(), &[0x90, 0x06, 0x90], 0x100);
    assert_eq!(insts.len(), 1);
    assert_eq!(failure.map(|x| x.0), Some(0x101));
}
