#!/usr/bin/env python3
"""CPU emulator for one console compute program (wave64), from its disassembly text.

Usage: emu.py <program.s> <replay dir>  (slots.txt as the replay test reads it)
Writes emu-<at>.bin for each UAV place; compares with result-<at>.bin if present.
"""
import sys, re, struct, math
import numpy as np, os
V_D16_ZERO = os.environ.get('V_D16_ZERO') == '1'
V_F16_KEEP = os.environ.get('V_F16_KEEP') == '1'
TRACE_LOAD = tuple(map(int, os.environ['TRACE_LOAD'].split(','))) if os.environ.get('TRACE_LOAD') else None
TRACE = tuple(map(int, os.environ['TRACE'].split(','))) if os.environ.get('TRACE') else None

prog_path, rdir = sys.argv[1], sys.argv[2]
W = 64
MASK = (1 << 64) - 1

# --- program ---
insts = []          # (addr, mnemonic, operand string)
addr_index = {}
for line in open(prog_path):
    m = re.match(r'([0-9a-f]{6}) (\S+)\s*(.*)', line.strip())
    if not m:
        continue
    a = int(m.group(1), 16)
    addr_index[a] = len(insts)
    insts.append((a, m.group(2), m.group(3)))

# --- memory ---
slots = {}   # at -> (format, memory key)
mem = {}     # file -> bytearray
for line in open(f"{rdir}/slots.txt"):
    f = line.split()
    if not f:
        continue
    at, fmt, name = int(f[0]), int(f[1]), f[2]
    if name not in mem:
        mem[name] = bytearray(open(f"{rdir}/{name}", 'rb').read())
    slots[at] = (fmt, name)
STRIDE = {12: 8, 57: 2}
cb = [0] * 64
cbname = [n for at, (fmt, n) in slots.items() if fmt == 0][0]
raw = mem[cbname]
for i in range(len(raw) // 4):
    cb[i] = struct.unpack_from('<I', raw, 4 * i)[0]

def h2f(h):
    return float(np.frombuffer(struct.pack('<H', h & 0xFFFF), dtype=np.float16)[0])

def f2h(x):
    return int(np.array([x], dtype=np.float16).view(np.uint16)[0])

def u2f(u):
    return struct.unpack('<f', struct.pack('<I', u & 0xFFFFFFFF))[0]

def f2u(x):
    return struct.unpack('<I', struct.pack('<f', x))[0]

INLINE_F = {'0.5': 0.5, '-0.5': -0.5, '1.0': 1.0, '-1.0': -1.0, '2.0': 2.0, '-2.0': -2.0,
            '4.0': 4.0, '-4.0': -4.0, '0.15915494': 1 / (2 * math.pi)}

def zkey(x):
    # -0 orders below +0 (as the hardware's min/max do)
    return (x, math.copysign(1.0, x))

def fmin(a, b):
    if math.isnan(a): return b
    if math.isnan(b): return a
    return min(a, b, key=zkey)

def fmax(a, b):
    if math.isnan(a): return b
    if math.isnan(b): return a
    return max(a, b, key=zkey)

class Wave:
    def __init__(self, w):
        self.s = [0] * 128
        self.v = [[0] * W for _ in range(256)]
        self.exec = MASK
        self.vcc = 0
        self.scc = 0
        self.pc = 0
        self.done = False
        self.s[4] = 0          # table pointer (symbolic)
        self.s[5] = 0          # group id x
        for l in range(W):
            self.v[0][l] = w * W + l

def parse_ops(s):
    # split on commas not inside parentheses
    out, depth, cur = [], 0, ''
    for ch in s:
        if ch == '(':
            depth += 1
        elif ch == ')':
            depth -= 1
        if ch == ',' and depth == 0:
            out.append(cur.strip()); cur = ''
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out

def split_mods(opstr):
    ops = parse_ops(opstr)
    mods = {}
    # trailing modifiers live in the last operand separated by spaces
    if ops:
        parts = ops[-1].split()
        ops[-1] = parts[0]
        for p in parts[1:]:
            if ':' in p:
                k, v = p.split(':', 1); mods[k] = v
            else:
                mods[p] = True
    return ops, mods

SEL = {'BYTE_0': 0, 'BYTE_1': 1, 'BYTE_2': 2, 'BYTE_3': 3, 'WORD_0': 4, 'WORD_1': 5, 'DWORD': 6}

def sel_bits(x, sel):
    if sel is None or sel == 6:
        return x
    if sel >= 4:
        return (x >> (16 * (sel - 4))) & 0xFFFF
    return (x >> (8 * sel)) & 0xFF

class Exec:
    def __init__(self):
        self.waves = [Wave(w) for w in range(1024 // W)]

    def sreg(self, wv, name):
        """Scalar operand value (32-bit) or 64-bit for pairs/exec/vcc."""
        if name == 'exec':
            return wv.exec
        if name == 'exec_lo':
            return wv.exec & 0xFFFFFFFF
        if name == 'vcc':
            return wv.vcc
        if name == 'vcc_lo':
            return wv.vcc & 0xFFFFFFFF
        if name == 'null':
            return 0
        m = re.fullmatch(r's\[(\d+):(\d+)\]', name)
        if m:
            a, b = int(m.group(1)), int(m.group(2))
            return wv.s[a] | (wv.s[a + 1] << 32) if b == a + 1 else wv.s[a]
        m = re.fullmatch(r's(\d+)', name)
        if m:
            return wv.s[int(m.group(1))]
        return self.const(name, False)

    def const(self, name, f16):
        m = re.fullmatch(r'lit\((0x[0-9a-f]+)\)', name)
        if m:
            return int(m.group(1), 16)
        if name in INLINE_F:
            x = INLINE_F[name]
            return f2h(x) if f16 else f2u(x)
        if re.fullmatch(r'-?\d+', name):
            return int(name) & 0xFFFFFFFF
        if re.fullmatch(r'0x[0-9a-f]+', name):
            return int(name, 16)
        raise ValueError(f"operand {name}")

    def setsreg(self, wv, name, val):
        if name == 'exec':
            wv.exec = val & MASK; return
        if name == 'vcc':
            wv.vcc = val & MASK; return
        if name == 'null':
            return
        m = re.fullmatch(r's\[(\d+):(\d+)\]', name)
        if m:
            a, b = int(m.group(1)), int(m.group(2))
            for i in range(b - a + 1):
                wv.s[a + i] = (val >> (32 * i)) & 0xFFFFFFFF
            return
        m = re.fullmatch(r's(\d+)', name)
        if m:
            wv.s[int(m.group(1))] = val & 0xFFFFFFFF; return
        raise ValueError(name)

    def vsrc(self, wv, op, l, f16=False):
        neg = False
        if op.startswith('-') and re.fullmatch(r'-[vs]\d+', op):
            neg, op = True, op[1:]
        m = re.fullmatch(r'v(\d+)', op)
        if m:
            x = wv.v[int(m.group(1))][l]
        elif re.fullmatch(r's\d+|vcc_lo|exec_lo|null', op):
            x = self.sreg(wv, op)
        else:
            x = self.const(op, f16)
        return x, neg

    def run_wave(self, wv):
        while not wv.done:
            a, mn, opstr = insts[wv.pc]
            if a == 0x128 and os.environ.get('DIV'):
                w = ex.waves.index(wv)
                for l in range(W):
                    if (w, l) in ((2, 1), (8, 2), (0, 0), (0, 1)):
                        print(f"  div wave={w} lane={l} v3={wv.v[3][l]} N={wv.v[2][l] & 0xffff} q={wv.v[5][l]} r={wv.v[19][l]} v1={wv.v[1][l]:#010x} v2={wv.v[2][l]:#010x}")
            wv.pc += 1
            r = self.step(wv, mn, opstr)
            if r == 'barrier':
                return
        return

    def jump(self, wv, opstr):
        target = int(opstr.split('_')[1], 16)
        wv.pc = addr_index[target]

    def step(self, wv, mn, opstr):
        ops, mods = split_mods(opstr)
        if mn in ('s_nop', 's_waitcnt', 's_waitcnt_vscnt', 's_inst_prefetch', 'v_nop', 's_setreg_imm32_b32'):
            return
        if mn == 's_endpgm':
            wv.done = True; return
        if mn == 's_barrier':
            if os.environ.get('EMU_NOBARRIER'):
                return None
            if os.environ.get('EMU_BARRIER_ONCE'):
                wv.barriers = getattr(wv, 'barriers', 0) + 1
                return 'barrier' if wv.barriers == 1 else None
            return 'barrier'
        if mn == 's_branch':
            self.jump(wv, ops[0]); return
        if mn.startswith('s_cbranch_'):
            c = mn[len('s_cbranch_'):]
            take = {'execz': wv.exec == 0, 'execnz': wv.exec != 0, 'scc0': wv.scc == 0, 'scc1': wv.scc == 1,
                    'vccz': wv.vcc & wv.exec == 0, 'vccnz': wv.vcc & wv.exec != 0}[c]
            # (vccz on GFX10 looks at vcc alone; the compiler ands it with exec first anyway)
            if c in ('vccz', 'vccnz'):
                take = (wv.vcc == 0) if c == 'vccz' else (wv.vcc != 0)
            if take:
                self.jump(wv, ops[0])
            return
        if mn == 's_load_dwordx4':
            off = 0 if ops[2] == 'null' else int(ops[2], 16)
            base = int(re.match(r's\[(\d+):', ops[0]).group(1))
            at = off // 4
            wv.s[base] = 0xD0000000 | at
            for i in range(1, 4):
                wv.s[base + i] = 0
            return
        if mn.startswith('s_buffer_load_dword'):
            n = {'s_buffer_load_dword': 1, 's_buffer_load_dwordx2': 2, 's_buffer_load_dwordx4': 4}[mn]
            off = ops[2]
            off = 0 if off == 'null' else (int(off, 16) if off.startswith('0x') else self.sreg(wv, off))
            m = re.match(r's\[(\d+):', ops[0]) or re.fullmatch(r's(\d+)', ops[0])
            d = int(m.group(1))
            for i in range(n):
                wv.s[d + i] = cb[off // 4 + i] if off // 4 + i < len(cb) else 0
            return
        if mn.startswith('s_'):
            return self.salu(wv, mn, ops)
        if mn.startswith('buffer_'):
            return self.buf(wv, mn, ops, mods)
        return self.valu(wv, mn, ops, mods)

    def salu(self, wv, mn, ops):
        g = lambda k: self.sreg(wv, ops[k])
        if mn in ('s_mov_b32', 's_mov_b64', 's_movk_i32'):
            v = g(1)
            if mn == 's_mov_b64' and ops[1] == '-1':
                v = MASK
            self.setsreg(wv, ops[0], v); return
        wide = mn.endswith('_b64')
        full = MASK if wide else 0xFFFFFFFF
        def val(k):
            if ops[k] == '-1':
                return full
            return g(k) & full
        if mn in ('s_and_b64', 's_and_b32'):
            r = val(1) & val(2)
        elif mn in ('s_andn2_b64',):
            r = val(1) & ~val(2) & full
        elif mn in ('s_xor_b64',):
            r = val(1) ^ val(2)
        elif mn in ('s_or_b64', 's_or_b32'):
            r = val(1) | val(2)
        elif mn == 's_and_saveexec_b64':
            old = wv.exec
            wv.exec = val(1) & wv.exec
            self.setsreg(wv, ops[0], old)
            wv.scc = int(wv.exec != 0); return
        elif mn == 's_lshl_b32':
            r = (val(1) << (val(2) & 31)) & full
        elif mn == 's_add_i32':
            r = (val(1) + val(2)) & full
        elif mn == 's_sub_i32':
            r = (val(1) - val(2)) & full
        elif mn == 's_mul_i32':
            r = (val(1) * val(2)) & full
        else:
            raise NotImplementedError(mn)
        self.setsreg(wv, ops[0], r)
        wv.scc = int(r != 0)

    def buf(self, wv, mn, ops, mods):
        rsrc = int(re.match(r's\[(\d+):', ops[2]).group(1))
        at = wv.s[rsrc] & 0xFFFF
        fmt, name = slots[at]
        stride = STRIDE[fmt]
        m = mem[name]
        nel = len(m) // stride
        comps = stride // 2
        vaddr = int(re.fullmatch(r'v(\d+)', ops[1]).group(1))
        if mn.startswith('buffer_load'):
            dst = re.match(r'v\[?(\d+)', ops[0]).group(1)
            dst = int(dst)
        else:
            dst = int(re.match(r'v\[?(\d+)', ops[0]).group(1))
        for l in range(W):
            if not (wv.exec >> l) & 1:
                continue
            idx = wv.v[vaddr][l]
            ok = idx < nel
            def half(c):
                if not ok or c >= comps:
                    return 0 if c < 3 else (1 if comps < 4 and ok else 0)
                return struct.unpack_from('<H', m, idx * stride + 2 * c)[0]
            if mn.startswith('buffer_load') and TRACE_LOAD and (ex.waves.index(wv), l) == TRACE_LOAD and at == 24:
                print(f"  load @{at}[{idx}] pc={insts[wv.pc-1][0]:#x} -> {half(0):#06x} ({h2f(half(0)):.4g}) s56={wv.s[56]}")
            if mn.startswith('buffer_load') and ok and (name, idx) in LAST:
                w0, r0, l0 = LAST[(name, idx)]
                if r0 == ROUND[0] and w0 != ex.waves.index(wv):
                    SAME.append((ex.waves.index(wv), l, idx, w0, insts[wv.pc-1][0]))
                if r0 == ROUND[0] and w0 == ex.waves.index(wv) and l0 != l:
                    LANES.append((w0, l0, l, idx, insts[wv.pc-1][0]))
            if mn == 'buffer_load_format_d16_x':
                wv.v[dst][l] = half(0) if V_D16_ZERO else (wv.v[dst][l] & 0xFFFF0000) | half(0)
            elif mn == 'buffer_load_format_d16_xyzw':
                wv.v[dst][l] = half(0) | half(1) << 16
                wv.v[dst + 1][l] = half(2) | half(3) << 16
            elif mn == 'buffer_store_format_d16_xyzw':
                if ok and TRACE is not None and at == TRACE[0] and idx == TRACE[1]:
                    print(f"  store @{at}[{idx}] pc={insts[wv.pc-1][0]:#x} wave={ex.waves.index(wv)} lane={l} v11={wv.v[11][l]:#x} v18={wv.v[18][l]:#010x} value={wv.v[dst][l]:#010x} ({h2f(wv.v[dst][l]):.4g}) s56={wv.s[56]}")
                if ok:
                    WRITERS.setdefault((at, idx), []).append((ex.waves.index(wv), l, wv.v[dst][l]))
                    LAST[(name, idx)] = (ex.waves.index(wv), ROUND[0], l)
                if ok:
                    hs = [wv.v[dst][l] & 0xFFFF, wv.v[dst][l] >> 16, wv.v[dst + 1][l] & 0xFFFF, wv.v[dst + 1][l] >> 16]
                    for c in range(comps):
                        struct.pack_into('<H', m, idx * stride + 2 * c, hs[c])
            else:
                raise NotImplementedError(mn)

    def valu(self, wv, mn, ops, mods):
        f16 = '_f16' in mn
        s0sel = SEL.get(mods.get('src0_sel'))
        s1sel = SEL.get(mods.get('src1_sel'))
        dsel = SEL.get(mods.get('dst_sel'))
        preserve = mods.get('dst_unused') == 'UNUSED_PRESERVE'
        cmp_ = mn.startswith('v_cmp')
        if cmp_:
            m = re.fullmatch(r'v_cmpx?_(\w+)_(u32|i32|u16)', mn)
            op, ty = m.group(1), m.group(2)
            res = 0
            for l in range(W):
                if not (wv.exec >> l) & 1:
                    continue
                a, _ = self.vsrc(wv, ops[1], l); b, _ = self.vsrc(wv, ops[2], l)
                a = sel_bits(a, s0sel); b = sel_bits(b, s1sel)
                if ty == 'u16':
                    a &= 0xFFFF; b &= 0xFFFF
                if ty == 'i32':
                    a = a - (1 << 32) if a & 0x80000000 else a
                    b = b - (1 << 32) if b & 0x80000000 else b
                t = {'eq': a == b, 'ne': a != b, 'lt': a < b, 'gt': a > b, 'ge': a >= b, 'le': a <= b}[op]
                if t:
                    res |= 1 << l
            if mn.startswith('v_cmpx'):
                wv.exec = res
            else:
                self.setsreg(wv, ops[0], res)
            return
        dst = int(re.fullmatch(r'v(\d+)', ops[0]).group(1))
        out = list(wv.v[dst])
        for l in range(W):
            if not (wv.exec >> l) & 1:
                continue
            def S(k, sel=None, f=False):
                x, neg = self.vsrc(wv, ops[k], l, f)
                x = sel_bits(x, sel)
                return x, neg
            if f16:
                def H(k, sel=None):
                    x, neg = S(k, sel, True)
                    v = h2f(x & 0xFFFF)
                    return -v if neg else v
                if mn == 'v_pack_b32_f16':
                    a, _ = S(1); b, _ = S(2)
                    r = (a & 0xFFFF) | (b & 0xFFFF) << 16
                    out[l] = r; continue
                if mn in ('v_add_f16', 'v_sub_f16', 'v_mul_f16', 'v_min_f16', 'v_max_f16'):
                    a = H(1, s0sel); b = H(2, s1sel)
                    x = {'v_add_f16': a + b, 'v_sub_f16': a - b, 'v_mul_f16': a * b,
                         'v_min_f16': fmin(a, b), 'v_max_f16': fmax(a, b)}[mn]
                elif mn == 'v_fma_f16':
                    a = H(1); b = H(2); c = H(3)
                    x = a * b + c
                elif mn in ('v_rcp_f16', 'v_trunc_f16', 'v_sqrt_f16', 'v_sin_f16', 'v_cos_f16'):
                    a = H(1, s0sel)
                    if mn == 'v_rcp_f16':
                        x = math.inf if a == 0 else 1.0 / a
                    elif mn == 'v_trunc_f16':
                        x = math.trunc(a) if math.isfinite(a) else a
                    elif mn == 'v_sqrt_f16':
                        x = math.sqrt(a) if a >= 0 else math.nan
                    elif mn == 'v_sin_f16':
                        x = math.sin(2 * math.pi * a) if math.isfinite(a) else math.nan
                    else:
                        x = math.cos(2 * math.pi * a) if math.isfinite(a) else math.nan
                else:
                    raise NotImplementedError(mn)
                h = f2h(x)
                if dsel == 5:
                    out[l] = (out[l] & 0xFFFF) | (h << 16) if preserve else h << 16
                else:
                    out[l] = ((out[l] & 0xFFFF0000) | h) if V_F16_KEEP else h  # (16-bit results zero the high half)
                continue
            a = lambda k, sel=None: S(k, sel)[0]
            if mn == 'v_mov_b32':
                r = a(1, s0sel)
            elif mn == 'v_add_nc_u32':
                r = a(1, s0sel) + a(2, s1sel)
            elif mn == 'v_sub_nc_u32':
                r = a(1, s0sel) - a(2, s1sel)
            elif mn == 'v_add3_u32':
                r = a(1) + a(2) + a(3)
            elif mn == 'v_lshrrev_b32':
                r = a(2, s1sel) >> (a(1, s0sel) & 31)
            elif mn == 'v_lshlrev_b32':
                r = a(2, s1sel) << (a(1, s0sel) & 31)
            elif mn == 'v_lshl_add_u32':
                r = (a(1) << (a(2) & 31)) + a(3)
            elif mn == 'v_and_b32':
                r = a(1, s0sel) & a(2, s1sel)
            elif mn == 'v_or_b32':
                r = a(1, s0sel) | a(2, s1sel)
            elif mn == 'v_xor_b32':
                r = a(1, s0sel) ^ a(2, s1sel)
            elif mn == 'v_and_or_b32':
                r = (a(1) & a(2)) | a(3)
            elif mn == 'v_bfi_b32':
                m_ = a(1); r = (m_ & a(2)) | (~m_ & a(3))
            elif mn == 'v_cndmask_b32':
                mask = self.sreg(wv, ops[3]) if len(ops) > 3 else wv.vcc
                r = a(2, s1sel) if (mask >> l) & 1 else a(1, s0sel)
            elif mn == 'v_mul_lo_u32':
                r = a(1) * a(2)
            elif mn == 'v_mul_hi_u32':
                r = (a(1) * a(2)) >> 32
            elif mn == 'v_mad_u32_u24':
                r = (a(1) & 0xFFFFFF) * (a(2) & 0xFFFFFF) + a(3)
            elif mn == 'v_cvt_f32_u32':
                r = f2u(float(a(1, s0sel)))
            elif mn == 'v_cvt_u32_f32':
                x = u2f(a(1, s0sel))
                r = 0 if not (x == x) or x <= 0 else min(int(x), 0xFFFFFFFF)
            elif mn == 'v_rcp_iflag_f32':
                x = u2f(a(1)); r = f2u(np.float32(1.0) / np.float32(x)) if x != 0 else 0x7F800000
            elif mn == 'v_mul_legacy_f32':
                x, y = u2f(a(1)), u2f(a(2))
                r = 0 if x == 0 or y == 0 else f2u(float(np.float32(x) * np.float32(y)))
            else:
                raise NotImplementedError(mn)
            r &= 0xFFFFFFFF
            if dsel is not None and dsel != 6:
                if dsel == 5:
                    r = ((out[l] & 0xFFFF) | (r << 16)) & 0xFFFFFFFF if preserve else (r << 16) & 0xFFFFFFFF
                elif dsel == 4:
                    r = ((out[l] & 0xFFFF0000) | (r & 0xFFFF)) if preserve else r & 0xFFFF
            out[l] = r
        wv.v[dst] = out

WRITERS = {}
LAST = {}
SAME = []
LANES = []
ROUND = [0]
ex = Exec()
for rnd in range(64):
    ROUND[0] = rnd
    for wv in ex.waves:
        ex.run_wave(wv)
    if all(w.done for w in ex.waves):
        break
print("barrier rounds:", rnd + 1)
print(f"reads of a slot another LANE of the same wave wrote in the same step: {len(LANES)}; first (wave, writer lane, reader lane, slot, pc) {LANES[:6]}")
print(f"reads of a slot another wave wrote in the same step: {len(SAME)}; first {SAME[:6]}")
multi = {k: v for k, v in WRITERS.items() if len({(w, l) for w, l, _ in v}) > 1}
conflict = {k: v for k, v in multi.items() if len({x for _, _, x in v}) > 1}
print(f"slots written: {len(WRITERS)}; by several threads: {len(multi)}; of them with different values: {len(conflict)}")
qs = sorted({(w * 64 + l) // 32 for v in WRITERS.values() for w, l, _ in v})
print("instances (thread // 32) that write:", qs)
assert all(w.done for w in ex.waves), "a wave did not end"

# --- compare ---
done = set()
for at, (fmt, name) in sorted(slots.items()):
    if fmt == 0 or name in done:
        continue
    done.add(name)
    open(f"{rdir}/emu-{at}.bin", 'wb').write(mem[name])
for at in (24, 40):
    fmt, name = slots[at]
    try:
        got = open(f"{rdir}/result-{at}.bin", 'rb').read()
    except FileNotFoundError:
        continue
    want = bytes(mem[name])
    orig = open(f"{rdir}/{name}", 'rb').read()
    n = min(len(got), len(want)) // 2
    diff = [i for i in range(n) if got[2*i:2*i+2] != want[2*i:2*i+2]]
    changed = [i for i in range(n) if want[2*i:2*i+2] != orig[2*i:2*i+2]]
    print(f"@{at} ({name}): emulator changed {len(changed)} halves; translation differs from emulator at {len(diff)}")
    for i in diff[:16]:
        g = struct.unpack_from('<H', got, 2*i)[0]; w = struct.unpack_from('<H', want, 2*i)[0]
        print(f"   half {i}: translation {g:#06x} ({h2f(g):.4g})  emulator {w:#06x} ({h2f(w):.4g})")
