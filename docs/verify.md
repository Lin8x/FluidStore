# Verify a download

Every FluidStore release is signed. Check it before you install, especially if you got the
file from somewhere other than the [releases page](https://github.com/Lin8x/FluidStore/releases).

## Android

The APK is signed with this certificate (SHA-256): `e5d44145c8d10e9cd7ddf021637cf9dd857e363b110ea58e47522000d6d5116f`. Check it with
`apksigner verify --print-certs FluidStore.apk`, or in the app: Settings, About and updates, Genuine copy.
Android refuses an update that is signed with another one.

## The release key

| | |
|---|---|
| Name | FluidStore Releases &lt;lin8x.github@gmail.com&gt; |
| Type | OpenPGP, Ed25519 |
| Fingerprint | `DC66 0D81 75B8 6457 4B3F 02AC 82E2 946E 6AC0 8EBF` |
| Where to get it | [`docs/release-key.asc`](release-key.asc) in this repository, or [keys.openpgp.org](https://keys.openpgp.org/search?q=lin8x.github%40gmail.com) |

The same fingerprint is in `install.sh`. If the places don't
match, don't install the file and [report it](../SECURITY.md).

## Check it (Linux)

Download your file plus `SHA256SUMS` and `SHA256SUMS.asc` from the same release, then:

```sh
curl -fsSL https://raw.githubusercontent.com/Lin8x/FluidStore/main/docs/release-key.asc | gpg --import
gpg --verify SHA256SUMS.asc SHA256SUMS        # must say: Good signature from "FluidStore Releases"
sha256sum --check --ignore-missing SHA256SUMS
```

Make sure the `Primary key fingerprint` gpg prints is exactly the one above. A "this key is not
certified with a trusted signature" warning is normal; the fingerprint check is what matters.

From a clone of the repository, `scripts/verify.sh ~/Downloads` does all of this.

## Check it (Windows, PowerShell)

Install [Gpg4win](https://gpg4win.org) (`winget install GnuPG.Gpg4win`), then in the download folder:

```powershell
irm https://raw.githubusercontent.com/Lin8x/FluidStore/main/docs/release-key.asc | gpg --import
gpg --verify SHA256SUMS.asc SHA256SUMS
$want = (Select-String "FluidStore-windows-x64-setup.exe" SHA256SUMS).Line.Split(" ")[0]
(Get-FileHash FluidStore-windows-x64-setup.exe -Algorithm SHA256).Hash.ToLower() -eq $want   # must print True
```

## Build provenance for every file

```sh
gh attestation verify FluidStore-linux-x86_64.AppImage --owner Lin8x
```

## Commits and tags

Release tags and maintainer commits are SSH-signed and show **Verified** on GitHub.
`git tag -v v1.2.3` checks a tag locally once you add the maintainer's key to
`gpg.ssh.allowedSignersFile`.

## In-app updates

Updates check the same signatures before installing anything:

* Desktop downloads are verified with the updater key (minisign) built into the app, and the app
  also checks `SHA256SUMS` against the release key.

## If the key is ever compromised

The revocation certificate is kept offline. It would be published to keys.openpgp.org and this
repository, a security advisory would be posted, and a new key would be announced in a release
signed by both keys where possible.
