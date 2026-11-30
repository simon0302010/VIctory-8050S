#!/usr/bin/env python3
# live.py <at hex> [end hex]: VGPRs read before written from <at> to <end> (default 0x7584), in
# address order (straight-line approximation: every instruction counts, branches ignored).
import re, sys
at = int(sys.argv[1], 16); end = int(sys.argv[2], 16) if len(sys.argv) > 2 else 0x7584
def regs(tok):
    m = re.match(r'v\[(\d+):(\d+)\]', tok)
    if m: return list(range(int(m.group(1)), int(m.group(2)) + 1))
    m = re.match(r'(?:-|abs\(|-abs\()?v(\d+)', tok)
    return [int(m.group(1))] if m else []
written, live = set(), []
for l in open(__file__.rsplit('/', 1)[0] + '/b375.s'):
    m = re.match(r'\s+([0-9a-f]{6}): (?:[0-9A-F]{8} )+\s+(\S+)\s*(.*)', l)
    if not m: continue
    a = int(m.group(1), 16)
    if a < at or a >= end: continue
    op, rest = m.group(2), m.group(3)
    toks = [t.strip() for t in re.split(r',\s*(?![^\[]*\])', rest.split(' quad_perm')[0].split(' dmask')[0].split(' dim:')[0])]
    toks = [t for t in toks if t]
    if not toks: continue
    writes_first = op.startswith(('v_', 'image_', 'buffer_')) and not op.startswith(('v_cmp_', 'v_cmpx_', 'v_writelane', 'v_readlane', 'v_readfirstlane'))
    srcs = toks[1:] if writes_first else toks
    if op.startswith(('v_fmac', 'v_mac')): srcs = toks  # accumulator is read
    if op.startswith('image_'): srcs = toks[1:]
    for t in srcs:
        for r in regs(t.lstrip('[').rstrip(']')):
            if r not in written and r not in live: live.append(r)
    if writes_first:
        for r in regs(toks[0]): written.add(r)
print(' '.join(f'v{r}' for r in live))
