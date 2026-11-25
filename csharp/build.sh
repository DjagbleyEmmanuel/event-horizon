#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
export DOTNET_ROOT="$PWD/dotnet"
export DOTNET_CLI_HOME="$PWD/.dotnet_home"
export NUGET_PACKAGES="$PWD/.nuget"
export DOTNET_CLI_TELEMETRY_OPTOUT=1
export DOTNET_SKIP_FIRST_TIME_EXPERIENCE=1
./dotnet/dotnet build -c Release -o build
