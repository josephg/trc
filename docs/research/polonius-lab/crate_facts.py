"""crate_facts.py TOP OUT CRATE.. : facts and dumps of rustc for packed crates (see ../borrowck-proto/pack.py), each in OUT/CRATE/{facts,dump}."""
import concurrent.futures, json, os, subprocess, sys

FLAGS = ["-Zpolonius=next", "-Znll-facts", "-Zdump-mir=polonius"]


def one(top, out, job):
    source = f"{top}/src/{job['crate']}"
    to = f"{out}/{job['crate']}"
    os.makedirs(to, exist_ok=True)
    env = {**os.environ, **job["env"], "CARGO_MANIFEST_DIR": source, "RUSTC_BOOTSTRAP": "1", "RUSTUP_AUTO_INSTALL": "0"}
    where = [f"-Znll-facts-dir={to}/facts", f"-Zdump-mir-dir={to}/dump"]
    cmd = ["rustc", *job["options"], "--cap-lints=allow", "--emit=metadata", *FLAGS, *where, f"{source}/{job['root']}", "-o", f"{to}/x.rmeta"]
    run = subprocess.run(cmd, capture_output=True, text=True, env=env, cwd=out, timeout=600)
    return job["crate"], run.returncode, run.stderr[-200:] if run.returncode else ""


def main():
    top, out, *names = sys.argv[1:]
    jobs = [j for j in json.load(open(f"{top}/jobs.json")) if j["crate"].rsplit("-", 1)[0] in names]
    with concurrent.futures.ThreadPoolExecutor(6) as pool:
        for row in pool.map(lambda j: one(top, out, j), jobs):
            print(*row)


main()
