# Tests of files, privacy and cfg

Each case is `name.rs`, or a directory `name/` with `main.rs` as root. rustc (of the version that `tools/rustversion.py` prints, `--edition 2021`) has confirmed every one.

| Directory | What |
|---|---|
| `spec_files`, `spec_files_err` | programs of several files; what is wrong in them, with file and line |
| `spec_privacy`, `spec_privacy_err` | visibility |
| `spec_cfg`, `spec_cfg_err` | `cfg`, `cfg_attr`, `cfg!`, `--cfg` |

    tests/spec_files/check.sh COMPILER [cases..]     # the same in the other five; 1 to 3 s each
    tests/spec_files/check.sh rustc                  # checks the tests themselves, error codes too
    tests/spec_files/check.sh --bless rustc          # writes the expected output after a change
    tools/filefuzz.py --cc COMPILER [-s SEED]        # random trees out of the other tests, 50 s; --flat, --vis: see --help

How a case says what it expects is in `spec_check.py`. The `.gitattributes` of the trees keep CR LF and byte order marks as they are.
