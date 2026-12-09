import json, sys
S='/tmp/claude-1004/-scratch-eslaught-realm/1cccc3eb-fc32-4c1f-a02d-70ec77af438a/scratchpad'
rs=[json.loads(l.split('SWEEP_SLICE ',1)[1]) for l in open(S+'/sweep/runs/big/stderr') if l.startswith('SWEEP_SLICE')]
print("| psi | states | x prev | % of states seen so far | seeds read | new from seeds | depths | widest level | set peak | of it compact | frontier peak | buckets on disk after | RSS after | slice s |")
print("|---:|---:|---:|---:|---:|---:|---|---:|---:|---:|---:|---:|---:|---:|")
prev=None
for r in rs:
    g=f"{r['distinct']/prev:.2f}" if prev else "-"
    print(f"| {r['psi']} | {r['distinct']:,} | {g} | {100*r['distinct']/r['total_distinct']:.1f}% | {r['seeds_in']:,} | {r['seeds_new']:,} ({100*r['seeds_new']/max(r['seeds_in'],1):.1f}%) | {r['depth_first']}-{r['depth_last']} | {r['widest_level']:,} | {r['set_peak_bytes']/2**30:.2f} GiB | {r['set_keys_in_compact']:,} | {r['peak_frontier_bytes']/2**30:.2f} GiB | {r['disk_live']/2**30:.2f} GiB | {r['rss']/2**30:.2f} GiB | {r['secs']:.0f} |" + ("" if r['complete'] else " (incomplete)"))
    prev=r['distinct']
