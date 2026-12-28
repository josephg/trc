#!/usr/bin/env python3
"""tests/steady.py COMPILER [-j N] [--times N] : what a compile gives does not depend on which thread came first.

Each case here once did, in a few builds of a hundred, on a busy machine. So each is built many times by the engine, and many builds go on at once.
"""
import argparse
import concurrent.futures
import os
import sys
import tempfile

sys.path.append(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../tools"))
import samebytes  # noqa: E402

os.environ.setdefault("DERUST_STRICT", "1")  # a crash that is caught is a crash
CASES = [
    # Each crate has its own copy of an impl for an opaque type, and saw that of another: "multiple impls satisfy".
    (samebytes.case_of_crates, ("tests/crates/55_opaque_impls.rs", ["-g"], True)),
    # The help below this error listed the copies, too.
    (samebytes.case_of_crates, ("tests/crates_err/101_opaque_impl_is_not_for_what_is_behind.rs", ["-g"], True)),
]
if sys.platform == "linux":
    # A static that the assembly of a crate defines was in a program that does not use it, if that crate had been read by then.
    CASES.append((samebytes.one_project, ("tests/run_linux/asm_static.rs", True)))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("-j", type=int, default=int(os.environ.get("CORES", 4)))
    parser.add_argument("--times", type=int, default=300)
    args = parser.parse_args()
    compiler = os.path.abspath(args.compiler)
    with tempfile.TemporaryDirectory(prefix="steady") as base, concurrent.futures.ProcessPoolExecutor(args.j) as pool:
        os.environ["DERUST_CACHE"] = f"{base}/std"
        samebytes.make_images(compiler, f"{base}/std", [samebytes.HOST])
        jobs = [(((compiler, compiler), base), "steady", *case) for case in CASES for _ in range(args.times)]
        failed = {}
        for job, (*_, wrong) in zip(jobs, pool.map(samebytes.compare, jobs, chunksize=2)):
            if wrong:
                failed.setdefault(job[3][0], []).append(wrong[0])
    for name, wrong in failed.items():
        print(f"FAIL {name}: another result in {len(wrong)} of {args.times}: {wrong[0]}")
    print(f"steady: {len(CASES)} cases, built {2 * args.times} times each, {len(failed)} not always the same")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
