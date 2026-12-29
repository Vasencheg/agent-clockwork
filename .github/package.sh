#!/usr/bin/env bash
# Build cwk for x86_64 or aarch64, and pack it with its licence and those of all that is
# in it: the crates, the standard library of Rust, and musl. It is linked with musl, so it
# runs on any Linux, however old its libraries are.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ -n "$(git status --porcelain)" ]; then
  echo "commit first: the program names the commit that it is built from" >&2
  exit 1
fi

processor="$1"
target="$processor-unknown-linux-musl"
name="cwk-$processor-linux"
folder="target/package/$name"

cargo build --locked --release --target "$target"
rm -rf "$folder"
mkdir -p "$folder"
cp "target/$target/release/cwk" LICENSE .github/LICENSE-OF-MUSL.txt "$folder/"
cp "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" \
  "$folder/LICENSES-OF-RUST.html"

# The licences of the crates ask for their texts to travel with the program.
cargo metadata --locked --format-version 1 --filter-platform "$target" |
  jq -r '.packages[] | select(.source != null)
         | [.name, .version, .license // "no licence named",
            (.authors | join(", ")), .manifest_path] | join("|")' |
  while IFS='|' read -r crate version licence authors manifest; do
    printf '==== %s %s (%s)\n%s\n\n' "$crate" "$version" "$licence" "$authors"
    find "$(dirname "$manifest")" -maxdepth 1 -type f \
      \( -iname 'licen[sc]e*' -o -iname 'copying*' -o -iname 'notice*' \) \
      -print0 | sort -z | xargs -0 -r cat
    printf '\n'
  done > "$folder/LICENSES-OF-CRATES.txt"

"$folder/cwk" --version
if readelf --program-headers "$folder/cwk" | grep -q INTERP; then
  echo "cwk needs libraries of the machine" >&2
  exit 1
fi
tar -C target/package --owner=0 --group=0 -czf "target/package/$name.tar.gz" "$name"
