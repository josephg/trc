# `cargo test`

What cargo does, seen from the compiler (cargo 1.100, `cargo test -v`):

- It compiles each target once more with `--test`: the library (without `--crate-type`), each binary, each file in `tests/` and `examples/`. The result is a program
  `deps/NAME-HASH`. Libraries that those need are compiled as always. A target with `harness = false` gets `--cfg test` and is a plain program with a `main`.
- It runs each program with the arguments behind `--`, one after the other, and looks only at the exit code: 0, or 101 if a test failed. All else on the screen is of the program.
- Doc tests are run by `rustdoc --test`, which we do not have: `cargo test --lib --bins --tests` leaves them out.

What `--test` means for us:

- `cfg(test)` is set, and `#[test]` fns are kept. (Without it they are dropped, as now.) A crate without `main` is fine; one that is there is an ordinary fn that nobody calls.
- The program is one, whatever `#![crate_type]` says. Its entry calls every `#[test]` fn, sorted by path, private ones too: it is made as IR (`Fx::tests`, beside `Fx::start`), so no names are looked up.
- Attributes: `#[ignore]`, `#[ignore = "why"]`, `#[should_panic]`, `#[should_panic(expected = "text")]`. A test gives `()`, or `Result` or anything else with `Termination`.
  Errors as in rustc: a test with parameters, with generic parameters, `#[test]` on what is no fn. `#[bench]` is unstable and stays unsupported.
- The part in the library (`core/src/lib/test.rs`, only compiled into a program that has tests) reads the arguments: filters, `--exact`, `--skip S`, `--ignored`, `--include-ignored`,
  `--list`, `--nocapture`/`--no-capture`, `--show-output`, `-q`/`--quiet`, `--test-threads N`, `--color C`, `--format pretty|terse`. Anything else is an error, exit code 101 as in libtest.

**Each test runs in a process of its own**, from the time when panics always ended the program: `fork`, both outputs into a pipe, `waitpid`. libtest does the same under `-Zpanic-abort-tests`. A child that ends with
code 0 has passed; the panic's message is looked at for `expected`. A test that calls `exit` or crashes fails alone. One after the other: `fork` costs about 0.1 ms, and `--test-threads` changes
nothing but is accepted. WebAssembly has no processes: there the tests run in the program itself, and the first that fails ends it, after its line and the summary so far.

The output is that of libtest, line for line, but for the time at its end and the number of the thread in a panic message.
