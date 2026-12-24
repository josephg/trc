# The same program, 35 % slower: how the place of 31 bytes cost a millisecond

24 December 2026. Machine: AMD Ryzen 7 5800X (Zen 3), 8 cores, Linux. Tools: `tools/layouts.py`; raw experiments are described where they are used.

## What was seen
We linked the same compiler twice. The machine code of every function was the same, only the order of the functions in the file differed (the linker can
shuffle them, with a number as the seed). Compiling the same 114,000 lines with 8 threads, one step of the work, `collect`, took 4.25 ms in one build and
5.54 ms in the other. Both ran the same number of instructions. With other source files there was no difference.

So the time depended on *where* code was, not on what it did. Any change to the compiler moves its functions, so any change could have cost or brought this,
for no reason one could see.

## The suspects
| Suspect | Test | Result |
|---|---|---|
| The two builds do different work | count instructions | refuted: 127.4 million in both |
| Only noise | 25 runs of each build, taken in turns | refuted: it comes back each time |
| All threads get slower | split the time by thread | refuted: the extra time is all on the one thread that runs `collect` |
| The operating system: more page faults, more time in the kernel | count both | refuted: about 5,300 page faults in both up to the end of `collect`; 47.5 and 48.1 million cycles in the kernel, equal within the error |
| Less data on its way from the other cores at the same time | the loop alone, over data that another core has just written | refuted: no difference to data that is near |
| The place of one loop | move only that loop | **confirmed** |

A *page fault*: memory that a program asks for exists only on paper until it is first touched. Then the kernel steps in and provides 4,096 bytes of it.

One wrong turn is worth telling. A profile showed two million cycles more in the kernel in the slow build. They were not spent there: the profiler interrupts
the program every so many cycles, and an interrupt that is due just before the program enters the kernel is only served inside. The kernel got the blame
for what the program had used up. Counting kernel cycles directly showed no difference.

## The loop
The profile pointed at a single loop of seven instructions, 31 bytes. It looked at each token of the source in turn: is this the word `macro_rules`?

    again:  count up
            next token
            one less to go; none left?  -> leave the loop
            load the address of the tokens
            is this token `macro_rules`?
            if not  -> again

## The experiment
We took the finished files of the fast and the slow build and copied these 31 bytes to another place in each, into a function that is never used here, with a
jump from the old place to the new one. Nothing else was changed or moved. Then we tried many places. A program's code is read in blocks of 64 bytes, called
*lines*, so what we varied is how far behind the start of a line the loop begins.

Million cycles up to the end of `collect`, least of 25 runs, instructions equal everywhere:

| Where the loop is | in the fast build | in the slow build |
|---|---|---|
| untouched | 64.0 | 68.9 |
| within one line | 64.4 | **64.0** |
| across two lines | **69.5** | 68.8 |
| within one line, but its exit leads into another megabyte | 69.4 | 69.1 |
| both | 74.3 | 73.8 |

The slow build became fast and the fast one slow, by moving 31 bytes. There are even two separate effects, and they add up.

The same loop by itself, outside of the compiler, placed at each of the 64 positions (time per step, in ticks of a clock that runs a little slower than the
core, so that 0.85 is one cycle and 1.66 is two):

    begins at byte   0        8        16       24       32 33|34       40       48       56     63
    time per step    0.85 ............................... 0.85|1.66 ............................ 1.66
                     the 31 bytes fit into one line           |they do not

31 bytes that begin at byte 33 end exactly at the end of the line, at byte 64. From byte 34 on they do not fit any more, and just there the time doubles.
If the other hardware thread of the same core is busy too, the numbers are 1.66 and 3.84. A newer CPU of the same maker (Ryzen 9 7950X, Zen 4) has the step
at the same byte. That machine was busy at the time, so we only took the place of the step from it, not the size.

## The two rules
Both are in AMD's [Software Optimization Guide for Family 19h, no. 56665](https://kib.kiev.ua/x86docs/AMD/Optimization/56665_3.00_Software%20Optimization%20Guide%20for%20AMD%20EPYC%E2%84%A2%207003%20Processors.pdf), chapter 2.8:

1. **One line per cycle.** "the processor can read an aligned 64-byte fetch block every cycle": a loop that lies across two lines needs two reads per turn, and
   so two cycles, even if the rest of the core would be done in one.
2. **Far jumps need a note of their own.** The CPU keeps a table of where jumps lead, to know in time what to read next. Two jumps in the same line can share an entry,
   but "branches whose target crosses a one-megabyte aligned boundary are unable to share BTB entries with other branches": then a turn needs two entries, and
   one more cycle.

That these rules are what happened is our reading of the guide. What is measured is that the time changes exactly where they say, in both directions.

## Why it was a whole millisecond
One cycle is a quarter of a nanosecond. The file has 782,556 tokens, which makes less than a fifth of a millisecond, not a whole one. The rest was a mistake of ours.

With 8 threads the source is cut into chunks, and each thread writes the tokens of its chunks. How many there will be is not known before, so each chunk
gets room for the worst case. In front of the unused rest there is a sign, `GAP`, that says how far it is to the next chunk. The loop did not look at the signs. It
walked through the unused room as well:

    |tokens|GAP ... unused ............|tokens|GAP ... unused ............|tokens|
            '--- jump over this --------^      what the loop did: read all of it

That made 4.5 million more steps, all on one thread while the others waited, and as nobody had touched that memory before, 2,777 page faults. It had
always cost several times what it should; the place of the loop only decided whether each needless step took one, two or three cycles. That also explains
why the difference was small with one thread (0.13 ms), where there are no chunks, and why other programs did not have it at all: the loop only ran if the word
`macro_rules` stands within brackets somewhere, and in those it does not.

## What we changed
- **The loop is gone.** The lexer, which sees each word anyway, notes where `macro_rules` stands; it is rare. The other scans of the same kind jump over the
  gaps. A build with assertions compares the notes with a full search.
- **An alarm**: `tools/layouts.py phases OUT FILE` takes one compiler in 8 orders and says which steps differ by more than 5 % between the best and the worst order.
- **A repaired tool.** `tools/layouts.py` was meant to compare two compilers over 8 orders, so that luck averages out. It did not: in builds with a profile
  the linker sorts the often used functions by its own rule and shuffles only the others, so all 8 orders had the hot code at the same place. The rule is
  now off for these builds, and the tool refuses to go on if the functions did not move.

The same 114,000 lines, 8 threads, 8 orders each:

| | before: best to worst order | after |
|---|---|---|
| `collect` | 4.32 to 5.22 ms | 1.30 to 1.36 ms |
| the whole compilation | 45.5 to 48.0 ms | 42.3 to 43.7 ms |
| page faults (one run) | 12,517 | 9,515 |

The best cure was not a better place for the loop but not to need it. We listed who else touches memory first and found no other step that reads unused room, in
three generated programs, the largest of a million lines.

## Can it happen again?
Yes, but it needs two things at once. Functions begin at multiples of 16 bytes, so this loop had four possible positions within a line, and two of them are slow:
**each new build drew badly half of the time.** That is nothing special: of the 18,937 loops of up to 64 bytes in the compiler, 45 % lie within
one line and the rest do not, in every build. Normally one does not notice, as thousands of loops share the work and good and bad luck cancel out. It shows
when a single tiny loop has a step to itself, and then the loop is what should be looked at.
The other rule, the megabyte, touches one loop in 200.

What about the code that our compiler makes? With `-O` we tried functions at multiples of 32 and loops at multiples of 16 and 32 (21 programs, 8 layouts each):
no gain that could be told from chance (0.97 to 1.02) for 3 % more code, so they stayed where they were.

That was the wrong question: a multiple of 32 does not keep a loop of 40 bytes within its line, and most fns have no small loop. Since 25 Dec 2026 `place` asks the
right one (`core/src/nudge.rs`). Once the code of a fn is made, the lengths of its innermost loops are known, and with them the bytes of a line at which the fn may
begin so that none of up to 64 bytes crosses a line and longer ones begin at a multiple of 32. The linker takes the next such byte. Only a fn whose loops want
different places gets `nop`s in front of one. Ryzen 7 5800X, 4 layouts of each, `place` against none:

| | time | worst layout to the best: median | a tenth is over | over 1.2 |
|---|---|---|---|---|
| iterators, slices and arrays of core (113) | 0.96 | 1.048 -> 1.007 | 1.36 -> 1.16 | 19 -> 6 |
| all small benchmarks (233) | 0.98 | 1.041 -> 1.016 | 1.20 -> 1.14 | 21 -> 9 |
| the programs of bench/runtime (21) | 0.99 | 1.043 -> 1.020 | 1.11 -> 1.08 | 0 -> 0 |

On the Mac (arm64) it is less: 0.99, 0.99 and 1.00, and a tenth is over 1.05 instead of 1.11. Heads of longer loops bring nothing there, so they are left alone. The code of programs, library included, grows by 2.0 % (the 21 programs, x86-64); compiling with `-O` takes up to 0.4 % more instructions, without it 0.1 %.
