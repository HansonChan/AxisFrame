#!/bin/bash
# Keep the newer compiler local to AxisFrame 2.0 on Macs with older Homebrew Rust.
local_root="$(cd "$(dirname "${BASH_SOURCE[0]:-$0}")/.." && pwd)/target/toolchain"
if [[ -x "$local_root/cargo/bin/rustup" ]]; then
    export RUSTUP_HOME="$local_root/rustup"
    export PATH="$local_root/cargo/bin:$PATH"
fi
