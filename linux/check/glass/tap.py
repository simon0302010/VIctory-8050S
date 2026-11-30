#!/usr/bin/env python3
# tap.py <at hex> <r> <g> <b> <a>: VICTORY_CODE_PATCH value for b375...: at <at> the code jumps to a tail
# at 0x7514 that moves the four registers (vN or sN) into v11,v10,v9,v8 (MRT0's r,g,b,a with the full
# 32-bit export patch). <at> = 7514 means: no jump, the tail is where the code goes anyway.
import sys
at = int(sys.argv[1], 16); regs = sys.argv[2:6]
T, END = 0x7514, 0x7584
def mov(dst, src):
    s = (256 + int(src[1:])) if src[0] == 'v' else int(src[1:])
    return 0x7E000000 | (dst << 17) | (1 << 9) | s
tail = [mov(d, r) for d, r in zip([11, 10, 9, 8], regs)]
# MRT1 (exported from v0, v31, v18, v17) is the second source of the glass's dual-source blend:
# zero, so the target gets exactly MRT0.
tail += [0x7E000000 | (d << 17) | (1 << 9) | 0x80 for d in (0, 31, 18, 17)]
tail += [0xBF800000] * ((END - T) // 4 - len(tail))
parts = [f'{T:x}=' + ','.join(f'{w:08x}' for w in tail)]
if at != T:
    simm = ((T - (at + 4)) // 4) & 0xFFFF
    # Words of the instruction at <at> past the first: s_nop, so the code stays decodable.
    import re
    words = 1
    for l in open('' + __import__('os').environ.get('DISASM', 'b375.s') + ''):
        m = re.match(r'\s+([0-9a-f]{6}): ((?:[0-9A-F]{8} )+)', l)
        if m and int(m.group(1), 16) == at:
            words = len(m.group(2).split())
    parts.append(f'{at:x}=' + ','.join([f'{0xBF820000 | simm:08x}'] + ['bf800000'] * (words - 1)))
print('b37565055f2f7d3b:' + '/'.join(parts))
