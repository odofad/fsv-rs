#!/bin/sh
# Rebuilds THIRD-PARTY-LICENSES.md from Cargo.lock.
# Needs cargo-about: cargo install --locked cargo-about --features cli
set -eu
cd "$(dirname "$0")/.."

out=THIRD-PARTY-LICENSES.md
cargo about generate --offline --fail about.hbs -o "$out"

# egui's fonts carry their own copyright lines in the crate's fonts/
# folder. cargo-about knows the licences but not those lines, and has no
# text for the Ubuntu Font Licence, so append the files as they are.
# Its warning that LicenseRef-UFL-1.0 has no file is expected.
fonts=$(cargo metadata --format-version 1 --offline | python3 -c '
import json, os, sys
for p in json.load(sys.stdin)["packages"]:
    if p["name"] == "epaint_default_fonts":
        print(os.path.join(os.path.dirname(p["manifest_path"]), "fonts"))
        break
')
{
    printf '\n## Fonts bundled by epaint_default_fonts\n'
    for f in Hack-Regular.txt emoji-icon-font-mit-license.txt OFL.txt UFL.txt; do
        printf '\n### %s\n\n```\n' "$f"
        cat "$fonts/$f"
        printf '\n```\n'
    done
} >> "$out"
echo "wrote $out"
