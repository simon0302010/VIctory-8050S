#!/usr/bin/env python3
# trap.py: VICTORY_CODE_PATCH for b375: at 0x52e4 (v_fmac v39, v81, v98) jump to a check block in the
# tail; it runs that fmac, and when v39 is NaN in some lane exports (v81, v98, v95, float(s89)) via MRT0
# (MRT1 zeroed); else jumps back to 0x52e8.
T, END, AT = 0x7514, 0x7584, 0x52e4
def sopp(op, frm, to): return 0xBF800000 | (op << 16) | (((to - (frm + 4)) // 4) & 0xFFFF)
def mov(d, s): return 0x7E000000 | (d << 17) | (1 << 9) | ((256 + int(s[1:])) if s[0] == 'v' else int(s[1:]))
words = []
words.append(0x564EC551)                      # v_fmac_f32 v39, v81, v98 (the original)
words += [0xD488006A, 0x127 | (0x83 << 9)]    # v_cmp_class_f32 vcc_lo, v39, 3 (sNaN|qNaN)
export = T + 4 * (len(words) + 2)
words.append(sopp(7, T + 4 * len(words), export))   # s_cbranch_vccnz export
words.append(sopp(2, T + 4 * len(words), AT + 4))   # s_branch back
words += [mov(11, 'v81'), mov(10, 'v98'), mov(9, 'v95'), 0x7E000C00 | (8 << 17) | 89]  # v_cvt_f32_u32 v8, s89
words += [0x7E000000 | (d << 17) | (1 << 9) | 0x80 for d in (0, 31, 18, 17)]
words += [0xBF800000] * ((END - T) // 4 - len(words))
assert len(words) == (END - T) // 4
print('b37565055f2f7d3b:%x=' % T + ','.join('%08x' % w for w in words) + '/%x=%08x' % (AT, sopp(2, AT, T)))
