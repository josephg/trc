# One program, three languages: structs, calls, loops, ifs, arrays, integer arithmetic. Same functions, same names.
import random,sys
N=int(sys.argv[1]); out=sys.argv[2]; r=random.Random(5)
M=['use crate_none;'][:0]; G=['package main','']; C=['#include <stdint.h>','']
ns=max(1,N//10)
for s in range(ns):
    M.append(f"struct S{s} {{ a: i64, b: i64, c: i32, d: u32 }}"); G.append(f"type S{s} struct {{ a int64; b int64; c int32; d uint32 }}"); C.append(f"typedef struct {{ int64_t a; int64_t b; int32_t c; uint32_t d; }} S{s};")
for i in range(N):
    s=r.randrange(ns); m=[];g=[];c=[]
    m.append(f"fn work_{i}(p: &mut S{s}, x: i64, n: i64) -> i64 {{"); g.append(f"func work_{i}(p *S{s}, x int64, n int64) int64 {{"); c.append(f"int64_t work_{i}(S{s} *p, int64_t x, int64_t n) {{")
    def st(ind,vs,depth):
        k=r.randrange(8); v=r.choice(vs); w=r.choice(vs); n=r.randrange(1,900); t="    "*ind
        if k<=1:
            m.append(f"{t}total = total + ({v} & {n}) * {r2(n)} - {w};"); g.append(m[-1][:-1]); c.append(m[-1])
        elif k==2:
            m.append(f"{t}p.a = p.a ^ ({v} + {n});"); g.append(m[-1][:-1]); c.append(m[-1].replace('p.','p->'))
        elif k==3:
            m.append(f"{t}if {v} > {n} && p.b < {w} {{"); g.append(m[-1]); c.append(f"{t}if ({v} > {n} && p->b < {w}) {{")
            if depth<2: st(ind+1,vs,depth+1)
            m.append(f"{t}    p.b = {v} - {n};"); g.append(m[-1][:-1]); c.append(m[-1].replace('p.','p->'))
            m.append(f"{t}}} else {{"); g.append(m[-1]); c.append(m[-1])
            m.append(f"{t}    total = total ^ {n};"); g.append(m[-1][:-1]); c.append(m[-1])
            for l in (m,g,c): l.append(f"{t}}}")
        elif k==4 and depth<2:
            iv=f"i{ind}_{len(m)}"
            m.append(f"{t}let mut {iv}: i64 = 0;"); g.append(f"{t}var {iv} int64 = 0"); c.append(f"{t}int64_t {iv} = 0;")
            m.append(f"{t}while {iv} < n {{"); g.append(f"{t}for {iv} < n {{"); c.append(f"{t}while ({iv} < n) {{")
            st(ind+1,vs+[iv],depth+1)
            m.append(f"{t}    {iv} = {iv} + 1;"); g.append(m[-1][:-1]); c.append(m[-1])
            for l in (m,g,c): l.append(f"{t}}}")
        elif k==5 and i>20:
            j=r.randrange(max(0,i-400),i); sj=owner[j]
            if True:
                q=f"q{len(m)}"
                m.append(f"{t}let mut {q} = S{sj} {{ a: {v}, b: {w}, c: {n}, d: 1 }};"); g.append(f"{t}{q} := S{sj}{{a: {v}, b: {w}, c: {n}, d: 1}}"); c.append(f"{t}S{sj} {q} = {{ {v}, {w}, {n}, 1 }};")
                m.append(f"{t}total = total + work_{j}(&mut {q}, {w}, 0) + {q}.b;"); g.append(f"{t}total = total + work_{j}(&{q}, {w}, 0) + {q}.b"); c.append(f"{t}total = total + work_{j}(&{q}, {w}, 0) + {q}.b;")
        else:
            m.append(f"{t}total = total | (({v} >> {n%31}) + p.a);"); g.append(m[-1][:-1]); c.append(m[-1].replace('p.','p->'))
    def r2(n): return n%7+1
    m.append("    let mut total: i64 = x;"); g.append("    var total int64 = x"); c.append("    int64_t total = x;")
    owner=globals().setdefault('owner',[]) 
    for _ in range(r.randrange(4,16)): st(1,['x','n','total'],0)
    owner.append(s)
    m.append("    total"); g.append("    return total"); c.append("    return total;")
    for l in (m,g,c): l+=["}",""]
    M+=m; G+=g; C+=c
s=owner[0]
M+=["fn main() {",f"    let mut s = S{s} {{ a: 1, b: 2, c: 3, d: 4 }};","    let mut t = work_0(&mut s, 1, 0);","    t = t + 1;","}"]
G+=["func main() {",f"    s := S{s}{{a: 1, b: 2, c: 3, d: 4}}","    t := work_0(&s, 1, 0)","    t = t + 1","    _ = t","}"]
C+=["int main(void) {",f"    S{s} s = {{ 1, 2, 3, 4 }};","    int64_t t = work_0(&s, 1, 0);","    t = t + 1;","    return 0;","}"]
for e,l in (('rs',M),('go',G),('c',C)): open(f"{out}/p.{e}","w").write("\n".join(l)+"\n")
