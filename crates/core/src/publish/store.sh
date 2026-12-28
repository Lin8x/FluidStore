#!/usr/bin/env bash
# Made by FluidStore. Puts the Android files of your projects into a store of your own, signed with its own key.
set -euo pipefail
here="$PWD/.fluidstore"
[ -n "${STORE_PASS:-}" ] || { echo "::error::The store's password is missing. Set this store up again in FluidStore"; exit 1; }
# A try-out waits here until the person publishes. The timer must never publish it on its own.
if [ "${TRY:-}" = true ]; then pick='.apps[]'; else pick='.apps[] | select(.waiting != true)'; fi
if [ -z "$(jq -c "$pick" "$here/store.json")" ]; then
  echo "NOTHING=true" >> "$GITHUB_ENV"
  echo "::notice::Nothing is published yet"
  exit 0
fi
# Ubuntu's own copy is too old to read newer Android files.
python3 -m venv "$RUNNER_TEMP/tools"
"$RUNNER_TEMP/tools/bin/pip" install -q "fdroidserver==2.4.6"
work="$RUNNER_TEMP/fdroid"
mkdir -p "$work/repo" "$work/metadata" site/fdroid
cd "$work"
tools="$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 -type d | sort -V | tail -1)"
export PATH="$RUNNER_TEMP/tools/bin:$tools:$PATH"
# The key is what makes this store yours. It is kept here, locked with a password only GitHub and you have.
if [ -f "$here/store.key" ]; then
  openssl enc -d -aes-256-cbc -pbkdf2 -iter 600000 -in "$here/store.key" -out keystore.p12 -pass env:STORE_PASS
else
  keytool -genkeypair -keystore keystore.p12 -storetype PKCS12 -alias store -keyalg RSA -keysize 4096 -validity 10000 -dname "CN=$GITHUB_REPOSITORY_OWNER" -storepass:env STORE_PASS -keypass:env STORE_PASS 2> /dev/null
  if [ "${TRY:-}" != true ]; then
    openssl enc -aes-256-cbc -pbkdf2 -iter 600000 -salt -in keystore.p12 -out "$here/store.key" -pass env:STORE_PASS
    cd "$GITHUB_WORKSPACE"
    git add .fluidstore/store.key
    git -c user.name="$GITHUB_REPOSITORY_OWNER" -c user.email="$GITHUB_REPOSITORY_OWNER@users.noreply.github.com" commit -qm "Keep the store's key, locked"
    git push -q
    cd "$work"
  fi
fi
owner="$(tr '[:upper:]' '[:lower:]' <<< "$GITHUB_REPOSITORY_OWNER")"
address="https://$owner.github.io/${GITHUB_REPOSITORY#*/}/fdroid/repo"
cat > config.yml <<YML
sdk_path: $ANDROID_HOME
repo_url: $address
repo_name: $(jq '.name' "$here/store.json")
repo_description: $(jq '.about' "$here/store.json")
repo_keyalias: store
keystore: keystore.p12
keystorepass: {env: STORE_PASS}
keypass: {env: STORE_PASS}
keydname: CN=$GITHUB_REPOSITORY_OWNER
YML
chmod 600 config.yml
while IFS= read -r app; do
  from="$(jq -r .source <<< "$app")"
  tag="$(gh release view --repo "$from" --json tagName -q .tagName)"
  rm -rf get
  gh release download "$tag" --repo "$from" --pattern "$(jq -r .file <<< "$app")" --dir get
  for f in get/*.apk; do
    apksigner verify "$f" || { echo "::error::$(basename "$f") from $from isn't signed, so Android won't install it"; exit 1; }
    id="$(aapt2 dump packagename "$f")"
    [[ "$id" =~ ^[A-Za-z0-9_.]+$ ]] || { echo "::error::$f has no proper package name"; exit 1; }
    mv "$f" "repo/${id}_$(basename "$f")"
    jq '{Name: .name, Summary: .summary, License: .license, SourceCode: ("https://github.com/" + .source), IssueTracker: ("https://github.com/" + .source + "/issues"), Categories: ["Apps"]}' <<< "$app" > "metadata/$id.yml"
  done
done < <(jq -c "$pick" "$here/store.json")
fdroid update
mkdir -p "$GITHUB_WORKSPACE/site/fdroid"
cp -r repo "$GITHUB_WORKSPACE/site/fdroid/repo"
print="$(keytool -list -keystore keystore.p12 -storepass:env STORE_PASS -alias store 2> /dev/null | grep -oE '([0-9A-F]{2}:){31}[0-9A-F]{2}' | tr -d :)"
echo "$address?fingerprint=$print" > "$GITHUB_WORKSPACE/site/address.txt"
{
  echo '<!DOCTYPE html><meta charset="utf-8"><meta name="viewport" content="width=device-width"><title>Android store</title><body style="font:17px/1.6 sans-serif;max-width:620px;margin:60px auto;padding:0 20px">'
  jq -r '"<h1>" + (.name | @html) + "</h1><p>" + (.about | @html) + "</p>"' "$here/store.json"
  echo "<p>Add this address to FluidStore, F-Droid or another store on your phone:</p><p style=\"overflow-wrap:anywhere\"><a href=\"$address?fingerprint=$print\">$address?fingerprint=$print</a></p>"
} > "$GITHUB_WORKSPACE/site/index.html"
echo "The store is ready."
