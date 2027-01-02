#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/../.."
: "${BLODBOK_REHEARSAL:?review docs/offline-reader.md and confirm the inventory digest}"
blood --version | grep -F 'blood 0.0.30 '
export BLOOD_OFFLINE=1
timeout -k 3 220 unshare -Urnpf --mount-proc bash -ec '
python3 -c "import socket,struct,fcntl; fcntl.ioctl(socket.socket(),0x8914,struct.pack(\"16sH22x\",b\"lo\",73))"
exec unshare --map-user=1000 --map-group=1000 python3 -IB tests/native_lantern/qualify.py "$@"
' _ "$@"
