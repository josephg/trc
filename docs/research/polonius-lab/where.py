"""where.py DIR BODY LOAN..: for loans, their conflicts at which rustc's own value of the loan's region still contains the place, with the code."""
import glob, html, re, sys
d, name, *loans = sys.argv[1:]
facts = f"{d}/facts/{name}/"
rows = lambda f: [[x.strip('"') for x in l.split("\t")] for l in open(facts + f + ".facts").read().splitlines()]
at = lambda s: tuple(map(int, re.match(r"\w+\(bb(\d+)\[(\d+)\]\)", s).groups()))
code, values, block, n = {}, {}, None, 0
dump = [f for f in glob.glob(glob.escape(d) + "/dump/*") if f"{name}.-------.polonius" in f][0]
for line in html.unescape(open(dump).read()).splitlines():
    s = line.strip()
    m = re.match(r"bb(\d+)( \(cleanup\))?: \{", s)
    v = re.match(r"\| '\?(\d+) \| U\d+ \| \{(.*)\}", s)
    if v:
        values[int(v[1])] = v[2]
    elif m:
        block, n = int(m[1]), 0
    elif s == "}":
        block = None
    elif block is not None and s and not s.startswith("//"):
        code[(block, n)] = re.sub(r"\s*// scope.*literal.rs:(\d+).*", r"   line \1", s)
        n += 1


def holds(value, place):
    """Values look like bb18[1..=2], bb23[0]."""
    parts = re.findall(r"bb(\d+)\[(\d+)(?:\.\.=(\d+))?\]", value)
    return any(int(b) == place[0] and int(i) <= place[1] <= int(j or i) for b, i, j in parts)


for region, loan, p in rows("loan_issued_at"):
    if loan[2:] in loans:
        print(f"loan {loan}: {code[at(p)]}; region {region}: {values[int(re.sub('[^0-9]', '', region))][:300]}")
        for q, l in rows("loan_invalidated_at"):
            if l == loan and holds(values[int(re.sub("[^0-9]", "", region))], at(q)):
                print("    conflict", at(q), code.get(at(q)))
