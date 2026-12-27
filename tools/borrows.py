#!/usr/bin/env python3
"""What the borrow checker finds in the real programs of tests/apps.txt and in all crates that they need: rustc accepts all of them, so each find is one too many.
Nothing is run, only compiled. A crate with a find is compiled again without the checker, so that those that need it are looked at, too.

    borrows.py COMPILER [NAME..] [-j N]    all of the list, or some; each in a job of the queue
    borrows.py COMPILER --show             the finds so far, by cause
    --plain                                without the borrow checker: what else the compiler refuses, for example for a new error of the linker

The finds lie in $APPS/borrows/KEY/NAME.json."""

import argparse
import collections
import concurrent.futures
import glob
import json
import os
import re
import shutil
import subprocess
import sys
import time

import apps
import cratetests

SECONDS = 60  # of processor time for a crate with the checker
CHECKED = "-C borrowck=yes"  # it is off by default while it is written anew
WRAPPER = f"""\
#!/bin/bash
unset DERUST_WORLD
case " $* " in *" -vV "*) exec rustc "$@";; esac
# A build script that only asks whether something compiles.
[ -n "$CARGO_CRATE_NAME" ] || exec "$DERUST" "$@"
mkdir -p "$DERUST_TIMES.finds"
kind=""; case " $* " in *" --test "*) kind=" (tests)";; esac
said="$DERUST_TIMES.finds/$$"
echo "$CARGO_PKG_NAME-$CARGO_PKG_VERSION $CARGO_CRATE_NAME$kind" >> "$DERUST_TIMES.all"
(ulimit -S -t {SECONDS}; exec "$DERUST" $HOW "$@") 2> "$said"
code=$?
if [ $code = 0 ]; then cat "$said" >&2; rm "$said"; exit 0; fi
if [ -n "$FIRST_WITH" ]; then cat "$said" >&2; again=$code; else "$DERUST" {apps.UNCHECKED} "$@"; again=$?; fi
{{ echo; printf '%q ' "$DERUST" "$@"; echo; echo "$code $again $CARGO_PKG_NAME-$CARGO_PKG_VERSION $CARGO_CRATE_NAME$kind"; }} >> "$said"
{{ printf '%s\0' "$PWD"; env -0; }} > "$said.env"
exit $again
"""


def folder(key, plain=False):
    return f"{apps.APPS}/borrows/{key}{'-plain' if plain else ''}"


def read_find(path):
    """One crate with a find: what the compiler said first, and where."""
    with open(path, errors="replace") as f:
        *said, command, last = f.read().rstrip("\n").splitlines()
    code, again, crate = last.split(" ", 2)
    first, count = None, 0
    for line in said:
        if line.startswith("{"):
            message = json.loads(line)
            if message.get("level", "").startswith("error") and not message["message"].startswith("aborting"):
                count += 1
                place = next((span for span in message["spans"] if span["is_primary"]), None)
                first = first or [f"{(message.get('code') or {}).get('code') or 'no code'}: {message['message']}", f"{place['file_name']}:{place['line_start']}:{place['column_start']}" if place else "", message.get("rendered") or ""]
        elif line.startswith("error") and not first:
            count, first = 1, [line, "", "\n".join(said[-12:])]
    if not first:
        first = [cratetests.how_it_ended(int(code)) if int(code) != 152 else f"more than {SECONDS} s of processor time", "", "\n".join(said[-12:])]
    kind = "undecided" if re.search("undecided|could not decide", first[0] + first[2]) else "crash" if int(code) > 128 or re.search("internal compiler error|the compiler crashed", first[0]) else "borrow error"
    # What fails without the checker as well is no matter of it.
    return {"crate": crate, "kind": kind if again == "0" else "refused", "error": first[0][:500], "place": re.sub(r".*/registry/src/[^/]*/", "", first[1]), "said": re.sub(r"\x1b\[[0-9;]*m", "", first[2])[:3000], "errors": count, "command": command, **read_surroundings(path)}


def read_surroundings(path):
    """Where the crate was compiled, and what cargo and its build script had set: with that and `command` (and what `--keep` leaves) it can be compiled again."""
    with open(f"{path}.env", errors="replace") as f:
        directory, *pairs = f.read().rstrip("\0").split("\0")
    ours = {name: value for name, _, value in (pair.partition("=") for pair in pairs)}
    return {"directory": directory, "environment": {name: value for name, value in ours.items() if os.environ.get(name) != value and name not in ("_", "SHLVL", "PWD", "OLDPWD") and not name.startswith("DERUST_TIMES")}}


def one(args):
    key = apps.key_of(args.compiler)
    apps.use_images_of(key)
    app = next(app for app in apps.read_list() if app.name == args.one)
    directory = f"{apps.APPS}/work/borrows-{app.name}"
    shutil.rmtree(directory, ignore_errors=True)
    os.makedirs(directory)
    cratetests.unpack(f"{app.name}-{app.version}", f"{directory}/source")
    ours = apps.Built(app, directory, args.compiler, argparse.Namespace(O=False))
    problem = ours.resolve()
    if not problem:
        with open(f"{directory}/wrapper", "w") as f:
            f.write(WRAPPER.replace("$FIRST_WITH", apps.UNCHECKED if args.plain else "").replace("$HOW", apps.UNCHECKED if args.plain else CHECKED))
        started = time.time()
        ours.build()
        finds = [read_find(path) for path in sorted(glob.glob(f"{ours.target}.times.finds/*")) if not path.endswith(".env")]
        with open(f"{ours.target}.times.all") as f:
            crates = sorted(set(f.read().splitlines()))
        apps.write_json(f"{folder(key, args.plain)}/{app.name}.json", {"crates": crates, "finds": finds, "seconds": round(time.time() - started), "missing": [f"{target}: {error[:300]}" for target, error in ours.errors.items()]})
        print(f"{app.name}: {len(crates)} crates, {len(finds)} with a find, {len(ours.errors)} not compiled", flush=True)
    else:
        print(f"{app.name}: not compiled: {problem}", flush=True)
    if not args.keep:
        shutil.rmtree(directory)


def some(args):
    """Programs of the file, one after the other, until the job is old enough."""
    started = time.time()
    while time.time() - started < apps.SHARE_SECONDS and (name := apps.take(args.some)):
        name = name.strip()
        done = subprocess.run([sys.executable, os.path.abspath(__file__), args.compiler, "--one", name, *(["--plain"] if args.plain else []), *(["--keep"] if args.keep else [])], capture_output=True, text=True, errors="replace")
        line = next((line for line in done.stdout.splitlines() if line.startswith(f"{name}: ")), "")
        print(line or f"{name}: not compiled: this script failed: {' / '.join((done.stdout + done.stderr)[-500:].splitlines())}", flush=True)


def run(args):
    args.compiler = apps.held(args.compiler, apps.key_of(args.compiler))
    apps.make_images(args.compiler)
    os.makedirs(folder(apps.key_of(args.compiler), args.plain), exist_ok=True)
    names = [app.name for app in apps.read_list()]
    if set(args.names) - set(names):
        sys.exit(f"borrows.py: not in tests/apps.txt: {' '.join(set(args.names) - set(names))}")
    names = args.names or names
    wanted = [name for name in names if args.names or not os.path.exists(f"{folder(apps.key_of(args.compiler), args.plain)}/{name}.json")]
    print(f"{len(wanted)} of {len(names)} to do", flush=True)
    todo, told, failed = f"{folder(apps.key_of(args.compiler), args.plain)}.todo", {}, []
    with open(todo, "w") as f:
        f.writelines(name + "\n" for name in wanted)

    def job(_):
        """Jobs one after the other, each for some minutes: with one for each program they would mostly stand in line."""
        while os.path.getsize(todo):
            apps.wait_for_room()
            command = [*([apps.BUSY] if os.path.exists(apps.BUSY) else []), sys.executable, os.path.abspath(__file__), args.compiler, "--some", todo, *(["--plain"] if args.plain else []), *(["--keep"] if args.keep else [])]
            process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace", stdin=subprocess.DEVNULL, preexec_fn=apps.end_with_parent if sys.platform == "linux" else None,
                                       env={**{name: value for name, value in os.environ.items() if name != "FIRST"}, "CORES": apps.JOBS, "LATER": os.environ.get("LATER", "1"), "TURN_YIELDS": "1"})
            count, last = 0, collections.deque(maxlen=12)
            for line in process.stdout:
                last.append(line)
                name = line.partition(": ")[0]
                if name in wanted and name not in told:
                    told[name] = line
                    count += 1
                    print(line, end="", flush=True)
            if process.wait() or not count:
                print(f"a job ended with {process.returncode}: {''.join(last)[-600:]}", flush=True)
                if not count:
                    return

    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        list(pool.map(job, range(args.j)))
    failed = [name for name in wanted if ": not compiled: " in told.get(name, ": not compiled: ")]
    show(args)
    if failed:
        sys.exit(f"{len(failed)} of {len(wanted)} programs were NOT looked at: {' '.join(failed)}")


def show(args):
    """Each crate once, with one of the programs that need it."""
    finds, crates, missing = {}, set(), []
    for path in sorted(glob.glob(f"{folder(apps.key_of(args.compiler), args.plain)}/*.json")):
        name = os.path.basename(path)[:-5]
        with open(path) as f:
            result = json.load(f)
        crates.update(result["crates"])
        missing += [f"{name}: {line}" for line in result["missing"]]
        for find in result["finds"]:
            finds.setdefault(find["crate"], {**find, "program": name})
    groups = collections.defaultdict(list)
    for find in finds.values():
        groups[find["kind"], apps.cause(find["error"])].append(find)
    kinds = collections.Counter(find["kind"] for find in finds.values())
    print(f"\n{len(crates)} crates compiled {'without' if args.plain else 'with'} the borrow checker, {len(finds)} with a find: " + ", ".join(f"{count} {kind}" for kind, count in kinds.most_common()))
    for (kind, what), found in sorted(groups.items(), key=lambda x: -len(x[1])):
        print(f"\n{len(found)}: {kind}: {what}")
        for find in found[: None if args.verbose else 8]:
            print(f"      {find['crate']} (of {find['program']}): {find['place']}: {find['error'].splitlines()[0][:200]}" + (f", and {find['errors'] - 1} more" if find["errors"] > 1 else ""))
    if missing:
        print(f"\n{len(missing)} targets were not compiled, with or without the checker:")
        for line in missing[: None if args.verbose else 20]:
            print("      " + " / ".join(line.splitlines())[:200])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("compiler")
    parser.add_argument("names", nargs="*")
    parser.add_argument("-j", type=int, default=3)
    parser.add_argument("-v", dest="verbose", action="store_true")
    parser.add_argument("--show", action="store_true")
    parser.add_argument("--plain", action="store_true")
    parser.add_argument("--keep", action="store_true", help="the folder of what was built stays, $APPS/work/borrows-NAME")
    parser.add_argument("--one", help=argparse.SUPPRESS)
    parser.add_argument("--some", help=argparse.SUPPRESS)
    args = parser.parse_args()
    args.compiler = os.path.abspath(args.compiler)
    one(args) if args.one else some(args) if args.some else show(args) if args.show else run(args)


if __name__ == "__main__":
    main()
