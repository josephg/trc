#!/usr/bin/env python3
"""memguard.py [-d SCRATCH] [-g GB] [-o SECONDS] [-t SECONDS] : run beside tests and fuzzers. Kills programs of this project (compilers and what they made, by
the place of the executable: this repository with its worktrees, the directory SCRATCH, or the name `derust`) that use more than GB (3) of memory, or that
lost their parent and are older than SECONDS (30). Never touches anything else. Ends after -t seconds; prints what it killed.
Why: on 2026-12-22 an endless loop in several copies of a test build filled 88 GB of swap and the Mac had to be restarted."""
import ctypes, os, signal, struct, subprocess, sys, time
o = dict(zip(sys.argv[1::2], sys.argv[2::2])); gb = float(o.get('-g', 3)); old = float(o.get('-o', 30)); end = time.time() + float(o.get('-t', 1e9))
root = subprocess.run(['git', '-C', os.path.dirname(os.path.abspath(__file__)), 'worktree', 'list', '--porcelain'], capture_output=True, text=True).stdout.split('\n')[0].split(' ', 1)[1]
places = [root + '/'] + ([os.path.realpath(o['-d']) + '/'] if '-d' in o else []) + [os.path.realpath(os.environ.get('TMPDIR', '/tmp')) + '/derust-quick/']
def age(e):
    d, _, r = e.rpartition('-'); s = 0
    for x in r.split(':'): s = s * 60 + int(x)
    return s + 86400 * int(d or 0)
def used(pid, rss):
    """In KB, with what macOS has compressed or swapped out: `ps` leaves that out, and it is most of it once memory is short."""
    if sys.platform != 'darwin': return rss
    b = ctypes.create_string_buffer(512)
    return struct.unpack_from('<Q', b, 72)[0] >> 10 if libc.proc_pid_rusage(pid, 0, b) == 0 else rss # ri_phys_footprint
libc = ctypes.CDLL(None)
while time.time() < end:
    for l in subprocess.run(['ps', '-axo' if sys.platform == 'darwin' else '-eo', 'pid=,ppid=,uid=,rss=,etime=,comm='], capture_output=True, text=True).stdout.splitlines():
        f = l.split(None, 5)
        if len(f) < 6 or int(f[2]) != os.getuid(): continue
        pid, ppid, _, rss, et, exe = f
        if not (any(exe.startswith(p) for p in places) or os.path.basename(exe) in ('derust', 'derust-pgo')): continue
        rss = used(int(pid), int(rss))
        why = 'memory' if rss > gb * 1048576 else 'orphan' if ppid == '1' and age(et) > old else None
        if why:
            try: os.kill(int(pid), signal.SIGKILL)
            except ProcessLookupError: continue
            print(time.strftime('%H:%M:%S'), 'killed', pid, why, f'{rss >> 10} MB', et, exe, flush=True)
    time.sleep(0.5)
