#!/usr/bin/env python3
"""How much processor time one compilation takes when many run at once, with more threads than cores: the tests of the library of boa_engine, 5 s of work.

    CORES=8 busy python3 tools/crowd.py COMPILER [COMPILER..] [--at-once 1,4,24] [--rounds 2]

Each compiler first builds all that boa_engine needs, once, in a folder of its own ($APPS/crowd/KEY). With several compilers they take turns, so that what else runs on the machine meets all of them.
It fails if a compilation does."""

import argparse
import concurrent.futures
import os
import shutil
import statistics
import subprocess
import sys
import time

import apps
import cratetests
import oneprocess

NAME = "boa_engine"


class Subject:
    """A compiler with what it has built, and the call that is measured."""

    def __init__(self, compiler):
        self.compiler, self.key = os.path.abspath(compiler), apps.key_of(compiler)
        apps.make_images(self.compiler)
        directory = f"{apps.APPS}/crowd/{self.key}"
        app = next(app for app in apps.read_list() if app.name == NAME)
        project = apps.Built(app, directory, self.compiler, argparse.Namespace(O=False)) if os.path.exists(f"{directory}/done") else self.build(app, directory)
        self.directory, self.outer = directory, project.outside()
        self.call = max((call for call in oneprocess.read_calls(f"{directory}/calls", self.outer) if not call.runs and call.name == NAME and "--test" in call.words), key=lambda call: len(call.words))

    def build(self, app, directory):
        shutil.rmtree(directory, ignore_errors=True)
        os.makedirs(directory)
        cratetests.unpack(f"{app.name}-{app.version}", f"{directory}/source")
        project = apps.Built(app, directory, self.compiler, argparse.Namespace(O=False))
        project.flags = project.noted = apps.UNCHECKED
        project.calls = f"{directory}/calls"
        problem = project.resolve()
        _, errors = project.build()
        if problem or errors or not project.built:
            sys.exit(f"crowd.py: {self.compiler} does not build {NAME}: {problem or errors or project.said[-2000:]}")
        with open(f"{directory}/done", "w"):
            pass
        return project

    def compile(self, i):
        """(wall, user, system, switches) of one."""
        out = f"{self.directory}/tmp/{i}"
        os.makedirs(out, exist_ok=True)
        words = [out if before == "--out-dir" else word for before, word in zip([""] + self.call.words, self.call.words)]
        started = time.time()
        with open(f"{out}/said", "w+") as said:
            process = subprocess.Popen([self.compiler, *words, *apps.UNCHECKED.split()], cwd=self.call.directory, env={**self.outer, **self.call.environment}, stdout=said, stderr=said, stdin=subprocess.DEVNULL)
            _, status, used = os.wait4(process.pid, 0)
            process.returncode = os.waitstatus_to_exitcode(status)
            if process.returncode != 0:
                said.seek(0)
                raise RuntimeError(f"crowd.py: a compilation with {self.compiler} ended with {process.returncode}:\n{said.read()[-2000:]}")
        return time.time() - started, used.ru_utime, used.ru_stime, used.ru_nvcsw + used.ru_nivcsw


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compilers", nargs="+")
    parser.add_argument("--at-once", default="1,4,24")
    parser.add_argument("--rounds", type=int, default=2)
    args = parser.parse_args()
    subjects = [Subject(compiler) for compiler in args.compilers]
    print(f"{'compiler':14}{'at once':>8}{'compiled':>9}   middle: {'wall':>6}{'user':>7}{'system':>8}{'switches':>10}   most: {'user':>6}{'system':>8}   load")
    for many in map(int, args.at_once.split(",")):
        found = {subject.key: [] for subject in subjects}
        for _ in range(args.rounds):
            for subject in subjects:
                with concurrent.futures.ThreadPoolExecutor(many) as pool:
                    found[subject.key] += pool.map(subject.compile, range(max(4, many)))
        for subject in subjects:
            wall, user, system, switches = zip(*found[subject.key])
            middle = statistics.median
            print(f"{subject.key:14}{many:8}{len(wall):9}   {'':8}{middle(wall):6.1f}{middle(user):7.1f}{middle(system):8.1f}{middle(switches):10.0f}   {'':6}{max(user):6.1f}{max(system):8.1f}   {os.getloadavg()[0]:.0f}", flush=True)
    for subject in subjects:
        print(f"{subject.key}: {subject.compiler}")


if __name__ == "__main__":
    main()
