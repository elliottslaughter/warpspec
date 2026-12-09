import json, sys
out, ref, name = sys.argv[1], sys.argv[2], sys.argv[3]
try:
    o = json.load(open(out + '/stdout'))
except Exception as e:
    err = open(out + '/stderr').read().strip().splitlines()
    print(f"{name}: NO SUMMARY ({e}); stderr tail: {err[-3:] if err else ''}")
    sys.exit()
r = json.load(open(ref))
sw = o.get('extra', {}).get('sweep', {})
prof = sw.get('slice_profile', [])
mx = max(prof, key=lambda x: x['distinct']) if prof else None
if r['result'] == 'ok':
    st = r['stats']
    mine = (o['distinct'], o['generated_all'], o['depth'])
    theirs = (st['distinct'], st['generated'], st['depth'])
    ok = 'EXACT' if mine == theirs else 'MISMATCH'
    frac = mx['distinct'] / o['distinct'] if mx else 0
    print(f"{name}: {ok} sweep {mine} normal {theirs} slices {sw.get('slices')} max_slice psi={mx['psi']} {mx['distinct']} ({100*frac:.2f}%) checks {sw.get('psi_checks')} cross {sw.get('cross_edges')} disk_peak {sw.get('disk_peak_bytes')} t {o['seconds']:.2f}s")
else:
    v = o.get('sweep_violation')
    rv = r['runner']['violation']; rd = r['runner']['stopped_bfs']['depth']
    ok = 'EXACT' if v and v['level'] == rd and rv['name'] in v['cause'] else 'MISMATCH'
    print(f"{name}: {ok} sweep violation {v} normal {rv} at depth {rd}; slices {sw.get('slices')} checks {sw.get('psi_checks')}")
