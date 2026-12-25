"""off.py TOP CRATES OUT: compiles the packed crates with -Zpolonius=off, and compares the values of all regions with those of the run with `next` in CRATES."""
import glob, html, json, os, re, subprocess, sys

VALUE = re.compile(r"^\| '\?(\d+) \| U\d+ \| (\{.*\})")


def values(path):
    with open(path) as lines:
        return {int(m[1]): hash(m[2]) for m in (VALUE.match(html.unescape(l)) for l in lines if l.startswith("| ")) if m}


def compile_crate(top, out, job):
    source = f"{top}/src/{job['crate']}"
    to = f"{out}/{job['crate']}"
    os.makedirs(to, exist_ok=True)
    env = {**os.environ, **job["env"], "CARGO_MANIFEST_DIR": source, "RUSTC_BOOTSTRAP": "1", "RUSTUP_AUTO_INSTALL": "0"}
    flags = ["-Zpolonius=off", "-Zdump-mir=nll", f"-Zdump-mir-dir={to}/dump"]
    cmd = ["rustc", *job["options"], "--cap-lints=allow", "--emit=metadata", *flags, f"{source}/{job['root']}", "-o", f"{to}/x.rmeta"]
    return subprocess.run(cmd, capture_output=True, text=True, env=env, cwd=out, timeout=600).returncode


def bodies(folder, kind):
    found = {}
    for f in glob.glob(f"{glob.escape(folder)}/dump/*.-------.{kind}.0.*"):
        if f.endswith((".mir", ".html")):
            found[os.path.basename(f).split(".-------.")[0]] = f
    return found


def compare(next_folder, off_folder):
    """Bodies in both, their regions, and how many of these have another value."""
    new, old = bodies(next_folder, "polonius"), bodies(off_folder, "nll")
    both = new.keys() & old.keys()
    regions = differ = 0
    for b in both:
        x, y = values(new[b]), values(old[b])
        regions += len(x)
        differ += sum(x.get(r) != y.get(r) for r in x.keys() | y.keys())
    return len(both), regions, differ


def main():
    top, crates, out = map(os.path.abspath, sys.argv[1:])
    total = [0, 0, 0, 0, 0]
    for job in json.load(open(f"{top}/jobs.json")):
        name = job["crate"]
        if not os.path.isdir(f"{crates}/{name}"):
            continue
        code = compile_crate(top, out, job)
        both, regions, differ = compare(f"{crates}/{name}", f"{out}/{name}")
        for i, n in enumerate([1, code != 0, both, regions, differ]):
            total[i] += n
        print(name, "exit", code, "bodies in both", both, "regions", regions, "differ", differ)
    print("crates {}, failed {}, bodies compared {}, regions {}, differ {}".format(*total))


if __name__ == "__main__":
    main()
