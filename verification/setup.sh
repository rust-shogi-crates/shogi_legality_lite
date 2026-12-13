#!/bin/sh
set -eu

version=nightly-2026.12.13-b89ab1e
case "$(uname -sm)" in
  'Darwin arm64') platform=macos-aarch64; digest=aac1884baa6cb3e0ee0dac5891b0b9fb6c38d56cb2f9d1fa634d4cd7bb69a4fa ;;
  'Linux x86_64') platform=linux-x86_64; digest=d661466249327c371c45b4f3e07acccc9e0df3242091f0b9a3576579726bf0f9 ;;
  'Linux aarch64') platform=linux-aarch64; digest=ca7bb36244439fab3c9d2c04c80c027dd11dfb86756f2e9f8bfc93cb1a89c299 ;;
  *) echo "Unsupported host: $(uname -sm)" >&2; exit 1 ;;
esac
mkdir -p target/verification
cd target/verification
url="https://github.com/AeneasVerif/aeneas/releases/download/$version/aeneas-$platform.tar.gz"
curl -fsSL --retry 3 "$url" -o aeneas.tar.gz
echo "$digest  aeneas.tar.gz" | shasum -a 256 -c -
tar -xzf aeneas.tar.gz
rustup toolchain install nightly-2026-11-25 --profile minimal --component rustc-dev,rust-src,llvm-tools --no-self-update
