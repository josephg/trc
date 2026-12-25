# Programs that are slow with `-O`

Benchmarks that others wrote, over 3 times as slow as with `rustc -O`. Made with `tools/survey.py` (which says where they come from), 24 Dec 2026, x86-64,
compiler 596b29ca, `--std real -O`. One build of each and one place for its code: factors below 1.5 mean little, those here do.

## Whole programs

25 Dec 2026, compiler 8e207d87, against `rustc -O` 1.100.1; user time, least of three runs, one layout (in brackets rustc -O1):

matmul **3.1** (1.8), fannkuch **2.5** (2.5), sudoku **2.2** (1.2), primes **2.0** (1.0), nsieve 1.7 (1.6), fasta-1 1.7 (1.2), merkletrees 1.6 (1.0), binarytrees-5 1.6 (0.8), bedcov 1.5 (1.0),
binarytrees-3 1.5 (0.8), fasta-6 1.3 (1.0), nbody 1.3 (1.3), nqueen 1.3 (1.2), matmul-iter 1.05 (1.0), spectral-norm 0.9 (1.0), brainfuck 0.85 (1.3). Mean by cycles: 1.53, rustc -O1 1.17.
The day before: sudoku 6.5, matmul 4.7, fannkuch 3.6, primes 2.2, the others within 0.3 of now.

The 21 programs of `bench/runtime`, 4 layouts each: 1.57 times the cycles of `rustc -O` (1.56 to 1.58), 1.86 times the instructions; rustc -O1: 1.14 and 1.18.

## What is left against rustc -O, by cause

25 Dec 2026, compiler 8e207d87, over 37 programs (the 21 and the 16 above). A program counts as touched where the cause is over 5 % of its instructions unless it says otherwise. One layout each if nothing else is said, so single programs can be off by several percent.

- Inlining: 10 programs (calls, push, pop). Measured with four layouts each, `-C opt=inline=N`: 24 in place of 16 takes 0.8 % of the cycles, 32 takes 1.2 % (modular 16, vec_map 10, trace 8, hash 5 %; iter gets 7 % slower), while the compiler needs 2.2 % and 4.1 % more instructions on r100. Not worth it, so it stays at 16. That sieve won 26 % with 32 was one lucky layout.
  iter: five loops of five fns end up in one fn; what a loop adds up is used behind the next loops, so its life covers them all, and it goes to the stack for all of it, also in its own loop.
- Values in memory: places a loop updates on each round (over 10 % of the cycles in such loops where rustc has none: format, nbody, parse, sha, vec_sort, sort, sudoku, fasta-1) and loads that wait for a store in smaller parts (25 more per 1000 cycles than rustc: fannkuch, modular, hash, fasta-1, sudoku, parse, primes, grid). The gain of the first is not measured.
  The second was tried on x86-64, two layouts each. All copies in parts of 8 or of 4 bytes: the 37 programs get 0.4 to 2.7 % slower (binarytrees 29 %, as pointers are then stored in halves). Only types aligned to 4 in parts of 4: 0.1 % faster, modular 2 %. Of the small benchmarks char::methods needs 21 % less (the changes of case 18 to 46 %: they give `[char; 3]` back; to_digit_radix_var 20 % more), addr_parser nothing.
  addr_parser: what takes time are values on the stack for want of registers, and the parser's state behind `&mut self`, written back for each byte. char::methods::to_digit: the state of the iterator behind the `&mut self` of `try_fold`.
- Registers: 20 programs have more stack accesses. Two registers fewer cost 2.7 % (21) and 4.1 % (16); what more or better chosen ones would bring is not measured.
- Bounds checks: 8 programs. Without any check: 1.2 % (21) and 0.1 % (16) fewer cycles, for 5 % fewer instructions.
- Vectors: what they bring rustc is 4 % (21) and 7 % (16), nearly all of it in matmul of the survey, vec_matrix, nbody and iter.
- Small patterns (moves, load and extend in two, jumps over jumps, division by constants): 34 programs, 28 % of the instructions, gain in cycles not measured.

## Small benchmarks

Compiler 8e207d87, 229 as below: median 2.09 (rustc -O1 1.05); 62 are over 3, 15 under 1.1. The list below is of the compiler before.

Compiler a0a090d4. 229 of the library (core) and of rustc-perf that take 5 ns or more: median 2.2; 74 are over 3, 33 slower than a debug build of rustc, 4 faster than `rustc -O`. Not covered yet: `ascii`, `num`, `str` and `tuple` of core, most of alloc.

Until 24 Dec 2026 `std::hint::black_box` did nothing with `-O`, so what was measured before that was partly optimised away. It changed little as a whole (median 2.91 before, 2.88 after),
but some entries were too good, such as rc_deref (1.0, in truth 2.0).

Some change from one compiler to the next though the code does not. Counted per call, with two compilers (a loop of 8 instructions takes 1.17 or 2.0 cycles a round, by where it lies):

| | instructions | cycles, one | cycles, the other |
|---|---|---|---|
| flat_map_sum | 8,012,010 / 8,012,010 | 1,185,000 | 2,018,000 |
| inspect_sum | 8,000,008 / 8,000,009 | 1,167,000 | 2,000,000 |
| take_while_chain_sum | 17,444,491 / 17,444,490 | 3,445,000 | 4,556,000 |
| zip_then_skip | 52,173 / 52,173 | 20,400 | 10,500 |
| rposition | 1,361 / 1,362 | 334 | 337 |

Branch misses are the same, too. In flat_map_sum the loop has the same 37 bytes in both; in the fast program they lie within one line of 64 bytes, in the slow one they cross into the next.
Since `place` (25 Dec 2026) this is no longer left to chance, see docs/research/layout-noise.md.
Of write_vec_macro_debug it is the time with rustc that changes (48 to 73 us), ours is the same (103 to 110 us).

- `core::iter`: next_chunk_copied 105, zip_then_skip 92, next_chunk_trusted_random_access 82, zip_copy 41, range_step_by_fold_u16 20, flat_map_chain_ref_sum 8.6, range_step_by_loop_u32 7.4, zip_add 5.6, skip_trusted_random_access 5.5, multiple_take 5.4, next_chunk_filter_even 4.8, next_chunk_filter_map_even 4.7, flat_map_chain_sum 4.5, next_chunk_filter_predictably_true 4.4, next_chunk_filter_map_mostly_false 4.3, filter_map_sum 4.1, take_while_chain_ref_sum 4.0, range_step_by_fold_usize 3.9, next_chunk_filter_map_predictably_true 3.7, partial_cmp 3.5, lt 3.5, filter_map_ref_sum 3.2, next_chunk_filter_mostly_false 3.1, take_while_chain_sum 3.1, enumerate_chain_ref_sum 3.1
- `core::net::addr_parser`: parse_ipaddr_v4 11, parse_socketaddr_v4 7.8, parse_socket_v4 7.4, parse_ipv4 7.4, parse_ipaddr_v6_full 7.4, parse_ipv6_full 7.3, parse_ipaddr_v6_compress 6.7, parse_ipv6_compress 6.5, parse_ipaddr_v6_v4 6.3, parse_ipv6_v4 6.0, parse_socketaddr_v6 5.5, parse_socket_v6 5.4, parse_socket_v6_scope_id 5.1
- `core::slice`: fill_byte_sized 24, swap_with_slice_5x_usize_3000 6.3, swap_with_slice_4x_usize_30 6.3, swap_with_slice_5x_usize_30 6.3, swap_with_slice_4x_usize_3000 6.1, swap_with_slice_usize_3000 6.0, rotate_64_usize_4 5.8, swap_with_slice_usize_30 5.1, swap_with_slice_rgb_3000 4.9, swap_with_slice_u8_3000 4.4
- `core::char::methods`: ascii_char_to_uppercase 4.3, ascii_mix_to_uppercase 4.2, non_ascii_char_to_uppercase 4.2, to_ascii_lowercase 4.0, to_ascii_uppercase 3.9, non_ascii_char_to_lowercase 3.8, ascii_mix_to_lowercase 3.8, ascii_char_to_lowercase 3.8
- `core::pattern`: ends_with_str 5.0, ends_with_char 5.0, find_char_short_haystack 4.2, starts_with_char 3.5, find_char_early_return 3.3, starts_with_str 3.0
- `core::fmt`: write_i128_bin 24, write_i128_oct 17, write_i128_hex 15 (since then `u128` by a const power of two is a shift: about 2 times the instructions of rustc, 27 to 36 before; base 10 2.7 times, 3.2 before, the rest of it are the bounds of slices that `assert_unchecked` tells LLVM), write_i128_exp 3.6, write_u128_max 3.5
- `core::array`: map_256byte_8byte_256 16, map_8byte_256byte_256 14, map_8byte_8byte_256 10, map_8byte_8byte_8 10, map_8byte_8byte_64 9.8
- `arc-rc/rc_decrement`: arc-rc/rc_decrement 4.0
- `core::hash::sip`: u64 3.0
