// What a program of `--test` calls, see `Fx::tests`: `add` or `bench` for each `#[test]` and `#[bench]`, and `run` as
// its `main`.
#![feature(test)]
extern crate test;
use std::process::{ExitCode, Termination};
use std::sync::{Arc, Mutex};
use test::{ShouldPanic, StaticTestName, TestDesc, TestDescAndFn, TestFn, TestType};
static LIST: Mutex<Vec<TestDescAndFn>> = Mutex::new(Vec::new());
/// `flags`: 1 `#[ignore]`, 2 `#[should_panic]`.
pub fn add<T: Termination + 'static>(
    f: fn() -> T,
    name: &'static str,
    flags: u32,
    why: &'static str,
    expected: &'static str,
    file: &'static str,
    line: usize,
    col: usize,
    end: usize,
) {
    push(
        TestFn::DynTestFn(Arc::new(move || test::assert_test_result(f()))),
        name,
        flags,
        why,
        expected,
        file,
        line,
        col,
        end,
    );
}
pub fn bench<T: Termination + 'static>(
    f: fn(&mut test::Bencher) -> T,
    name: &'static str,
    flags: u32,
    why: &'static str,
    expected: &'static str,
    file: &'static str,
    line: usize,
    col: usize,
    end: usize,
) {
    push(
        TestFn::DynBenchFn(Arc::new(move |b| test::assert_test_result(f(b)))),
        name,
        flags,
        why,
        expected,
        file,
        line,
        col,
        end,
    );
}
fn push(
    testfn: TestFn,
    name: &'static str,
    flags: u32,
    why: &'static str,
    expected: &'static str,
    file: &'static str,
    line: usize,
    col: usize,
    end: usize,
) {
    let should_panic = if flags & 2 == 0 {
        ShouldPanic::No
    } else if expected.is_empty() {
        ShouldPanic::Yes
    } else {
        ShouldPanic::YesWithMessage(expected)
    };
    let desc = TestDesc {
        name: StaticTestName(name),
        ignore: flags & 1 != 0,
        ignore_message: if why.is_empty() { None } else { Some(why) },
        source_file: file,
        start_line: line,
        start_col: col,
        end_line: line,
        end_col: end,
        should_panic,
        compile_fail: false,
        no_run: false,
        test_type: TestType::Unknown,
    };
    LIST.lock().unwrap().push(TestDescAndFn { desc, testfn });
}
pub fn run() -> ExitCode {
    let l = std::mem::take(&mut *LIST.lock().unwrap());
    test::test_main_env_args(&l.iter().collect::<Vec<_>>())
}
