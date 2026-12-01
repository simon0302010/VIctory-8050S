#!/usr/bin/env python3
"""Pass-by-pass snapshots of a burst capture (VICTORY_CAPTURE_BURST=1), read
in the order the card ran them (lists by their SUBMIT lines, ops in a list in
order), for finding the pass that makes pixels dark.

  burst.py <dir>                 frames with snapshots; per consecutive pair the
                                 pixels dark in one and lit in the other
                                 (final lit scene): candidates for a black/fine pair
  burst.py <dir> <frame>         the frame's snapshots in run order: op, shader
                                 names, texture, dark pixels
  burst.py <dir> <bad> <good>    mask = pixels dark in <bad>'s final lit scene and
                                 lit in <good>'s; for every snapshot of <bad> (and
                                 the matching one of <good>) the share of the mask
                                 that is dark; the first step where <bad> turns the
                                 mask dark names the pass

Options (env): DARK=<luma> (0.02 for f10, as 0..1 for f27: 0.04), BOX=x,y,w,h
(restricts the mask), RES=<resource hex> (the lit scene, else the f10 texture
with the most snapshots), NAMES=<file of "hash name"> (default
linux/check/glass/names.txt).
Snapshots equal to the one before of the same texture are not written: their
seq maps to the earlier file through trace-<frame>-same.txt.
"""
import glob, os, re, sys
import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
NAMES = {}
nf = os.environ.get('NAMES', os.path.join(HERE, '..', 'glass', 'names.txt'))
if os.path.exists(nf):
    for l in open(nf):
        p = l.split(None, 1)
        if len(p) == 2:
            NAMES[p[0]] = re.sub(r'_[0-9a-f]{8}_Wrapped$|_Wrapped$', '', p[1].strip())
DARK10 = float(os.environ.get('DARK', '0.02'))
DARK27 = float(os.environ.get('DARK27', '0.04'))
BOX = [int(v) for v in os.environ['BOX'].split(',')] if os.environ.get('BOX') else None


def files_of(d, frame):
    out = {}
    for f in glob.glob(f'{d}/trace-{frame}-*.raw'):
        m = re.search(r'trace-\d+-(\d+)-(0x[0-9a-f]+)-\d+x\d+-f(\d+)\.raw$', f)
        if m:
            out[int(m.group(1))] = (m.group(2), int(m.group(3)), f)
    same = f'{d}/trace-{frame}-same.txt'
    if os.path.exists(same):
        for l in open(same):
            seq, res, was = l.split()
            if int(was) in out:
                out[int(seq)] = (res, out[int(was)][1], out[int(was)][2])
    return out


def load(f):
    b = open(f, 'rb').read()
    w, h, p, fmt = np.frombuffer(b[:16], '<u4')
    rows = np.frombuffer(b[16:16 + p * h], np.uint8).reshape(h, p)
    if fmt == 10:
        return rows[:, :w * 8].copy().view(np.float16).reshape(h, w, 4).astype(np.float32)
    return rows[:, :w * 4].reshape(h, w, 4).astype(np.float32) / 255.0


def luma(img):
    c = np.nan_to_num(img[..., :3], nan=0.0, posinf=1e4, neginf=0.0)
    return c @ np.array([0.2126, 0.7152, 0.0722], np.float32)


def ops_of(d, frame):
    """Snapshots in run order: (seq, op text)."""
    joined = []
    for l in open(f'{d}/frame-{frame}-ops.txt', errors='replace'):
        if re.match(r'^\d+ list ', l):
            joined.append(l.rstrip('\n'))
        elif joined:
            joined[-1] += ' ' + l.strip()
    per, order, last_any = {}, [], ''
    for l in joined:
        m = re.match(r'^(\d+) list (0x[0-9a-f]+) (.*)', l)
        if not m:
            continue
        lst, rest = m.group(2), m.group(3)
        if rest.startswith('SUBMIT'):
            for x in re.findall(r'"(0x[0-9a-f]+)"', rest):
                if x not in order:
                    order.append(x)
            continue
        t = re.match(r'TRACE (\d+) of', rest)
        if t:
            per.setdefault(lst, []).append((int(t.group(1)), per.get(('op', lst), last_any)))
            continue
        if re.match(r'(draw|mesh|dispatch|indirect|execute|ExecuteIndirect)', rest, re.I) or 'dispatch' in rest[:40]:
            per[('op', lst)] = rest
        last_any = rest
    seqs = []
    lists = [x for x in order if x in per] + [x for x in per if isinstance(x, str) and x not in order]
    for lst in lists:
        seqs += per[lst]
    return seqs


def label(op):
    hs = re.findall(r'\b[0-9a-f]{16}\b', op.split('|')[0])
    kind = op.split()[0] if op else '?'
    return kind + ' ' + ','.join(NAMES.get(h, h) for h in dict.fromkeys(hs))


def lit_res(files):
    count = {}
    for res, fmt, _ in files.values():
        if fmt == 10:
            count[res] = count.get(res, 0) + 1
    want = os.environ.get('RES')
    return want or (max(count, key=count.get) if count else None)


def final(d, frame, files, res):
    seqs = [s for s, _ in ops_of(d, frame) if s in files and files[s][0] == res]
    return load(files[seqs[-1]][2]) if seqs else None


def cut(d, frame):
    """Why a frame's snapshots stopped early (budget), or None."""
    f = f'{d}/trace-{frame}-cut.txt'
    return open(f).read().strip() if os.path.exists(f) else None


def warn_cut(d, *fs):
    for f in fs:
        c = cut(d, f)
        if c:
            print(f'WARNING: frame {f} was cut short ({c}): its later passes are missing; '
                  'its last lit-scene snapshot is not the final picture')


def frames(d):
    return sorted({int(re.search(r'trace-(\d+)-', f).group(1)) for f in glob.glob(f'{d}/trace-*-*.raw')})


def boxed(mask):
    if BOX:
        x, y, w, h = BOX
        b = np.zeros_like(mask)
        b[y:y + h, x:x + w] = True
        mask &= b
    return mask


def main():
    a = sys.argv[1:]
    d = a[0]
    if len(a) == 1:
        fs = frames(d)
        print('frames with snapshots:', fs)
        warn_cut(d, *fs)
        prev = None
        for f in fs:
            files = files_of(d, f)
            res = lit_res(files)
            img = final(d, f, files, res) if res else None
            if img is None:
                continue
            l = luma(img)
            if prev is not None and prev[1].shape == l.shape:
                pf, pl = prev
                darker = boxed((l < DARK10) & (pl > 4 * DARK10))
                lighter = boxed((pl < DARK10) & (l > 4 * DARK10))
                print(f'{pf}->{f}: newly dark {int(darker.sum())} px, newly lit {int(lighter.sum())} px'
                      f' (lit scene {res}, dark < {DARK10})')
            prev = (f, l)
        return
    if len(a) == 2:
        f = int(a[1])
        warn_cut(d, f)
        files = files_of(d, f)
        for i, (seq, op) in enumerate(ops_of(d, f)):
            if seq not in files:
                continue
            res, fmt, path = files[seq]
            img = load(path)
            l = luma(img)
            dark = (l < (DARK10 if fmt == 10 else DARK27))
            print(f'{i:4} seq {seq:5} {res} f{fmt} dark {dark.mean() * 100:5.1f}%  {label(op)[:110]}')
        return
    bad, good = int(a[1]), int(a[2])
    warn_cut(d, bad, good)
    fb, fg = files_of(d, bad), files_of(d, good)
    res = lit_res(fb)
    lb, lg = luma(final(d, bad, fb, res)), luma(final(d, good, fg, res))
    mask = boxed((lb < DARK10) & (lg > 4 * DARK10))
    n = int(mask.sum())
    print(f'mask: {n} px dark in {bad} and lit in {good} (lit scene {res})')
    if not n:
        return
    ys, xs = np.nonzero(mask)
    print(f'  bbox x{xs.min()}-{xs.max()} y{ys.min()}-{ys.max()}')

    def timeline(frame, files):
        out, seen = [], {}
        for seq, op in ops_of(d, frame):
            if seq not in files:
                continue
            res_, fmt, path = files[seq]
            l = luma(load(path))
            dark = l < (DARK10 if fmt == 10 else DARK27)
            key = (res_ if fmt != 10 or res_ != res else 'LIT', fmt, label(op))
            k = seen.get(key, 0)
            seen[key] = k + 1
            out.append(((key, k), seq, fmt, res_, float(dark[mask].mean()), float(np.median(l[mask])), label(op)))
        return out

    tb, tg = timeline(bad, fb), timeline(good, fg)
    gi = {t[0]: t for t in tg}
    first = {}
    for t in tb:
        m = gi.get(t[0])
        g = f'{m[4] * 100:5.1f}% med {m[5]:.4f}' if m else '   (no match)'
        flag = ''
        if t[4] > 0.5 and (m is None or m[4] < 0.25) and (t[3], t[2]) not in first:
            first[(t[3], t[2])] = t
            flag = '  <== first dark here'
        print(f'seq {t[1]:5} f{t[2]} {t[3]} bad {t[4] * 100:5.1f}% med {t[5]:.4f} | good {g}  {t[6][:90]}{flag}')
    print('\nfirst step per texture where the mask is dark in', bad, 'and not in', good)
    for (res_, fmt), t in first.items():
        print(f'  {res_} f{fmt}: seq {t[1]}  {t[6]}')


main()
