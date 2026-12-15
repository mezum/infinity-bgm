import sys, wave, array, math
for p in sys.argv[1:]:
    w = wave.open(p)
    n = w.getnframes()
    a = array.array('h', w.readframes(n))
    l = a[0::2]; r = a[1::2]
    sc = 32768.0
    s2 = sum(x * x for x in a)
    m2 = sum((x + y) * (x + y) for x, y in zip(l, r)) / 4
    pk = max(max(a), -min(a))
    rms = 10 * math.log10(s2 / len(a) / sc / sc)
    mono = 10 * math.log10(m2 / n / sc / sc) - rms
    print(f"{p.split('/')[-1]}: RMS {rms:.2f} peak {20*math.log10(pk/sc):.2f} mono {mono:+.2f}")
