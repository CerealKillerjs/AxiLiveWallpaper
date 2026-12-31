#!/bin/sh
# Creates dist/ with the program and AxiLiveWallpaper-<version>-Setup.exe. Needs Rust with the
# x86_64-pc-windows-gnu target, MinGW-w64 and NSIS.
set -eu
cd "$(dirname "$0")"
target=x86_64-pc-windows-gnu
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
cargo build --release --locked --target $target
rm -rf dist && mkdir -p dist/app
cp target/$target/release/AxiLiveWallpaper.exe THIRD-PARTY-NOTICES.txt dist/app/
installer/build.sh "$version" dist/app "$PWD/dist"
