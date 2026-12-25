"""Facts, dump and the lines of rustc's errors about loans, with -Zpolonius=off and next, for one file."""
import json, os, re, subprocess

LOANS = {"E0499", "E0502", "E0505", "E0506", "E0503", "E0597", "E0716", "E0713", "E0515", "E0510", "E0524", "E0500", "E0501", "E0373", "E0626"}
HEADER = re.compile(r"//@ ?(?:\[\w+\])? ?edition: ?(\d+)")


def rustc(path, out, flags):
    """Lines of the errors about loans, and the codes of others."""
    edition = HEADER.search(open(path, errors="replace").read())
    cmd = ["rustc", path, "--emit=metadata", "--crate-type=lib", "--cap-lints=allow", "--error-format=json", f"--edition={edition.group(1) if edition else 2015}", *flags]
    env = {**os.environ, "RUSTC_BOOTSTRAP": "1", "RUSTUP_AUTO_INSTALL": "0"}
    run = subprocess.run(cmd, capture_output=True, text=True, timeout=600, cwd=out, env=env)
    lines, others = [], []
    for text in run.stderr.splitlines():
        if not text.startswith("{"):
            continue
        said = json.loads(text)
        if said["level"] != "error" or not said["code"]:
            continue
        if said["code"]["code"] in LOANS:
            lines += [s["line_start"] for s in said["spans"] if s["is_primary"]][:1]
        else:
            others.append(said["code"]["code"])
    return lines, others


def one(path, to):
    """Facts, dump and errors of the file `path` in the directory `to`; the lines of errors with NLL and with Polonius, and other errors."""
    os.makedirs(to, exist_ok=True)
    old, _ = rustc(path, to, ["-Zpolonius=off", "-o", f"{to}/a"])
    new, others = rustc(path, to, ["-Zpolonius=next", "-Znll-facts", f"-Znll-facts-dir={to}/facts", "-Zdump-mir=polonius", f"-Zdump-mir-dir={to}/dump", "-o", f"{to}/b"])
    with open(f"{to}/errors", "w") as f:
        f.writelines(f"off {n}\n" for n in old)
        f.writelines(f"next {n}\n" for n in new)
    return old, new, others
