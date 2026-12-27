# What x86-64 processors charge for (27 December 2026)

For whoever changes the generator or the inliner: look here, and at `tools/uops.py`, before removing or reordering anything.

**Sources**, in target/cpu-docs of the main checkout, not in git:
- [Agner] Agner Fog, microarchitecture.pdf, instruction_tables.pdf, optimizing_assembly.pdf: https://www.agner.org/optimize/
- [Intel] Optimization Reference Manual, vol. 1, 248966-051: https://cdrdv2.intel.com/v1/dl/getContent/671488
- [uops] Measured costs of each instruction: https://uops.info/instructions.xml, read by `tools/uops.py PATTERN`
- [Zen 4], [Zen 5] AMD's Software Optimization Guides, 57647 (1.01) and 58455 (1.00, with a table of latencies as .xlsx). From the user: scripts cannot fetch them.
- llvm-mca (on leaf: `llvm-mca-20`) estimates a sequence for any processor from LLVM's own tables. **It does not see the first two costs below**: for a read across two writes it says 2 cycles and we measured 22, for SSE beside AVX 2.0 and 4.5 (27 Dec 2026, Zen 4). Good for choosing between instructions, no judge of a loop.

## SSE beside AVX, and vzeroupper
An instruction in the old form (`psrldq xmm`) leaves bits 128 to 255 of its register as they are. One in the VEX form (`vpsrldq xmm`) sets them to 0. If something is in the high halves ("dirty"), the old form costs:

| Processor | Price of the old form while dirty | Source |
|---|---|---|
| Haswell, Broadwell | the high halves are saved and restored: about 70 cycles for each change | [Agner] 10, [Intel] table 15-3 |
| Skylake | waits for what was in the register, and a blend, for each instruction | [Agner] 11.10, [Intel] 15.3 |
| Ice Lake | as Skylake says [Agner] 12.10; as Haswell says [Intel] table 15-3 | they disagree |
| Zen 1 | nothing | [Agner] 22.11 |
| Zen 3 | about 130 cycles for each change | [Agner] 23.11 |
| Zen 4, Zen 5 | is widened to 256 or 512 bits to merge, and waits for what was in the register | [Zen 4] 2.11.6, [Zen 5] 2.11.6, [Agner] 24.11 |

- **Where AVX is certain, 16 bytes belong in the VEX form too.** 128 and 256 bits of VEX mix for free ([Intel] 15.3). Then nothing has to be tidied up within a loop.
- `vzeroupper` belongs before calls and returns to code that may be SSE, and, as long as we mix, in each round of a loop that does.
- It is cheap: 1 operation on Zen 3 to 5, none that is executed on Intel, 12 operations and 5 cycles on Zen 2 [uops]. `vzeroall` is not: 8 to 18 cycles.
- Ours: taking it out of loops made ripgrep's `-ci` 1.6 times as slow on a Zen 4 (1,016 and 1,590 M cycles), as psrldq, pslldq, por and movups stood beside 32 bytes.
- **On a Zen 3 it is a disaster and not a loss.** ripgrep `-ci "error|warning|panic"` on 200 MB, one thread, x86-64-v3+, million cycles, least of 5 (leaf: least of 3, in several jobs), 27 Dec 2026 (same answers, and the same instructions within 0.1 % on both):

  | | simbox, Zen 3 | leaf, Zen 4 |
  |---|---|---|
  | rustc `-O3` | 141 | 149 |
  | ours, before | 26,558 | 3,904 |
  | ours, SSE beside AVX, `vzeroupper` in the loop | 14,556 | 1,009 |
  | ours, all in the form of AVX | 1,043 | 928 |

  So what is fine on the machine at hand may be 14 times slower on another that v3 is for. **Vector code is measured on both.**

## Reading what was just written
- The read has to lie **within one** write. On Intel it should also begin where that begins ([Intel] rules 41 and 42); on Zen 4 and 5 it need not ([Zen 4] 2.12: "as long as it is fully contained"). Two writes of 16 and a read of 32 do not do.
- If not, about 10 cycles more on Zen 3, 11 on Zen 4, 12 on Zen 5, on top of 9 for vectors that are forwarded.
- Zen 4 and 5 look at bits 0 to 11 of the address: several writes on their way that are a multiple of 4,096 bytes apart disturb this ([Zen 4] 2.12). [Agner] 24.16 found 1,024. Large frames may meet it; not looked into.
- Ours: `_mm256_set1_epi8` in two halves, and a table of 256 bytes copied 16 at a time, were most of the time of `-ci`.

## What limits a loop
- Zen 4 takes in 6 operations per cycle from its cache of decoded ones (6,912), else 4 instructions or 16 bytes of code per cycle ([Agner] 24.2 to 24.5, 24.21). So long encodings cost only outside of that cache.
- Moves between registers take no time to execute on Zen 4, but use one of the 6 places ([Agner] 24.13). Leaving them out saved 22 % of the instructions of a search and far fewer of its cycles.
- Up to 8 entries of the retire queue are done with per cycle, each for one or two operations, in order; Zen 4 holds 320 of them, Zen 5 448, half with two threads ([Zen 4], [Zen 5] 2.10.3). So what is taken in per cycle is the limit, 6 on Zen 4 and 8 on Zen 5, not retirement. As it is in order, a sampling profiler charges a stall to the instruction that waits, or to the one behind it.
- An address of base, index **and** offset, or with a scaled index, takes 1 cycle more to load than base and offset, of whatever size ([Zen 4] 2.12).
- Data is written in blocks of 32 bytes: a write that crosses such a border takes two cycles ([Zen 4] 2.6). **Our frames are aligned to 16**, so a vector of 32 bytes on the stack may cross one; how often, and what it costs us, is not measured.

## Single instructions
Operations, cycles between two that are independent, longest latency [uops]:

| | Haswell | Skylake | Zen 2 | Zen 3 | Zen 4 |
|---|---|---|---|---|---|
| `popcnt r32` | 1, 1, 3 | 1, 1, 3 | 1, 0.33, 1 | 1, 0.25, 1 | 1, 0.25, 1 |
| `tzcnt r32` | 1, 1, 3 | 1, 1, 3 | 2, 0.5, 2 | 2, 0.5, 2 | 1, 0.25, 1 |
| `bsf r32` | 1, 1, 3 | 1, 1, 3 | **6, 3, 3** | **6, 3, 3** | 1, 0.25, 1 |
| `movd xmm, r32` | 1, 1, 1 | 1, 1, 3 | 1, 1, 5 | 1, 1, 5 | 2, 1.15, 6 |
| `vpmovmskb r32, ymm` | 1, 1, 3 | 1, 1, 4 | 1, 1, 7 | 1, 1, 7 | 1, 1, 7 |
| `vpsrlw ymm, ymm, xmm` | 2, 1, 4 | 2, 1, 4 | 1, 1, 1 | 1, 0.5, 1 | 1, 0.5, 2 |
| `vpsrlw ymm, ymm, imm` | 1, 1, 1 | 1, 0.5, 1 | 1, 1, 1 | 1, 0.5, 1 | 1, 0.5, 1 |
| `vpbroadcastb ymm, xmm` | 1, 1, 3 | 1, 1, 3 | 2, 1, 4 | 1, 1, 1 | 1, 0.5, 1 |
| `vpalignr ymm` | 1, 1, 1 | 1, 1, 1 | 1, 0.5, 1 | 1, 0.5, 1 | 1, 0.5, 2 |

## What follows for us
1. VEX forms for 16 bytes where AVX is certain. Most important on Haswell and Zen 3, which v3+ is for: there each change of form costs about 100 cycles.
2. A shift by a constant in its form with a number: ours goes through memory, `movd` and `xmm`.
3. `_mm256_alignr_epi8` as `vpalignr`, one instruction and not seven per half.
4. `tzcnt` in place of `bsf` where BMI1 is there matters most on Zen 2 and 3; `features::isa` does that already.
5. Vectors of 32 bytes in the frame at multiples of 32.
6. A test that looks through finished code for the first two costs, as no tool does.
