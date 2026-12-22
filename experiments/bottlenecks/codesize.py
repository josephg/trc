# nm -n BIN | codesize.py NAME : code bytes of the front end and code generator
import sys
L = [l.split() for l in sys.stdin if len(l.split()) == 3]; t = {'2fx': 0, '2cg': 0}
for a, b in zip(L, L[1:]):
    for k in t:
        if k in a[2] and a[1] in 'tT': t[k] += int(b[0], 16) - int(a[0], 16)
print(f"{sys.argv[1]:24} code bytes: fx {t['2fx']} cg {t['2cg']}")
