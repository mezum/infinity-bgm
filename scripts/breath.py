"""主旋律の息継ぎ (句の切れ目) の位置を数える。
  python3 -I scripts/breath.py <breath_dump の出力>            作った曲
  python3 -I scripts/breath.py --pop909 <POP909 のフォルダ>    実曲 (歌の旋律。データはコミットしない)
息継ぎ = 音の頭から次の音の頭まで 1 拍半以上の間 (伸ばして止まる形も含む)。1 拍 = 4 (16 分)、2 小節 = 32"""
import sys, struct, os, bisect, itertools
from collections import defaultdict, Counter

def pct(a, b): return f'{100*a/b:.0f}' if b else '-'

def measure(songs):
    """songs: [(小節数, 音の頭の列)]。主題の頭を 0 とする"""
    n, e, pk = Counter(), Counter(), Counter()   # 区切り (2・4・8・奇数) の数、直前 1 拍に頭なし、弱起
    pos, br, locked, nsong = Counter(), 0, 0, 0
    pats, prof = [], []
    for bars, on in songs:
        s = set(on)
        inside = [q for q in on if 0 <= q < bars*16]
        if len(inside) < bars*2: continue
        nsong += 1
        pat = []
        for b in range(1, bars):
            t = b*16
            if not any(q in s for q in range(t-16, t)) or not any(q in s for q in range(t, t+16)): continue
            k = 'odd' if b % 2 else '2' if b % 4 else '4' if b % 8 else '8'
            free = not any(q in s for q in range(t-4, t))
            n[k] += 1; e[k] += free
            if not b % 2: pat.append((b, free))
        lock = tot = 0
        for a, z in zip(inside, inside[1:]):
            if z-a < 6: continue
            br += 1; tot += 1
            b = ((z+6)//16)*16      # 次の句の頭に近い小節線 (1 拍半前まで)
            r = (z % 32)
            w = ('区切り' if r == 0 else '弱起' if r >= 26 else '区切りのあと' if r <= 8 else '奇数の小節線' if 10 <= r <= 16 else '中ほか')
            pos[w] += 1
            # 間が 2 小節の区切りの直前 1 拍を丸ごと含む
            e2 = (z//32)*32
            if a < e2-3 and z >= e2: lock += 1
        locked += tot > 0 and lock >= 0.75*tot
        pats.append(tuple(pat))
        h = [0]*16
        for q in inside: h[q % 32//2] += 1
        m = sum(h); prof.append([x/m for x in h])
    pairs = list(itertools.combinations(range(len(pats)), 2))
    same = sum(pats[i] == pats[j] for i, j in pairs)
    lap = sum(sum(map(min, prof[i], prof[j])) for i, j in pairs)
    return [nsong] + [pct(e[k], n[k]) for k in ('odd', '2', '4', '8')] + [pct(pos[k], br) for k in ('区切り', '弱起', '区切りのあと', '奇数の小節線', '中ほか')] + [
        f'{br/max(1,sum(b for b,_ in songs))*2:.2f}', pct(locked, nsong), pct(same, len(pairs)), pct(lap, len(pairs))]

HEAD = ['', '曲', '空:奇数', '空:2小節', '空:4', '空:8', '再開:区切り', '弱起', '区切りのあと', '奇数線', 'ほか', '息継ぎ/2小節', '区切りに固定の曲', '型の一致', '位置の重なり']

def pop909(root):
    def var(b, i):
        v = 0
        while True:
            c = b[i]; i += 1; v = v << 7 | c & 127
            if c < 128: return v, i
    out = []
    for s in sorted(os.listdir(root)):
        f = f'{root}/{s}/{s}.mid'
        if not os.path.exists(f): continue
        b = open(f, 'rb').read(); div = struct.unpack('>H', b[12:14])[0]; i = 14; mel, us = None, None
        while i < len(b):
            n = struct.unpack('>I', b[i+4:i+8])[0]; d = b[i+8:i+8+n]; i += 8+n
            j = t = st = 0; name = ''; ns = []
            while j < len(d):
                dt, j = var(d, j); t += dt
                if d[j] & 128: st = d[j]; j += 1
                if st == 255:
                    k = d[j]; l, j = var(d, j+1); x = d[j:j+l]; j += l
                    if k == 3: name = x.decode('latin1')
                    if k == 0x51 and us is None: us = int.from_bytes(x, 'big')
                elif st in (0xf0, 0xf7): l, j = var(d, j); j += l
                elif st >> 4 in (12, 13): j += 1
                else:
                    if st >> 4 == 9 and d[j+1]: ns.append(t)
                    j += 2
            if name.strip() == 'MELODY': mel = ns
        if not mel: continue
        bt = [list(map(float, l.split())) for l in open(f'{root}/{s}/beat_midi.txt')]
        down = [k for k, x in enumerate(bt) if x[2] == 1]
        if len(down) < 8 or Counter(y-x for x, y in zip(down, down[1:])).most_common(1)[0][0] != 4: continue
        bs = [x[0] for x in bt]; on = set()
        for a in mel:
            x = a/div*(us or 500000)/1e6; k = bisect.bisect(bs, x+.03)-1
            if 0 <= k < len(bs)-1: on.add(round((k+(x-bs[k])/(bs[k+1]-bs[k])-down[0])*4))
        on = sorted(q for q in on if q >= 0)
        if len(on) < 60: continue
        # 2 小節・8 小節の区切りの位相は注釈に無いので、8 通りのうち区切りの前が最も空く位相にする (実曲の「固定」を多めに見積もる側)
        S = set(on); last = on[-1]//16
        def empt(b): return not any(q in S for q in range(b*16-4, b*16))
        ph = max(range(8), key=lambda p: (sum(empt(b) for b in range(p+2, last, 2))/max(1, len(range(p+2, last, 2))) +
                                          sum(empt(b) for b in range(p+4, last, 4))/max(1, len(range(p+4, last, 4))) + sum(empt(b) for b in range(p+8, last, 8))/max(1, len(range(p+8, last, 8)))))
        # 歌の詰まった 16 小節 (いちばん音の多い所 = サビの近似)
        best = max(range(ph, max(ph+1, last-15), 8), key=lambda b: sum(b*16 <= q < b*16+256 for q in on))
        w = [q-best*16 for q in on if best*16-12 <= q < best*16+256]
        if len({q//16 for q in w if q >= 0}) >= 13: out.append((16, w))
    return out

if __name__ == '__main__':
    rows = []
    if sys.argv[1] == '--pop909': rows.append(('POP909', measure(pop909(sys.argv[2]))))
    else:
        g, pat, wide = defaultdict(list), defaultdict(dict), Counter()
        for l in open(sys.argv[1]):
            x = l.split()
            if len(x) < 5 or x[0] != 'BREATH': continue
            on = sorted({int(y.split(':')[0]) for y in x[4:]})
            g[x[1], x[2]].append((8 if ':A' in x[1] else 16, on))
            if len(on) >= 16: pat[x[1], x[2]][x[3]] = [not any(b*16-4 <= q < b*16 for q in on) for b in (2, 4, 6)]
            m = [int(y.split(':')[2]) for y in x[4:]]
            wide[x[1], x[2]] += any(abs(p-q) > 12 for p, q in zip(m, m[1:]))
        rows = [(' '.join(k), measure(v)) for k, v in sorted(g.items(), key=lambda x: x[0][0])]
    print('|'+'|'.join(HEAD)+'|\n'+'|---'*len(HEAD)+'|')
    if sys.argv[1] != '--pop909':
        for (x, k), a in sorted(pat.items()):
            print(x, k, '1 オクターブを超える跳躍のある曲', wide[x, k], end='')
            t = pat.get((x[:-2], k), {})
            both = [s for s in a if s in t]
            if ':A' in x and both: print(f'、主題と 2・4・6 小節の空き方が同じ {pct(sum(a[s] == t[s] for s in both), len(both))} % ({len(both)} 曲)', end='')
            print()
    for a, r in rows: print(f'|{a}|'+'|'.join(map(str, r))+'|')
