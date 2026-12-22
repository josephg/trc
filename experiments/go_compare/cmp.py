import subprocess,re,os,time
S=os.path.dirname(os.path.abspath(__file__)); os.chdir(S)
D="/Users/seph/src/derust/core/target/release/derust"
GT=subprocess.run(["go","env","GOTOOLDIR"],capture_output=True,text=True).stdout.strip()
TOK=5770372
E=dict(os.environ)
runs={"core -j1 (to signed executable)":([D,"p.rs","-o","p.out","-j","1"],{}),
"go compile, optimised (object)":([GT+"/compile","-c=1","-p","main","-o","p.go.o","p.go"],{"GOMAXPROCS":"1"}),
"go compile -N -l, no opt (object)":([GT+"/compile","-c=1","-N","-l","-p","main","-o","p.go.o","p.go"],{"GOMAXPROCS":"1"}),
"go -N -l, GC off":([GT+"/compile","-c=1","-N","-l","-p","main","-o","p.go.o","p.go"],{"GOMAXPROCS":"1","GOGC":"off"}),
"go -N -l, 8 threads":([GT+"/compile","-c=8","-N","-l","-p","main","-o","p.go.o","p.go"],{}),
"core -j8":([D,"p.rs","-o","p.out","-j","8"],{}),
"clang -O0 -c (object)":(["clang","-w","-O0","-c","p.c","-o","p.c.o"],{}),
}
best={}
t0=time.time()
for rd in range(5):
    for n,(c,e) in runs.items():
        if rd and time.time()-t0>70 and rd>=3: continue
        o=subprocess.run(["/usr/bin/time","-l"]+c,capture_output=True,text=True,env={**E,**e})
        assert o.returncode==0,(n,o.stderr[-500:])
        x=o.stderr; w=float(re.search(r"([\d.]+) real",x)[1]); i=int(re.search(r"(\d+)\s+instructions ret",x)[1]); cy=int(re.search(r"(\d+)\s+cycles el",x)[1]); m=int(re.search(r"(\d+)\s+maximum res",x)[1])
        best.setdefault(n,[]).append((w,i,cy,m))
for n,v in best.items():
    w=min(a[0] for a in v); print(f"{n:36s} runs {len(v)} wall min {w:.2f}s max {max(a[0] for a in v):.2f}s  instr/token {min(a[1] for a in v)/TOK:.0f}  cycles/token {min(a[2] for a in v)/TOK:.0f}  peak {min(a[3] for a in v)>>20} MB  Mlines/s {0.595/w:.2f}")
