"""The page of docs/research/runtime.md: figures and frame; build.py does the text. Numbers: the tables of that document."""
import html, os, re, math
# cycles against rustc -O2: program, what it stands for, now, prototype (limit 40)
PROGRAMS = [("iter", "chains of iterators", 22.92, 4.37), ("trace", "ray tracer", 8.47, 1.39), ("modular", "generic arithmetic", 7.44, 1.39), ("particles", "step of a game", 5.95, 1.10), ("grid", "game of life", 5.02, 3.57),
    ("sha", "SHA-256", 4.86, 3.60), ("matmul", "matrices", 4.33, 1.51), ("parse", "expressions", 3.96, 2.11), ("hash", "hash table", 2.44, 1.44), ("recurse", "calls", 2.43, 1.94), ("nbody", "n-body", 2.25, 1.01), ("vm", "interpreter", 2.10, 1.32),
    ("sieve", "integer loops", 1.89, 1.90), ("sort", "sorting", 1.47, 1.14), ("list", "trees and lists", 1.06, 0.92)]
STEPS = [("Now", 3.09), ("Splitting structs only", 2.84), ("Inlining only", 2.29), ("Both", 1.62), ("Both, and four small ones", 1.43)]
LADDER = [("No passes", 3.21), ("Splitting structs", 2.96), ("Inlining", 1.92), ("Both, and simple duplicates", 1.18), ("Known tests", 1.17), ("Simpler instructions", 1.08), ("Duplicates across blocks", 1.07), ("Work out of loops", 1.06)]
def bars(rows, title, note, mark=()):
    top = max(v for _, v in rows)
    r = "".join(f'<div class="bar{" key" if n in mark else ""}"><span>{html.escape(n)}</span><div class=track><i style="width:{v / top * 100:.1f}%"></i><u style="left:{100 / top:.1f}%"></u></div><b>{v:.2f}</b></div>' for n, v in rows)
    return f"<figure><figcaption>{title}</figcaption>{r}<p class=note>{note}</p></figure>"
def dots():
    lo, hi = math.log(0.8), math.log(26)
    x = lambda v: (math.log(v) - lo) / (hi - lo) * 100
    ticks = [1, 1.5, 2, 3, 5, 10, 20]
    grid = "".join(f'<s class="{"one" if t == 1 else ""}" style="left:{x(t):.1f}%"></s>' for t in ticks)
    r = ""
    for n, what, a, b in PROGRAMS:
        l, w = min(x(a), x(b)), abs(x(a) - x(b))
        r += (f'<div class=dot title="{n}: {a:.2f} now, {b:.2f} with the prototype"><span><b>{n}</b> {what}</span><div class=lane>{grid}<em style="left:{l:.1f}%;width:{w:.1f}%"></em>'
              f'<i class=now style="left:{x(a):.1f}%"></i><i class=then style="left:{x(b):.1f}%"></i></div><small>{a:.1f} to {b:.1f}</small></div>')
    axis = "".join(f'<span style="left:{x(t):.1f}%">{t}x</span>' for t in ticks)
    return (f'<figure><figcaption>Time of each program, where rustc at opt-level=2 is 1x</figcaption><p class=keys><span><i class=now></i>Now</span><span><i class=then></i>With the prototype</span></p>{r}'
            f'<div class="dot axis"><span></span><div class=lane>{axis}</div><small></small></div><p class=note>Measured: cycles on x86-64, medians of 3 rounds. The scale is logarithmic. We check for overflow here and rustc does not.</p></figure>')
FIG = {"programs": dots(),
    "steps": bars(STEPS, "Two passes do most of it, and only together", "Measured: geometric mean of 15 programs, cycles on x86-64. The line is rustc at opt-level=2 with the same overflow checks. Shorter is better.", ("Both", "Both, and four small ones")),
    "ladder": bars(LADDER, "In LLVM too, inlining and splitting structs close most of the gap", "Measured: passes added one after another, geometric mean of 15 programs. The line is all of opt-level=2.", ("Both, and simple duplicates",))}
def write(out, body, nav, src):
    body = re.sub("\1(\\w+)\1", lambda m: FIG[m[1]], body)
    body = re.sub(r"\[(M|D|P|G)(\]|: )", lambda m: m[0], body)
    # The two tables of optimisations are read as cards on a narrow screen.
    body = body.replace("<table><thead><tr><th></th><th>What it does", '<table class="wide stack"><thead><tr><th>Optimisation</th><th>What it does')
    page = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "runtime.html")).read()
    short = {"The short answer": "Answer", "What to build, in order": "What to build", "What the steps bring together": "Steps", "How much to inline": "Inlining and compile time", "Always on, or a flag?": "Always on or a flag", "The measurements": "Measurements", "What others report": "Others", "Method and limits": "Method and limits"}
    page = page.replace("{{NAV}}", "".join(f'<a href="#{k}">{html.escape(short.get(n, n))}</a>' for k, n in nav)).replace("{{BODY}}", body)
    open(out + "/index.html", "w").write(page); open(out + "/runtime.md", "w").write(src); print(len(page), "bytes")
