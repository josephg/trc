# How agents work here

The rules that hold for every agent; a task says only what is special about it.

**Handing over.** Commit, merge `main` if it has moved, then start this ONCE in the background as the last thing you do:

    python3 /Users/seph/src/derust/tools/ready.py check NAME "TEXT OF THE MERGE"

It runs quick.py and rustc's tests/ui, and puts the commit on the list for the next batch. What is not on that list is a
draft and gets into no batch, so nobody has to ask. NAME stays the same for your line of work. Your report then needs
only what the list does not say: what was won, what you left out, what you are unsure of. Do not announce a branch
before it is on the list, unless it mends silent wrong code.

**Waiting.** Never look again and again whether something is done. Start a long job once with `run_in_background` and end
your turn; its end wakes you. Put what belongs together into one job: each end of a job costs a turn.

**Tests.** Every bug that rustc's tests do not catch gets a small test of our own that fails without the fix, also if a
fuzzer found it. Slow compilation gets a test with a limit. All test tools set `DERUST_STRICT`: a crash of the compiler then ends it
with code 70, also one that it would catch and hide. Set it to 1 when you start the compiler by hand for a test.

**Order.** Silent wrong code first, then valid programs that are rejected or crash, then wrong programs that are accepted.

**Machines.** `leaf` for tests and fuzzers, `simbox` for timings; there everything goes through `busy` or `quiet`
(tools/host.sh). On the Mac heavy commands go through the slot, with `ulimit -t 20` for test programs.
Compile time is measured with the borrow checker on. rustc decides what is right, in the version that `tools/rustversion.py` prints; call it as `rustc +VERSION`,
as the default of a machine may be another. A new version: `tools/newrust.py VERSION`.

**Scripts.** Python, small functions, normal formatting. No `rm -rf` on a path from a variable that may be empty.
Old builds on the Mac are removed after 12 hours (tools/macspace.py): keep nothing below a cargo target folder.
