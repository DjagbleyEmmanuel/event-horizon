#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export DOTNET_ROOT="$PWD/dotnet"
export DOTNET_CLI_HOME="$PWD/.dotnet_home"
export NUGET_PACKAGES="$PWD/.nuget"
export DOTNET_CLI_TELEMETRY_OPTOUT=1
if [[ ! -f build/event-horizon.dll ]]; then ./build.sh; fi
exec ./dotnet/dotnet build/event-horizon.dll "$@"
