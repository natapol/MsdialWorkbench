#!/usr/bin/env bash
# Build the MS-DIAL 5 console (MSDIALCUI) as one self-contained executable per platform.
#
#   ./build_console.sh                         # linux-x64, linux-arm64, osx-x64, osx-arm64
#   ./build_console.sh linux-x64 osx-arm64     # only these
#   OUTPUT=dist CONFIGURATION=Release ./build_console.sh
#
# Each platform gets dist/<runtime>/MSDIALCUI and dist/msdialcui-<runtime>.tar.gz.
# The executable needs no .NET installation on the machine that runs it. Building needs the .NET 8 SDK.
#
# CONFIGURATION defaults to "Release vendor unsupported", which reads open formats (mzML, netCDF, ABF,
# ...) and builds without the private vendor package. Set it to "Release" where that package is available.
set -euo pipefail

cd "$(dirname "$0")"

OUTPUT=${OUTPUT:-dist}
CONFIGURATION=${CONFIGURATION:-Release vendor unsupported}
PROJECT=tests/MSDIAL5/MsdialCoreTestApp/MsdialCoreTestApp.csproj

if [ $# -gt 0 ]; then
    RUNTIMES=("$@")
else
    RUNTIMES=(linux-x64 linux-arm64 osx-x64 osx-arm64)
fi

for rid in "${RUNTIMES[@]}"; do
    case "$rid" in
        linux-x64|linux-arm64|osx-x64|osx-arm64) ;;
        *) echo "Unsupported runtime '$rid'. Use linux-x64, linux-arm64, osx-x64 or osx-arm64." >&2; exit 2 ;;
    esac
done

mkdir -p "$OUTPUT"

for rid in "${RUNTIMES[@]}"; do
    out="$OUTPUT/$rid"
    rm -rf "$out"
    echo "== $rid"
    # A restore for one runtime keeps its lock file under obj/ (Directory.Build.props).
    dotnet publish "$PROJECT" \
        --configuration "$CONFIGURATION" \
        --framework net8 \
        --runtime "$rid" \
        --source https://api.nuget.org/v3/index.json \
        --source "$PWD/Assemblies" \
        -p:PublishSingleFile=true \
        -p:DebugType=None \
        -p:DebugSymbols=false \
        -p:ErrorOnDuplicatePublishOutputFiles=false \
        -p:DownloadLibrary=false \
        -o "$out"

    # A macOS executable must be signed to run on Apple silicon. The SDK signs it when it builds on
    # a Mac; a build on Linux leaves it unsigned, and an ad-hoc signature is enough to run it.
    if [[ "$rid" == osx-* ]] && command -v codesign >/dev/null 2>&1; then
        codesign --force --sign - "$out/MSDIALCUI"
    fi

    tar -czf "$OUTPUT/msdialcui-$rid.tar.gz" -C "$out" MSDIALCUI
    echo "   $out/MSDIALCUI"
done
