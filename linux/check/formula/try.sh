#!/usr/bin/env bash
# try.sh VAR=val ...: replay the Formula with these translator switches, count halves differing from the emulator reference
R=~/.local/share/victory-sandbox/runtime/logs/replay
(cd ~; env VKD3D_SHADER_QUIRKS='Z:\victory\vkd3d-quirks.txt' "$@" VICTORY_F16_NEAREST=1 VICTORY_D16_TABLES=1 VICTORY_FACE_DIR='Z:\victory\logs\shaders' VICTORY_REPLAY_DIR='Z:\victory\logs\replay' timeout 300 victory-sandbox exec proton run 'Z:\victory\shader-tests.exe' formula_replay --ignored --nocapture --test-threads 1 >/dev/null 2>&1)
python3 -I - "$R" "$*" <<'PY'
import sys
d,label=sys.argv[1],sys.argv[2]
def cnt(a,b):
    a=open(a,'rb').read(); b=open(b,'rb').read(); n=min(len(a),len(b))//2
    return sum(1 for i in range(n) if a[2*i:2*i+2]!=b[2*i:2*i+2])
print(f"{label or 'defaults'}: scratch {cnt(d+'/result-24.bin', d+'/ref-scratch.bin')}, out {cnt(d+'/result-40.bin', d+'/ref-out.bin')}")
PY
