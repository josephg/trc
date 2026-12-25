"""ui_facts.py UI OUT DIR.. : facts, dump and the lines of rustc's errors about loans (-Zpolonius=off and next) for the tests in UI/DIR."""
import concurrent.futures, os, sys
import ui_facts_lib as facts


def main():
    ui, out, *dirs = sys.argv[1:]
    files = [os.path.join(top, f) for d in dirs for top, _, names in os.walk(f"{ui}/{d}") for f in sorted(names) if f.endswith(".rs") and "auxiliary" not in top]
    place = lambda path: f"{out}/" + os.path.relpath(path, ui).replace("/", "__")[:-3]
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        rows = list(pool.map(lambda p: facts.one(p, place(p)), files))
    print(len(files), "files; with errors about loans:", sum(bool(r[0]) for r in rows), "NLL,", sum(bool(r[1]) for r in rows), "Polonius")


main()
