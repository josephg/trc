# What comes next

Wishes of the user of 2026-12-25, in their order. What stands under "Thoughts" is ours; "Decided" was agreed with the user the same day.

## First
1. **Borrow checker** lands, then rounds of making it cheaper (docs/research/borrowck.md).
2. **New versions of Rust**, every six weeks: `tools/newrust.py VERSION`, first used for 1.101.0 in place of 1.100.1. What is left of a version is in docs/rust/VERSION.md.

   *Thoughts.* `tools/newrust.py VERSION`: takes the tests and the library of the version, applies std.patch and shows what does not fit, runs tests/ui and lists what is new against the old version, by test, and makes a list
   from the release notes. Then only the real differences are work. *Decided:* right after the borrow checker, before the long tail is sorted, or the sorting is done twice.
3. **The long tail** of tests/ui: each test that fails is either made to pass or ignored for a reason.

   *Thoughts.* Sort before mending. A file with one line for each failing test: `fix`, `ignore` with the reason, or `later`, and its cause; tools/upstream.py reads it and shows the share of
   the tests that matter. Then work by cause, not by test, in this order: wrong results and crashes, valid programs rejected, wrong programs accepted, errors with another text or place.
   A limit of about an hour for a test that stands alone. Real crates and their own tests say what matters more than tests/ui does: try more of them at the same time.

   *Counting (user, 2026-12-26).* What derust is never to support is not in the total: 100 % means finished. `ignore` in triage.txt is only for that.

3a. **The messages of rustc, exactly** (user, 2026-12-26), after the code is formatted and cleaned up; real programs that do not build or behave as with rustc go first.

   *Now* (batch 94, 9503 tests of one crate that both reject; seeds and script are not kept): the same number of errors in 59 %, the same places to the column in 36 %, the same first lines in 18 %.
   We print the first line and the place, without code, labels, notes and suggestions.
   *Steps.* (1) `tools/upstream.py` compares with the `.stderr`, as a second score beside the first, for each step: codes, first lines, places. (2) Source lines with labels, in rustc's layout. (3) Notes, help, suggestions.
   (4) Warnings, and JSON for editors and `cargo fix`. *Rule.* No work in programs without errors: instructions of r100, n100 and real crates stay the same. What a message needs is found by reading the body again, as `blame.rs` does for the borrow checker.

3b. **Compile time that programs pay for features they do not use** (user, 2026-12-26), after the clean-up: about 16 ms of 85 for r100 on one thread came with the language features of 22 to 24 December. Three quarters of it is in reading bodies.
   Also look at the 24 % more machine code that the same program gives, and what the tables of the library (49,000 fns, 59,000 types) cost.
   And the 23 million instructions (4 %) that batch 94 added to r100 and r1m: `uncalled::find` reads the names of all bodies. Real crates gain more than that or stay the same.

## Then
4. **Cargo, linking and incremental compiling: research first, code later.** Questions of the user: is there a linker of our own, and do we want to use it? Object files that fit LLVM's?
   How to be much better than rustc at incremental builds?

   *Now.* We have no separate linker: elf.rs, macho.rs and wasm.rs write the finished program from memory, on all threads (4 to 10 ms for real programs). objs.rs reads object files of C in static
   libraries (ELF x86-64, Mach-O arm64). We write no object files, so no `staticlib`, and no `cdylib` or `dylib` but for wasm. Libraries are images of our own form, not rustc's.
   Kept code of dependencies: docs/research/cached-code.md. Measured, with an order of steps: docs/research/builds.md.

   *Thoughts.* Keep the direct way as the default. Object files as a second output, in the usual formats and with the C ABI, for `staticlib`, `--emit=obj` and foreign linkers; LLVM bitcode
   and rustc's own rlibs are not worth it, as their form changes with each version. To look into for incremental builds: what macros made, kept by the hash of their input (half of the time of
   `json`); kept code of dependencies; kept code of the program's own fns by hash; a crate whose signatures did not change must not make those above it compile again, which cargo decides by
   the time of files; a compiler that stays between builds; where cargo's own 11 to 36 ms go. Never wrong code: each kept thing needs a key that can be checked by a fuzzer.
5. **Targets:** Windows (x86-64 and arm64), arm64 Linux, wasm32-unknown-unknown, iOS at some point, and perhaps much later C as output. 64-bit only.

   *Now.* wasm32-unknown-unknown is there. *Thoughts.* arm Linux first: its two halves, the arm64 backend and ELF, exist. Windows on x86-64 is the large one: PE files, the ABI of
   Microsoft, unwinding by tables of its own, import libraries, COFF objects; Windows on arm after it. *Decided:* leaf and simbox can be booted into Windows by the user for tests; ask then. C output depends on a target as well (layouts, libc); hard are
   unwinding, overflow and aliasing. It would let derust start on machines for which it has no backend.

   Tier 1 of rustc, without the 32-bit ones: `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu` (there), `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`, `aarch64-pc-windows-msvc`,
   `x86_64-pc-windows-gnu`. Of tier 2 worth it: `x86_64`/`aarch64-unknown-linux-musl` (programs that need no libc, usual in containers), `aarch64-apple-ios` with `-sim` (near to macOS arm64, but apps need
   `staticlib` or `cdylib` for Xcode), `aarch64-linux-android` (near to arm64 Linux, needs `cdylib`), `aarch64-unknown-freebsd`. Order: arm64 Linux, musl, Windows x86-64, Windows arm64, iOS, Android.
6. **Self hosting, and compiling rustc** without its C++ parts, as a link in a bootstrap chain.

   *Now.* derust compiles itself, and that compiler makes the same bytes (tools/selfhost.py). *Thoughts.* rustc 1.100.1 has 34 MB of source and names 114 unstable features
   (language and library). *Decided:* an unstable feature needs a reason, and this is one: those that rustc uses are built, behind `RUSTC_BOOTSTRAP=1` as in rustc. Also needed: `dylib`
   for `rustc_driver`, and linking LLVM's C++ libraries, or the backend with Cranelift, which needs no C++. First goal: `cargo check` of the compiler; it is also a very good test.
