import json, sys, re, glob, os
def perf(d):
    out = {}
    try:
        for l in open(d + '/perf.txt'):
            p = l.strip().split(',')
            if len(p) > 3 and p[2] in ('instructions', 'cycles', 'task-clock'):
                out[p[2]] = float(p[0])
    except Exception:
        pass
    return out
def tv(d):
    t = open(d + '/time.txt').read()
    rss = int(re.search(r'Maximum resident set size \(kbytes\): (\d+)', t).group(1)) * 1024
    w = re.search(r'Elapsed \(wall clock\) time \(h:mm:ss or m:ss\): (\S+)', t).group(1).split(':')
    secs = sum(float(x) * 60 ** i for i, x in enumerate(reversed(w)))
    return rss, secs
def gib(x): return f"{x/2**30:.3f} GiB"
for d in sorted(glob.glob(sys.argv[1] + '/*-*')):
    if not os.path.exists(d + '/stdout'): continue
    try: o = json.load(open(d + '/stdout'))
    except Exception as e:
        print(os.path.basename(d), 'no summary', e); continue
    x = o['extra']; p = perf(d); rss, wall = tv(d)
    row = {'run': os.path.basename(d), 'counts': (o['distinct'], o['generated_all'], o['depth']), 'search_s': round(o['seconds'], 1), 'wall_s': round(wall, 1), 'peak_rss': gib(rss),
           'cycles': f"{p.get('cycles',0)/1e9:.1f}G", 'instr': f"{p.get('instructions',0)/1e9:.1f}G", 'task_clock_s': round(p.get('task-clock', 0)/1e3, 1)}
    if 'sweep' in x:
        s = x['sweep']; mx = max(s['slice_profile'], key=lambda r: r['distinct'])
        row.update({'set_peak': gib(s['set_peak_bytes']), 'slice_keys_peak': s['slice_keys_peak'], 'max_slice': f"psi={mx['psi']} {mx['distinct']} ({100*mx['distinct']/o['distinct']:.2f}%)", 'slices': s['slices'],
                    'frontier_peak': gib(s['frontier_peak_bytes']), 'disk_peak': gib(s['disk_peak_bytes']), 'disk_total': gib(s['disk_total_bytes']), 'cross_edges': s['cross_edges'], 'psi_checks': s['psi_checks']})
    else:
        a = x.get('auto', {}); cs = a.get('compact_set') or {}
        row.update({'set_end': gib(x['slots'] * 8 + cs.get('bytes', 0)), 'table': gib(x['slots'] * 8), 'compact_set': gib(cs.get('bytes', 0)), 'frontier_peak': gib(a.get('frontier_peak_bytes', 0)), 'spilled': a.get('spilled')})
    print(json.dumps(row))
