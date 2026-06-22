#!/bin/sh
exec "$(dirname "$0")/../zig-x86_64-linux-0.16.0/zig" c++ "$@" 2>/dev/null || {
    echo "zig not found — run ./scripts/setup-toolchain.sh or install build-essential" >&2
    exit 127
}
