#!/usr/bin/env bash
# Check that the Rust port gives byte-identical output to the C# console.
#
#   rust/compat/compare.sh <MSDIALCUI> <msdial> [extra.mzML ...]
#
# <MSDIALCUI> is the C# console (build it with ./build_console.sh), <msdial> the Rust build
# (cargo build --release in rust/). Probe files that each vary one property of an mzML file are
# generated in a temporary folder; extra files, such as real data, are compared too.
# Exits 0 when every output matches, 1 otherwise, and keeps the folder of a failed run.
set -euo pipefail

if [ $# -lt 2 ]; then
    sed -n '2,10p' "$0" >&2
    exit 2
fi
csharp=$1
rust=$2
shift 2

here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d "${TMPDIR:-/tmp}/msdial-compat.XXXXXX")
python3 -I "$here/probe_mzml.py" "$work" > /dev/null
for extra in "$@"; do
    cp "$extra" "$work/"
done

targets=(195.0877 0.01 304.2994 0.005 500 0.01 760.5851 0.01 132.1019 0.02)
csharp_targets=()
for value in "${targets[@]}"; do
    csharp_targets+=(--target "$value")
done

failed=0
compared=0
for file in "$work"/*.mzML "$work"/*.mzml; do
    [ -e "$file" ] || continue
    name=$(basename "$file")
    "$csharp" eic raw -i "$file" -o "$file.cs.csv" "${csharp_targets[@]}" > /dev/null 2>&1 && cs=0 || cs=$?
    "$rust" eic raw -i "$file" -o "$file.rs.csv" --target "${targets[@]}" > /dev/null 2>&1 && rs=0 || rs=$?
    compared=$((compared + 1))
    if [ "$cs" != "$rs" ]; then
        echo "DIFFERENT  eic raw  $name  exit code: C# $cs, Rust $rs"
        failed=1
    elif [ "$cs" != 0 ]; then
        echo "same       eic raw  $name  (both exit $cs)"
    elif cmp -s "$file.cs.csv" "$file.rs.csv"; then
        echo "same       eic raw  $name  ($(($(wc -l < "$file.cs.csv") - 1)) points)"
    else
        echo "DIFFERENT  eic raw  $name"
        diff "$file.cs.csv" "$file.rs.csv" | head -5
        failed=1
    fi
done

if [ "$failed" = 0 ]; then
    rm -rf "$work"
    echo "All $compared outputs are byte-identical."
else
    echo "Outputs differ. Files kept in $work"
fi
exit "$failed"
