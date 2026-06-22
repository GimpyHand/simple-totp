#!/bin/sh
exec "$(dirname "$0")/../zig-x86_64-linux-0.16.0/zig" cc -target x86_64-linux-gnu "$@"
