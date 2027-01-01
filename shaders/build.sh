#!/bin/sh
# Compiles wave.hlsl, tunnel.hlsl, drift.hlsl, city.hlsl and change.hlsl into the .cso files the program embeds. Needs MinGW-w64, Wine and Microsoft's
# d3dcompiler_47.dll (it comes with Windows, and with the NuGet package of the .NET desktop runtime).
# Usage: build.sh <path to d3dcompiler_47.dll>
set -eu
dll=$(realpath "$1"); cd "$(dirname "$0")"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
x86_64-w64-mingw32-gcc -O1 -o "$tmp/compile.exe" compile.c
for entry in PlateVS PlatePS RibbonVS RibbonPS SparkVS SparkPS \
  DriftVS DriftScenePS DriftSceneLightPS DriftLensPS DriftLensLightPS DriftBloomXPS DriftBloomYPS DriftFinalPS \
  TunnelScenePS TunnelFinalPS \
  CityScenePS CitySceneLightPS CitySceneLeastPS \
  ChangeScenePS ChangeSceneLightPS ChangeSceneLeastPS ChangePlatePS ChangeRibbonVS ChangeRibbonPS; do
  case $entry in *VS) target=vs_4_0;; *) target=ps_4_0;; esac
  case $entry in Tunnel*) source=tunnel.hlsl;; Drift*) source=drift.hlsl;; City*) source=city.hlsl;; ChangeScene*) source=change.hlsl;; *) source=wave.hlsl;; esac
  wine "$tmp/compile.exe" "Z:$dll" $source $entry $target $entry.cso
done
