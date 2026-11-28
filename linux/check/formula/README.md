Tools for the Formula (0aa7934094794dbf, the face rig's interpreter) bug; see CLAUDE.md section 0.1.

- `0aa7934094794dbf.s`: its disassembly (`victory.exe shader-info --disasm`), input of `emu.py`.
- `emu.py <.s> <replay dir>`: CPU emulator (wave64), compares with the replay's `result-*.bin`.
- `try.sh [VAR=val ...]`: replay test with translator switches, counts halves off the emulator reference.
- `shot.sh <label> <offsets>`: screenshots at world+offsets (a game run: never while the user plays).
- `stale.py` / `cmp.py <capture dir>`: stale per-frame controls in bufdumps (`-cpu.bin` = title memory).
- `slots.txt`: the replay's table layout (the data files live in runtime/logs/replay, 26 MB).
