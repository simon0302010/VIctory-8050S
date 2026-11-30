#!/usr/bin/env python3
# flags.py <at hex> <exec sgpr|-> <mask hex> <regs ch0> <regs ch1> <regs ch2> <regs ch3>
# VICTORY_CODE_PATCH for b37565055f2f7d3b: from <at> on, the code is replaced by a tail that, per
# channel, checks up to 11 registers (comma list, vN or sN) with v_cmp_class_f32 <mask> (0x207 =
# NaN or +-inf, 0x3 = NaN) and packs the results as a binary number (first register = highest
# bit) into MRT0 (r,g,b,a = v11,v10,v9,v8), zeroes MRT1 and jumps to the exports at 0x7584.
# <exec sgpr>: s_mov exec_lo, sN first (e.g. s62), '-' to keep exec.
import re, sys
at = int(sys.argv[1], 16); ex = sys.argv[2]; mask = int(sys.argv[3], 16)
# A channel may be 'MASK:regs' (its own class mask, hex), '=vN'/'=sN' (the register's value as it
# is) or '=u:sN'/'=u:vN' (an unsigned integer register as a float).
specs = sys.argv[4:8]
chans = [[r for r in c.split(':')[-1].split(',') if r] if not c.startswith('=') else [] for c in specs]
masks = [int(c.split(':')[0], 16) if (':' in c and not c.startswith(('=', 'H'))) else mask for c in specs]
assert all(len(c) <= 11 for c in chans)
EXP = 0x7584
ONE, MASK, T = 250, 251, 252; ACC = [246, 247, 248, 249]
src = lambda r: (256 + int(r[1:])) if r[0] == 'v' else int(r[1:])
mov = lambda d, s: 0x7E000000 | (d << 17) | (1 << 9) | s
w = []
if ex != '-': w.append(0xBEFE0300 | int(ex[1:]))           # s_mov_b32 exec_lo, sN
w += [mov(ONE, 0xF2)]               # v250 = 1.0, v251 = mask (literal)
w += [mov(a, 0x80) for a in ACC]
for a, regs, m, spec in zip(ACC, chans, masks, specs):
    if spec.startswith('=u:'):
        w.append(0x7E000000 | (a << 17) | (0x06 << 9) | src(spec[3:])); continue   # v_cvt_f32_u32
    if spec.startswith('='):
        w.append(mov(a, src(spec[1:]))); continue
    huge = spec.startswith('H')
    import struct
    limit = struct.unpack('<I', struct.pack('<f', float(spec[1:spec.index(':')] or 1000)))[0] if huge else 0
    if not huge: w += [mov(MASK, 0xFF), m]
    for r in regs:
        if huge:   # v_cmp_lt_f32 vcc, 1000.0, vR (vR must be a VGPR): vR > 1000
            w += [0x7C000000 | (0x01 << 17) | (int(r[1:]) << 9) | 0xFF, limit]
        else:
            w.append(0x7C000000 | (0x88 << 17) | (MASK << 9) | src(r))   # v_cmp_class_f32 vcc, r, v251
        w.append((0x01 << 25) | (T << 17) | ((256 + ONE - 256) << 9) | 0x80)  # v_cndmask T, 0, v250
        w.append((0x2B << 25) | (T << 17) | (a << 9) | 0xF4)          # v_fmac T, 2.0, acc
        w.append(mov(a, 256 + T))
w += [mov(d, 256 + a) for d, a in zip((11, 10, 9, 8), ACC)]
w += [mov(d, 0x80) for d in (0, 31, 18, 17)]
here = at + 4 * len(w)
w.append(0xBF820000 | (((EXP - (here + 4)) // 4) & 0xFFFF))           # s_branch 0x7584
end = at + 4 * len(w)
starts = []
for l in open(__file__.rsplit('/', 1)[0] + '/b375.s'):
    m = re.match(r'\s+([0-9a-f]{6}): ', l)
    if m: starts.append(int(m.group(1), 16))
assert at in starts, 'not an instruction start'
nxt = min(s for s in starts if s >= end)
assert nxt <= EXP, 'tail too long'
w += [0xBF800000] * ((nxt - end) // 4)
print(f'b37565055f2f7d3b:{at:x}=' + ','.join(f'{x:08x}' for x in w))
