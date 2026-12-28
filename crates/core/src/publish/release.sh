#!/usr/bin/env bash
# Made by FluidStore. Gets one release and fills its version, addresses and checksums into a store's files.
set -euo pipefail
cd "$(dirname "$0")"
store="$1"
get() { jq -r "$1 // empty" publish.json | tr -d '\r'; }
note() { echo "$1=$2" >> "${GITHUB_OUTPUT:-/dev/stdout}"; }
# By itself, a new release only goes to the stores someone switched that on for.
case "${GITHUB_EVENT_NAME:-}" in release | schedule)
  if [ "$(jq -r --arg s "$store" '(.auto // []) | index($s) != null' publish.json)" != true ]; then
    echo "::notice::$store isn't sent by itself"
    note skip true
    exit 0
  fi ;;
esac
from="$(get .source)"
tag="${TAG:-}"
[ -n "$tag" ] || tag="$(gh release view --repo "$from" --json tagName -q .tagName)"
version="${tag#v}"
[[ "$version" =~ ^[0-9A-Za-z][0-9A-Za-z.+_-]*$ ]] || { echo "::error::The release is called \"$tag\". FluidStore needs a version number, such as v1.2.0"; exit 1; }
note version "$version"
name="$(get ".$store.name")"
# A store that has this version already is left alone, so running this twice does no harm.
there=""
case "$store" in
  snap) there="$(curl -sf -H 'Snap-Device-Series: 16' "https://api.snapcraft.io/v2/snaps/info/$name?fields=version" | jq -r '[."channel-map"[] | select(.channel.name == "stable") | .version][0] // empty' || true)" ;;
  aur) there="$(curl -sf "https://aur.archlinux.org/rpc/v5/info?arg[]=$name" | jq -r '.results[0].Version // empty' | sed -E 's/-[0-9.]+$//' || true)" ;;
  winget)
    p="$(tr '.' '/' <<< "$name")"; first="$(cut -c1 <<< "$name" | tr '[:upper:]' '[:lower:]')"
    ! gh api "repos/microsoft/winget-pkgs/contents/manifests/$first/$p/$version" > /dev/null 2>&1 || there="$version"
    [ -n "$there" ] || [ "$(gh api -X GET search/issues -f q="repo:microsoft/winget-pkgs type:pr is:open in:title \"$name\" \"$version\"" -q .total_count 2>/dev/null || echo 0)" = 0 ] || there="$version" ;;
  choco) ! curl -sf "https://community.chocolatey.org/api/v2/Packages(Id='$name',Version='$version')" > /dev/null || there="$version" ;;
esac
want="$version"
[ "$store" != aur ] || want="${version//-/_}"
if [ "$there" = "$want" ] && [ "${TRY:-}" != true ]; then
  echo "::notice::$store has version $version already"
  note skip true
  exit 0
fi
rm -rf "out/$store"
mkdir -p "out/$store"
[ ! -d "$store" ] || cp -r "$store/." "out/$store/"
files="$(gh release view "$tag" --repo "$from" --json assets)"
fill=()
# "files" names each file a store uses with a pattern, so new versions are found too.
while IFS=$'\t' read -r key pattern; do
  [ -n "$key" ] || continue
  file=""
  while IFS= read -r f; do
    f="${f%$'\r'}"
    # shellcheck disable=SC2053
    if [[ "$f" == $pattern ]]; then file="$f"; break; fi
  done < <(jq -r '.assets[].name' <<< "$files")
  [ -n "$file" ] || { echo "::error::Release $tag has no file like $pattern"; exit 1; }
  gh release download "$tag" --repo "$from" --pattern "$file" --dir "$RUNNER_TEMP/files" --clobber
  fill+=("$key" "https://github.com/$from/releases/download/$tag/$file" "$(sha256sum "$RUNNER_TEMP/files/$file" | cut -d' ' -f1)")
  case "$store" in snap | aur | play) cp "$RUNNER_TEMP/files/$file" "out/$store/app.${file##*.}" ;; esac
done < <(jq -r ".$store.files // {} | to_entries[] | [.key, .value] | @tsv" publish.json | tr -d '\r')
while IFS= read -r -d '' f; do
  t="$(cat "$f"; printf x)"
  t="${t%x}"
  t="${t//'{{version}}'/$version}"
  t="${t//'{{pkgver}}'/${version//-/_}}"
  for ((i = 0; i < ${#fill[@]}; i += 3)); do
    t="${t//"{{${fill[i]}_url}}"/${fill[i + 1]}}"
    t="${t//"{{${fill[i]}_sha256}}"/${fill[i + 2]}}"
    t="${t//"{{${fill[i]}_SHA256}}"/${fill[i + 2]^^}}"
  done
  printf '%s' "$t" > "$f"
done < <(find "out/$store" -type f \( -name '*.yaml' -o -name '*.nuspec' -o -name '*.ps1' -o -name '*.txt' -o -name PKGBUILD \) -print0)
