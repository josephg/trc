# How the real library comes with the compiler

A proposal; nothing of it is built. [M] measured, [I] inferred.

Wanted: one binary that makes programs for all platforms, works without rustc or rust-src, stays fast, and has the licences with it.

## Today

`--std real` needs rust-src of Rust 1.100.1 on the machine (78 MB). At the first use for a target the compiler reads it, puts `std.patch` over it and
writes one file of images, `derust-std-ID-TARGET[-O]/libstd`, beside itself or in the directory for temporary files. Later compiles map that file.

| [M], ce652ab4 or a day older | arm64 macOS | x86-64 Linux | x86-64 FreeBSD | wasm32-wasip1 | wasm32-unknown |
|---|---|---|---|---|---|
| images on disk, MB (sparse) | 164 | 166 | 163 | 124 | 121 |
| the same with `zstd -3` | 17.4 | 18.1 | 17.5 | 13.8 | 13.4 |
| the same with `zstd -19` | 12.8 | 12.9 | 12.6 | 9.9 | 9.6 |

A second set of about the same size is for `-O` (no checks for overflow). Making one takes 2.2 s for Linux and 1.6 s for WASI on simbox, and 1.4 to 2.9 s on the
busy laptop; nearly all of it on one thread. A later hello world takes 7 ms there as a process.

The text that the five targets need is 876 files, found from the images themselves:

| [M] | MB | zlib | xz | zstd -19 | lz4 -9 |
|---|---|---|---|---|---|
| as it is | 21.1 | 2.95 | 2.00 | 2.09 | 3.49 |
| lines that are only a comment made empty | 13.1 | 1.37 | 0.96 | 1.02 | 1.68 |

Unpacking the last row takes 7 ms with zlib's own code and 55 ms with that of xz. Line numbers stay the same, so a panic in the library names the same place as with rustc.

## The ways

| | A: text in the binary, images at first use | B: images in the binary | C: a folder beside it |
|---|---|---|---|
| binary (9.4 MB now) | 10.8 MB | about 125 MB: five targets, each with and without `-O` | 9.4 MB |
| to download | about 5 MB [I] | about 120 MB | as A or B, in an archive |
| on disk after use | 160 MB for each target and mode that is used | the same: images are mapped, so they must lie there unpacked | text 13 MB and the same images, or 1.6 GB of images |
| first compile for a target | 2.2 s | 0.1 to 0.2 s | 2.2 s, or nothing |
| later compiles | as now | as now | as now |
| cross compiling | every target from every host | same | same, if the folder has it |
| is it one file | yes | yes | no |
| newer library | new text and new patch in our sources | the same, and 10 images made and packed for each release | the same |
| a build of the compiler | needs only the packed file | has to run itself for all targets before it is complete | A or B |

- B unpacked in the binary, so that it could be mapped from there, would be 1.6 GB.
- An image belongs to one build of the compiler (`ID`). With B every build of ours, also those for tests, would have to make all ten.
- B with only the host's target would be 35 MB and still need A's text for the others: two ways in place of one.
- Zig is between A and C: sources of its library and of libc lie in a folder beside the binary (171 MB), and what a target needs is compiled at the first use
  into a cache (docs/research/zig-targets.md).
- The checks that need no code (`--check`) use the same images.

## Recommendation: A

1. `tools/stdpack.py RUST_SRC` writes `core/src/lib/std.z` (1.4 MB, zlib): the files from a list, comments made empty, `std.patch` stays apart as it differs by
   target. The file is committed, so a build needs neither rust-src nor a download. It grows the repository by 1.4 MB for each version of Rust.
2. The compiler unpacks it in memory at the first use only (about 100 lines for inflate, no dependency). The binary's pages with it are not touched otherwise, so
   that later compiles stay as fast [I].
3. Images go to a cache for the user rather than beside the compiler: `$DERUST_CACHE`, else `~/Library/Caches/derust` on macOS and `$XDG_CACHE_HOME/derust` or
   `~/.cache/derust` elsewhere, else the directory for temporary files as now. Images of other builds go after a day without use, as now.
4. `derust --make-std [TARGET..]` makes them ahead, for containers, CI and installers. Without it a CI job with an empty cache pays 2 s once.
5. `--rust-src DIR` stays, for trying another version.
6. Then make the first use shorter. It runs on one thread; core must come first, but the code for its instances can be made on all. My guess is about 1 s on
   eight cores [I]. This is worth more than any of B, as it also helps us after each build.

What a user sees with A: a download of a few MB, one pause of two seconds for each target, and one line that says why.

## A newer library

The library belongs to the version of the compiler, as with rustc: `std.patch` names the version, the commit and a sum. For a new one: rust-src of that version,
`tools/realstd.sh` for each target finds what stops us, `tools/stdpatch.py` writes the patch, `tools/stdpack.py` the text, then the tests. The fewer entries
the patch has the less work this is. Two versions in one binary would cost 1.4 MB more, but no one has asked for that.

## Licences

All crates in it may be taken under MIT or Apache-2.0 by their manifests, but for two: libm is MIT, with parts from musl that have their own notices, and compiler_builtins is "MIT AND
Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0)". [M: `license` in each Cargo.toml.] So:

- Blanking comments takes the notices out of the files; the packed file therefore has to have, whole, the LICENSE files of the library and of each vendored crate, libm's
  LICENSE.txt, and every notice at the head of a file that says something of its own. Packed this is some 10 KB [I].
- `derust --licenses` prints them, and says that the text was changed: comments made empty, and what `std.patch` lists.
- Programs contain compiled parts of the library, as with rustc. What its users have to pass on is the same.
- This is my reading, not a lawyer's.

## For the user to decide

- Is a pause of about 2 s at the first use for each target all right, against a download 25 times as large?
- Is the cache in the user's directory all right, 160 MB for each target and mode?
- May comments be left out of the packed text? With them the binary is 1.6 MB larger. Panics name the same lines either way.
