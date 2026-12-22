#!/usr/bin/env python3
"""build.py OUTDIR [runtime] : docs/TECHNIQUES.md, or docs/research/runtime.md, -> OUTDIR/index.html and a copy of the Markdown, and checks that no text
was lost. A line `<!-- figure: NAME -->` becomes the figure of that name (runtime.py)."""
import html, re, sys, os
from html.parser import HTMLParser
R = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
out = sys.argv[1]; os.makedirs(out, exist_ok=True)
runtime = sys.argv[2:] == ["runtime"]
src = open(R + ("/docs/research/runtime.md" if runtime else "/docs/TECHNIQUES.md")).read()
if runtime: import runtime as rt
def inline(t):
    parts = re.split(r"(`[^`]+`)", t); o = []
    for p in parts:
        if len(p) > 1 and p[0] == "`": o.append("<code>" + html.escape(p[1:-1].replace("\\|", "|"), False) + "</code>"); continue
        p = html.escape(p.replace("\\|", "|"), False)
        o.append(p)
    s = "".join(o); keep = []
    s = re.sub(r"<code>.*?</code>", lambda m: keep.append(m[0]) or f"\0{len(keep)-1}\0", s)
    s = re.sub(r"\[([^\]]+)\]\((https?://[^)\s]+)\)", r'<a href="\2">\1</a>', s)
    s = re.sub(r"\*\*(.+?)\*\*", r"<strong>\1</strong>", s)
    s = re.sub(r"(?<![\w*])\*(?![\s*])([^*]+?)\*(?![\w*])", r"<em>\1</em>", s)
    s = re.sub("\0(\\d+)\0", lambda m: keep[int(m[1])], s)
    return s.replace("PGO-PENDING", "<mark>PGO-PENDING</mark>")
def cells(l): return [c.strip() for c in re.split(r"(?<!\\)\|", l.strip()[1:-1])]
L = src.split("\n"); i = 0; H = []; nav = []
def lst(i, ind):
    kind = "ol" if re.match(r"\s*\d+\. ", L[i]) else "ul"; r = [f"<{kind}>"]
    while i < len(L):
        m = re.match(r"(\s*)(?:[-*]|\d+\.) (.*)", L[i])
        if not m or len(m[1]) != ind: break
        txt = m[2]; i += 1; sub = ""
        while i < len(L) and L[i].strip():
            n = re.match(r"(\s*)(?:[-*]|\d+\.) ", L[i])
            if n and len(n[1]) <= ind: break
            if n: s, i = lst(i, len(n[1])); sub += s
            elif len(L[i]) - len(L[i].lstrip()) > ind: txt += " " + L[i].strip(); i += 1
            else: break
        r.append(f"<li>{inline(txt)}{sub}</li>")
    return "".join(r) + f"</{kind}>", i
while i < len(L):
    l = L[i]
    if not l.strip(): i += 1
    elif m := re.fullmatch(r"<!-- figure: (\w+) -->", l): H.append(f"\1{m[1]}\1"); i += 1
    elif l.startswith("```"):
        j = i + 1
        while not L[j].startswith("```"): j += 1
        H.append("<pre tabindex=0><code>" + html.escape("\n".join(L[i+1:j]), False) + "</code></pre>"); i = j + 1
    elif m := re.match(r"(#+) (.*)", l):
        n = len(m[1]); k = re.sub(r"[^a-z0-9]+", "-", m[2].lower()).strip("-")
        if n == 2: nav.append((k, re.sub(r"^\d+\. ", "", m[2])))
        if n > 1: H.append(f'<h{n} id="{k}">{inline(m[2])}</h{n}>')
        i += 1
    elif re.fullmatch(r"-{3,}", l): i += 1
    elif l.startswith("|"):
        head = cells(l); i += 2; r = []
        while i < len(L) and L[i].startswith("|"): r.append(cells(L[i])); i += 1
        num = lambda c: bool(re.match(r"^[~+\-<]?[\d.,]+( ?(%|ms|x))?$", c.replace("**", "")))
        H.append("<div class=scroll><table><thead><tr>" + "".join(f"<th>{inline(c)}</th>" for c in head) + "</tr></thead><tbody>" + "".join("<tr>" + "".join(f"<td{' class=n' if num(c) else ''}>{inline(c)}</td>" for c in x) + "</tr>" for x in r) + "</tbody></table></div>")
    elif re.match(r"\s*(?:[-*]|\d+\.) ", l): s, i = lst(i, len(l) - len(l.lstrip())); H.append(s)
    else:
        p = []
        while i < len(L) and L[i].strip() and not re.match(r"(```|#|\||\s*(?:[-*]|\d+\.) )", L[i]): p.append(L[i].strip()); i += 1
        assert p, l
        H.append(f"<p>{inline(' '.join(p))}</p>")
body = "\n".join(H)
if runtime: src = re.sub(r"(?m)^<!-- figure: \w+ -->$", "", src)
# Every word and number of the source must be in the page, in order.
class T(HTMLParser):
    def __init__(s): super().__init__(); s.t = []
    def handle_data(s, d): s.t.append(d)
t = T(); t.feed(re.sub("\1\\w+\1", "", body)); norm = lambda s: re.findall(r"[A-Za-z0-9]+", s)
a = norm("".join(x if x.strip() else " " for x in [re.sub(r"$", " ", d) for d in t.t]))
plain = re.sub(r"(?m)^```.*$", "", src); plain = re.sub(r"(?m)^\s*\d+\. ", "", plain); plain = re.sub(r"\A# .*", "", plain); plain = re.sub(r"(\[[^\]]+\])\(https?://[^)\s]+\)", r"\1", plain)
assert "".join(a) == "".join(norm(plain)), "text lost in conversion"
if runtime: rt.write(out, body, nav, src); print(len(a), "words checked,", len(nav), "sections"); sys.exit()
bars = [("Lexer", 69, 37), ("Parse, check, build IR", 184, 92), ("Code generation", 59, 33), ("Items and signatures", 12, 7), ("Linking and signing", 7, 3), ("C library", 6, 4)]
fig = "".join(f'<div class=row><span>{n}</span><div class=track><i style="width:{c/92*100:.1f}%"></i></div><b>{c}</b><small>{k}</small></div>' for n, k, c in bars)
pend = "PGO-PENDING" in src.replace("- `PGO-PENDING` marks", "")
page = open(os.path.dirname(os.path.abspath(__file__)) + "/page.html").read()
page = page.replace("{{NAV}}", "".join(f'<a href="#{k}">{html.escape(n)}</a>' for k, n in nav)).replace("{{FIG}}", fig).replace("{{PENDING}}", "<p class=note>Draft in one respect: final profile-guided (PGO) timings are still being measured and are marked in the text.</p>" if pend else "").replace("{{BODY}}", body)
open(out + "/index.html", "w").write(page); open(out + "/techniques.md", "w").write(src)
print(len(page), "bytes,", len(a), "words checked,", len(nav), "sections")
