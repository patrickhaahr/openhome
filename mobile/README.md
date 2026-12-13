# Native Android

See [DESIGN.md](DESIGN.md) for the visual system.

Native Kotlin Android is the supported mobile client. The former Expo client has been removed.
The native release package is `com.patrickhaahr.openhome`; the debug package is
`com.patrickhaahr.openhome.debug` and Expo is `com.example.openhome.expo`.
These installs have separate app data; installing native does not migrate Expo's
local data. Native Setup Flow downloads existing fitness data from the Axum API.

From the repository root, with the installed devenv Android SDK/JDK:

```sh
# First release only; restore an existing identity instead when moving machines.
devenv shell -- just mobile-release-key-init
devenv shell -- just mobile-release
devenv shell -- just mobile-release-verify
```

The release recipe runs release lint/build, aligns the APK and signs it with
Android `apksigner`. It does not use the Android debug certificate. Output:
`mobile/app/build/outputs/apk/release/app-release.apk`. Verification prints the
public signing certificate fingerprint, manifest package/version/SDK information
and SHA-256 checksum, and rejects a debuggable or wrong-package APK.
Use `just mobile-release-unsigned` to lint and build the optimized APK without a
signing identity. Release builds shrink code and resources with R8. Keep the
matching `app/build/outputs/mapping/release/mapping.txt` with each distributed APK
to decode stack traces. Debug builds use `just mobile-lint mobile-build`.

Both Gradle modules and the development shell use Build Tools 36.0.0, including
the AAPT2 binary that optimizes resources. Release verification checks the packaged
manifest before installation.

Signing material lives outside git at
`${XDG_DATA_HOME:-$HOME/.local/share}/openhome/android-release/`:
`release.p12` (PKCS12, alias `openhome-release`) and `password` (randomly generated).
The directory is created with mode 700 and files with mode 600. Passwords are read
from files by the native tools, never passed as literal command arguments or
stored in Gradle/repository configuration. Initialization refuses an existing
directory, including an incomplete one, rather than replacing a signing identity.

Back up **both files together** in private encrypted storage before relying on
this install. Keep the same identity for every upgrade and restore it with the
same restrictive permissions on another machine. Loss of the key/password
prevents signing compatible updates; do not resolve a signature mismatch by
uninstalling or clearing app data. Record the public certificate fingerprint
separately and compare it before installing subsequent builds. Increment
`versionCode` in `app/build.gradle.kts` for future distributed updates.

After physical-device authorization, install with an explicit serial:

```sh
devenv shell -- just mobile-release-install SERIAL
```

This verifies the existing APK and uses `adb install -r`, preserving the native
app's data. It does not build, launch, uninstall, clear data or run tests. Do not
run `mobile-test` on a physical phone: instrumentation clears the debug app data.

## First use and support

Open OpenHome and complete Setup Flow with your Axum Base URL and API Key while
online. Setup requires an API with `GET /api/fitness/snapshot`. It downloads
History, Library, Profile and Body Weight together and saves them in one local
transaction. An interrupted download can be retried from Setup. Use HTTPS
outside a trusted network. Keep the app installed and its data intact while
changes are waiting to synchronize.

Workout opens first. Resume preserves the current session. Repeat Last Workout
copies performance as unconfirmed sets. Confirm individual sets or Complete Exercise
before finishing. Removing a performed set or an exercise containing one requires
confirmation. History, Library and Profile work offline.
Fitness saves locally and synchronizes automatically on Wi-Fi. A mobile-data
connection alone leaves changes pending; an unreachable API leaves them on-device
with feedback. Reopen the app on working Wi-Fi to check its synchronization status.

Home commands are immediate over any reachable API connection, never queued for
later. An acknowledgement does not confirm TV, Speaker or Lights state. Backlight
shows intended, acknowledged and observed facts separately; refresh after an
unknown outcome. Bedtime scheduling and TV Sync capture/recovery belong to Axum.

The app cannot switch servers after Setup. Protect any pending changes before
changing installations. The [physical acceptance record](../docs/native-android-acceptance.md)
covers an earlier build on a Pixel with a temporary server and invented data.
