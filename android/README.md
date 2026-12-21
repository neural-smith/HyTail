# Android

HyTail for Android draws its interface with CPUI in Rust (`dev.cpui.CpuiActivity`
hosting `libhytail_gui.so`) and runs the bridge in a Java foreground service. It
supports the same invitation formats as the desktop app and currently builds for
ARM64.

## Build and install

Run these commands from the repository root:

```sh
just setup
just build android
just install-android
```

The APK is written to `dist/HyTail-android-arm64-release.apk`.

## Signing

The first local release build creates a signing key outside the repository:

```text
${XDG_DATA_HOME:-~/.local/share}/hytail/android-signing/
```

Back up both `release.jks` and `signing.env`. Every update must use the same key; losing it prevents updating an installed copy. Never commit signing files or passwords.

An existing keystore can be supplied with `HYTAIL_ANDROID_KEYSTORE`, `HYTAIL_ANDROID_STORE_PASSWORD`, `HYTAIL_ANDROID_KEY_PASSWORD` and `HYTAIL_ANDROID_KEY_ALIAS`.

Release CI reads the same identity from the repository secrets
`HYTAIL_ANDROID_KEYSTORE_B64`, `HYTAIL_ANDROID_STORE_PASSWORD`,
`HYTAIL_ANDROID_KEY_PASSWORD` and `HYTAIL_ANDROID_KEY_ALIAS`. The legacy
`HYTAILSCALE_*` secret names are also accepted.

## Android Developer Verification

Android requires apps to be registered to a verified developer, including
apps installed outside Google Play. The signing identity is:

| Field | Value |
|---|---|
| Package name | `com.fptbb.hytail` |
| SHA-256 fingerprint | `67:08:57:BD:20:46:B6:0D:3A:82:5F:3F:DD:C6:C5:10:C8:FE:31:32:95:1F:BA:D4:00:68:AD:D4:04:C2:BA:F3` |
| SHA-1 fingerprint | `03:8B:1A:71:A2:4F:A1:10:2D:02:1F:83:10:D8:44:AD:4E:AB:A9:35` |

The certificate's distinguished name still says `HyTailscale` because the key
predates the rename; the fingerprint is what gets registered, and the key is
kept so already-installed builds stay updateable.

To register:

1. Verify your developer identity at the
   [Android Developer Console](https://developer.android.com/developer-verification/guides/android-developer-console).
2. Register the package name `com.fptbb.hytail`.
3. Add the SHA-256 fingerprint above as the app's signing key.
4. If the console asks for proof of ownership (an existing package name), it
   shows a verification token: put it in
   `assets/adi-registration.properties`, build a release APK with this same
   key, and upload it.

The fingerprint can be re-read from a signed APK with
`apksigner verify --print-certs dist/HyTail-android-arm64-release.apk`.

## Runtime notes

- The bridge starts only when you tap Start and stays visible through an Android foreground-service notification.
- No VPN permission is required. HyTail forwards only the configured TCP/UDP ports.
- Join listens on `127.0.0.1` by default. LAN access is optional and should be enabled only on a trusted network.
- Android may stop background work under power or resource pressure. Stop the service to release its ports.
- Existing TCP connections are not preserved when the Tailcat transport reconnects.
- The app does not keep another game or server process alive.
