import json, sys
from collections import defaultdict
d = json.load(open(sys.argv[1] + '/stdout'))
sw = d['extra']['sweep']; st = sw['stats']
GiB = 2**30
prof = {r['psi']: r for r in sw['slice_profile']}
T = {r['t']: r for r in st['targets']}
# per (t, p): n, dist, impr, first
tp = {}
for t, r in T.items():
    for src, n, dist, impr, first in r['by_src']:
        tp[(t, src)] = (n, dist, impr, first)
dens = {t: (r['bytes'] / r['states_written'] if r['states_written'] else 0) for t, r in T.items()}
out = []
P = lambda *a: out.append(' '.join(str(x) for x in a))
# 1. delta histogram
h = st['delta_hist']; tot = sum(h)
P('### 1. Cross-slice edges by target psi minus source psi (all', f'{tot:,}', 'edges, before any dedup)\n')
P('| psi step | edges | share | cumulative |'); P('|---:|---:|---:|---:|')
c = 0
for k, n in enumerate(h):
    if n == 0: continue
    c += n
    P(f'| +{k} | {n:,} | {100*n/tot:.2f}% | {100*c/tot:.2f}% |')
# 2. per source
P('\n### 2. Repeats within a source slice\n')
P('| source psi | cross-slice edges | distinct (target, fp) | repeats removed | step +1 edges | step +1 distinct | +1 repeats removed |')
P('|---:|---:|---:|---:|---:|---:|---:|')
S2 = defaultdict(lambda: [0, 0, 0, 0])
for (t, p), (n, dist, impr, first) in tp.items():
    if p is None: continue
    S2[p][1] += dist
    if t == p + 1: S2[p][3] += dist
E = A = E1 = A1 = 0
for p in sorted(prof):
    r = T.get(p, {}); e = r.get('cross_out', prof[p]['cross_out']); e1 = r.get('delta_out', [0, 0])[1]
    a, a1 = S2[p][1], S2[p][3]
    E += e; A += a; E1 += e1; A1 += a1
    if e == 0: continue
    P(f'| {p} | {e:,} | {a:,} | {100*(1-a/e):.1f}% | {e1:,} | {a1:,} | {100*(1-a1/e1) if e1 else 0:.1f}% |')
P(f'| **all** | **{E:,}** | **{A:,}** | **{100*(1-A/E):.1f}%** | **{E1:,}** | **{A1:,}** | **{100*(1-A1/E1):.1f}%** |')
# 3. per target
P('\n### 3. Repeats per target slice, across all sources\n')
P('| target psi | seeds read | distinct seed fps | repeats | distinct already in the set when read | new from seeds |')
P('|---:|---:|---:|---:|---:|---:|')
SI = DI = NW = 0
for t in sorted(T):
    r = T[t]; si, di, nw = r['seeds_in'], r['distinct'], r['seeds_new']
    SI += si; DI += di; NW += nw
    P(f'| {t} | {si:,} | {di:,} | {100*(1-di/si) if si else 0:.1f}% | {di-nw:,} ({100*(di-nw)/di if di else 0:.1f}%) | {nw:,} |')
P(f'| **all** | **{SI:,}** | **{DI:,}** | **{100*(1-DI/SI):.1f}%** | **{DI-NW:,} ({100*(DI-NW)/DI:.1f}%)** | **{NW:,}** |')
# 4. schemes
def sched(f):
    # states per (t,p) under a scheme; returns written bytes and peak proxy
    w = 0.0; L = []
    ps = sorted(prof)
    for p in ps:
        held = 0.0
        for (t, p2), v in tp.items():
            if t > p and (p2 is None or p2 <= p):
                held += f(t, p2, v) * dens[t]
        L.append(held)
    w = sum(f(t, p2, v) * dens[t] for (t, p2), v in tp.items())
    return w, max(L), sum(f(t, p2, v) for (t, p2), v in tp.items())
today = sched(lambda t, p, v: v[0])
a = sched(lambda t, p, v: v[1] if (p is not None and t == p + 1) else v[0])
b1 = sched(lambda t, p, v: v[1])
b2 = sched(lambda t, p, v: v[2])
# (c) merge every open target before each slice: held at end of slice p before the merge
def merge_all():
    ps = sorted(prof); peak = 0.0; rewrite = 0.0
    for p in ps:
        pre = post = 0.0
        for (t, p2), v in tp.items():
            if t <= p: continue
            if p2 is None or p2 < p:
                pre += v[3] * dens[t]; post += v[3] * dens[t]
            elif p2 == p:
                pre += v[0] * dens[t]; post += v[3] * dens[t]
        peak = max(peak, pre); rewrite += post
    return peak, rewrite
cpeak, crew = merge_all()
real_w, real_pk = sw['disk_total_bytes'], sw['disk_peak_bytes']
P('\n### 4. Bucket bytes under each fix (states x each target slice\'s measured bytes per written state)\n')
P(f'Measured today: {real_w/GiB:.3f} GiB written, {real_pk/GiB:.3f} GiB peak. The model below (live bytes at each slice boundary) gives {today[0]/GiB:.3f} GiB written and {today[1]/GiB:.3f} GiB peak for today, so peaks are a slice-boundary proxy.\n')
P('| scheme | states written | bytes written | vs today | peak (slice-boundary proxy) | vs today |')
P('|---|---:|---:|---:|---:|---:|')
for name, (w, pk, n) in (('today (per-worker 2 MiB sorted chunks)', today), ('(a) per-source filter on the next slice (step +1) only', a), ('(b1) per-source filters on every target, dropped at the source slice\'s end', b1), ('(b2) per-target filters kept across sources (fp -> lowest depth written)', b2)):
    P(f'| {name} | {n:,.0f} | {w/GiB:.3f} GiB | {100*(w/today[0]-1):+.1f}% | {pk/GiB:.3f} GiB | {100*(pk/today[1]-1):+.1f}% |')
P(f'| (c) merge every open target by fp (lowest depth) before each slice | {today[2]:,.0f} written + merges | {today[0]/GiB:.3f} GiB + {crew/GiB:.3f} GiB rewritten | | {cpeak/GiB:.3f} GiB (before each merge) | {100*(cpeak/today[1]-1):+.1f}% |')
P(f'| (c\') merge only the next slice before it runs | as today | {today[0]/GiB:.3f} GiB | 0% (reads {DI:,} states instead of {SI:,}: {100*(1-DI/SI):.0f}% fewer) | {today[1]/GiB:.3f} GiB | 0% |')
# filter memory
mem_a = max((tp.get((p+1, p), (0, 0, 0, 0))[1] for p in prof), default=0)
mem_b1 = max((sum(v[1] for (t, p2), v in tp.items() if p2 == p) for p in prof), default=0)
mem_b2 = max((sum(v[3] for (t, p2), v in tp.items() if t > p and (p2 is None or p2 <= p)) for p in prof), default=0)
P(f'\nFilter sizes (distinct fingerprints held at once, at most): (a) {mem_a:,}; (b1) {mem_b1:,}; (b2) {mem_b2:,} (about 16 B each in a half-full table, 8 B in a sorted array).')
print('\n'.join(out))
