#!/usr/bin/env bash
# Package only reviewed downloads, the Axum handler and its read-only page store.
set -euo pipefail
cd "$(dirname "$0")/../.."
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v cargo >/dev/null; then
  case "$(uname -m)" in
    x86_64) arch=x86_64 ;;
    aarch64) arch=aarch64 ;;
    *) echo "Unsupported Rust build host" >&2; exit 1 ;;
  esac
  url="https://static.rust-lang.org/rustup/dist/$arch-unknown-linux-gnu/rustup-init"
  tmp="$(mktemp -d)"
  curl --proto '=https' --tlsv1.2 -fsSL "$url" -o "$tmp/rustup-init"
  curl --proto '=https' --tlsv1.2 -fsSL "$url.sha256" -o "$tmp/rustup-init.sha256"
  (cd "$tmp" && sha256sum -c rustup-init.sha256)
  chmod +x "$tmp/rustup-init"
  "$tmp/rustup-init" -y --profile minimal --no-modify-path --default-toolchain stable
fi
cargo build --locked --release --features vercel_runtime -j 2
target/release/archive-build
src=website/dist/current
out=.vercel/output
func="$out/functions/archive.func"
mkdir -p "$func/bundle/data" "$out/static/data" "$out/static/assets"
cp target/release/archive-vercel "$func/executable"
chmod 755 "$func/executable"
cp "$src"/{site.sqlite,figures.json,dictionary.json} "$func/bundle/"
cp "$src/data/snapshot.json" "$func/bundle/data/"
cp "$src/assets/"{apple-icon.png,icon-192.png,icon-512.png,favicon.ico,icon.svg} "$out/static/"
mkdir -p "$func/bundle/assets"
cp "$src/assets/"{share.png,apple-icon.png,icon-192.png,icon-512.png,favicon.ico,icon.svg} "$func/bundle/assets/"
cp -R "$src/assets/fonts" "$out/static/assets/"
cp "$src/assets/"{*.css,*.js,*.png,*.ico,*.svg} "$out/static/assets/"
cp "$src/data/"{annual,frontend-data,methods,release-cards,release-charts,release-count-contract,release-counts,snapshot}.json "$out/static/data/"
cat > "$func/.vc-config.json" <<'CONFIG'
{
  "runtime": "executable",
  "runtimeLanguage": "rust",
  "handler": "executable",
  "supportsResponseStreaming": true
}
CONFIG
cat > "$out/config.json" <<'CONFIG'
{
  "version": 3,
  "routes": [
    { "src": "/(.*)", "headers": { "X-Content-Type-Options": "nosniff", "Referrer-Policy": "strict-origin-when-cross-origin" }, "continue": true },
    { "handle": "filesystem" },
    { "src": "/(.*)", "dest": "/archive" }
  ]
}
CONFIG
echo "Packaged the Rust archive and public assets"
du -sh "$func" "$out/static"
