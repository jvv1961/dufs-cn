#!/bin/sh
# Native deployment for dufs (no Docker).
# Target: 10.100.159.123:/mnt/dufs  ->  http://10.100.159.123:5001/
set -eu
DEPLOY_DIR=/mnt/dufs
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"

cd "$DEPLOY_DIR"
export CARGO_REGISTRIES_CRATES_IO_PROTOCOL=sparse

# Build with the lockfile so dependencies always match Cargo.lock.
"$CARGO" build --release --locked

# Install atomically so a failed copy never leaves a broken binary.
cp target/release/dufs "$DEPLOY_DIR/bin/dufs.new"
chmod 755 "$DEPLOY_DIR/bin/dufs.new"
mv "$DEPLOY_DIR/bin/dufs.new" "$DEPLOY_DIR/bin/dufs"
"$DEPLOY_DIR/bin/dufs" --version

# Restarting prompts for the sudo password when run interactively.
sudo systemctl restart dufs
sleep 1
systemctl is-active dufs
curl -fsS -o /dev/null -w 'health=%{http_code}\n' http://127.0.0.1:5001/__dufs__/health
