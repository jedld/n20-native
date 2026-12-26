#!/bin/sh
NATIVE_ROOT="$(cd "$(dirname "$0")" && pwd)"
SERVER="${N20_NATIVE_SERVER:-http://127.0.0.1:5002}"
cd "$NATIVE_ROOT/client" || exit 1
exec cargo run --release -- --server "$SERVER" "$@"
