#!/usr/bin/env python3
"""Does tools/together.py end at once if one of its commands fails, and does nothing go on then?"""
import os
import sys
import tempfile
import time

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "../tools"))
import together

LONG = "(trap '' TERM; echo $BASHPID > {0}/child; sleep 60 & echo $! > {0}/grandchild; wait) & wait"


def number(folder, name):
    with open(os.path.join(folder, name)) as f:
        return int(f.read())


def main():
    with tempfile.TemporaryDirectory() as folder:
        def command(name, text):
            return together.Command(name, ["bash", "-c", text], os.path.join(folder, name + ".txt"))

        started = time.time()
        commands = [command("long", LONG.format(folder)), command("good", "true"), command("bad", "sleep 1; echo why; exit 3")]
        failed = together.run(commands)
        assert failed is commands[2] and failed.output() == "why\n", failed
        assert time.time() - started < 15, "it has waited for the others"
        for name in ("child", "grandchild"):
            assert not together.is_alive(number(folder, name)), f"the {name} goes on"
        assert together.run([command("a", "true"), command("b", "sleep 0.3")]) is None
    print("together: ok")


if __name__ == "__main__":
    main()
