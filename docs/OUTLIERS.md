# Programs that are slow with `-O`

Benchmarks that others wrote, over 3 times as slow as with `rustc -O`. Made with `tools/survey.py` (which says where they come from), 24 Dec 2026, x86-64,
compiler 596b29ca, `--std real -O`. One build of each and one place for its code: factors below 1.5 mean little, those here do.

## Whole programs

Of 16: **sudoku 6.5**, **matmul 4.7**, **fannkuch 3.6**, primes 2.2, nsieve 1.9, bedcov 1.8, merkletrees 1.7, binarytrees-5 1.6, fasta-1 1.6, binarytrees-3 1.4, nbody 1.3, nqueen 1.3, fasta-6 1.2, matmul-iter 1.0, spectral-norm 1.0, brainfuck 0.8.

## Small benchmarks

229 of the library (core) and of rustc-perf that take 5 ns or more: median 2.9; 100 are over 3, 43 slower than a debug build of rustc. Not covered yet: `ascii`, `num`, `str` and `tuple` of core, most of alloc.

- `core::iter`: next_chunk_trusted_random_access 123, next_chunk_copied 122, zip_then_skip 91, zip_copy 91, range_step_by_fold_u16 18, skip_trusted_random_access 8.3, zip_add 8.2, next_chunk_filter_map_predictably_true 7.9, flat_map_chain_ref_sum 7.6, next_chunk_filter_predictably_true 7.5, range_step_by_loop_u32 7.3, next_chunk_filter_map_even 7.3, next_chunk_filter_even 6.7, multiple_take 5.3, filter_map_sum 4.9, take_while_chain_sum 4.8, next_chunk_filter_map_mostly_false 4.7, flat_map_chain_sum 4.5, take_while_chain_ref_sum 4.0, filter_ref_count 3.9, range_step_by_fold_usize 3.9, filter_chain_ref_count 3.9, filter_count 3.8, filter_chain_count 3.8, enumerate_chain_ref_sum 3.5, lt 3.5, filter_map_chain_sum 3.5, filter_map_chain_ref_sum 3.4, enumerate_chain_sum 3.4, enumerate_ref_sum 3.3, filter_map_ref_sum 3.3, enumerate_sum 3.3, partial_cmp 3.2, next_chunk_filter_mostly_false 3.2, skip_while_chain_ref_sum 3.0, inspect_chain_ref_sum 3.0, fuse_ref_sum 3.0, peekable_ref_sum 3.0, skip_while_ref_sum 3.0, skip_ref_sum 3.0, peekable_chain_ref_sum 3.0, for_each_chain_loop 3.0, fuse_chain_ref_sum 3.0, inspect_ref_sum 3.0
- `core::slice`: fill_byte_sized 46, swap_with_slice_4x_usize_3000 6.1, binary_search_l1 5.8, swap_with_slice_usize_3000 5.8, rotate_64_usize_4 5.4, swap_with_slice_4x_usize_30 5.3, binary_search_l2 5.3, swap_with_slice_5x_usize_30 5.3, swap_with_slice_5x_usize_3000 4.8, binary_search_l2_with_dups 4.8, swap_with_slice_usize_30 4.6, binary_search_l1_with_dups 4.5, swap_with_slice_rgb_3000 4.3, swap_with_slice_u8_3000 3.9
- `core::fmt`: write_i128_bin 27, write_i128_oct 21, write_i128_hex 18, write_i128_exp 5.6, write_u128_max 4.5
- `core::array`: map_256byte_8byte_256 23, map_8byte_256byte_256 19, map_8byte_8byte_64 18, map_8byte_8byte_256 18, map_8byte_8byte_8 16
- `core::net::addr_parser`: parse_ipaddr_v4 18, parse_ipaddr_v6_compress 9.2, parse_ipaddr_v6_full 8.8, parse_socketaddr_v4 8.8, parse_ipaddr_v6_v4 8.6, parse_ipv6_compress 8.2, parse_ipv6_full 7.8, parse_ipv6_v4 7.4, parse_socketaddr_v6 6.1, parse_ipv4 6.0, parse_socket_v6 5.9, parse_socket_v4 5.9, parse_socket_v6_scope_id 5.8
- `core::char::methods`: ascii_mix_to_lowercase 14, non_ascii_char_to_lowercase 14, ascii_char_to_uppercase 14, ascii_char_to_lowercase 14, ascii_mix_to_uppercase 14, non_ascii_char_to_uppercase 14, non_latin1_char_to_lowercase 6.2, non_latin1_char_to_uppercase 5.4, to_ascii_lowercase 3.9, to_ascii_uppercase 3.8, to_digit_radix_36 3.0
- `core::pattern`: ends_with_str 12, starts_with_char 12, ends_with_char 12, starts_with_str 12, find_char_short_haystack 3.4, split_char_dense 3.1, find_char_early_return 3.0
- `arc-rc/rc_decrement`: arc-rc/rc_decrement 3.5
