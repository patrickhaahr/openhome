# Phone app guidance

The phone app in Blood, drawn with [blood-native](https://github.com/erkamyaman/blood-native) 0.2.1 on Expo SDK 58. The Kotlin app in `mobile/` stays the behaviour reference.

## How the halves meet

- `src/` is the app in Blood. `tools/gather.py` copies it with the types it shares with the server into `.app/`, which blood-native compiles. Run it after every change in `src/`.
- `modules/openhome/` is the Expo module `OpenHome` in Kotlin: the store, the sealed API key, requests, the rest alarm, Wi-Fi and delivery without a screen. `index.js` gives its functions the names that Blood calls. Arguments cross as JSON text, because the background run passes on the same text.
- `store.read` makes the screen the owner of the records until `store.rest`. The two are the only handover, see `Delivery.kt`. A read stops a background run after its current step and waits for it.
- `store.read` also plans `DeliveryJob`, before the screen can write anything. So a process that dies in front leaves its changes to the job. A job that fires while the screen owns the records comes back later. `store.rest(true)` plans it afresh, `store.rest(false)` takes it back.
- A request with `"once":true` has its `seconds` for the whole call and is never repeated. Without it they limit each read and write, and OkHttp repeats a request on a fresh connection when a kept one was closed.
- `DeliveryJob` runs the same machine code without React Native. `BloodApp.kt` steps it, `Wire.kt` reads its orders, `BackgroundRun.kt` answers `store.read`, `store.write`, `fitness.request` and `background.done`. Any other call gets status 404, subscriptions never answer, and nothing is drawn: the app recognises such a run by `v.env.width == 0.0`.
- `Wire.kt` repeats the numbers of `wire.blood` in blood-native. Compare the two when you update the framework. An operation it does not know ends the run with an error in the log under `DeliveryJob`.

## Build and try

- `just blood-phone-apk` builds `blood/build/openhome-phone.apk` for arm64, `just blood-phone-install SERIAL` installs it. The APK carries Expo's public debug signature.
- An x86_64 emulator translates arm64 code only from extracted libraries: `just blood-phone-apk -Pexpo.useLegacyPackaging=true`.
- `android/` is generated. Change `app.json` or `plugins/android-build.js` instead. Delete `android/` after an update of Expo or React Native.
- The emulator reaches this machine at `10.0.2.2`. `adb shell svc wifi disable` takes the Wi-Fi away, `dumpsys jobscheduler`, `dumpsys alarm` and `dumpsys vibrator_manager` show the background job, the alarm and what vibrated. `cmds.log` writes to logcat under `ReactNativeJS`, but not in a background run.
- To see what a sudden death leaves behind, use `run-as PACKAGE kill -9 PID`. `am force-stop` also cancels the job.
- `run-as` needs a debuggable build: give Gradle an init script that sets `android.buildTypes.release.debuggable = true` for `:app`.

## Rules for the Blood half

- A change can reach the server twice: when the screen opens during a delivery, the answer is lost and the change is sent again. Every change needs an id that the server recognises.
- In one step Blood starts the calls of `draw` before the commands of `on`. A `store.read` drawn in the step that sends `store.rest` arrives first, so remember that the app is away.
- One record may hold less than 2 MB, the size of Android's cursor window.
- `Title` and `Display` have no arrows and no check mark, `Text` and `Strong` no check mark. Android draws those from its own font.
- A field goes back to an older text whenever its size, its letters or whether it is editable change. blood-native sends the `text` prop once and later texts as a command, while React Native takes the prop for the truth. So `Entry.box` sends the prop again with every text, and `written_in` reads the prop.
- Android keeps a drag that starts on a centred field of one line, because it takes the field for one that scrolls sideways, and the page stands still. So `Entry.box` makes every centred field one of several lines that acts as one line.
- `env.keyboard` leaves out the bar at the foot of the screen, as React Native does on Android. The space under a page is `env.keyboard + env.bottom`, which `phone.foot` draws.
- React Native keeps an accessibility state that is taken away. Write `"disabled":false` instead, as `phone.kit.pressable` does.

## Traps

- `DeliveryJob` uses JobScheduler and not WorkManager. WorkManager 2.11.0 starts work itself while the process lives, outside a job, and Android 15 gives a background process no network there: retries fail although the Wi-Fi is connected. 2.12.0 waits for the network, but brings nothing that JobScheduler lacks here.
- A build of the APK writes `.blood-native/` afresh, without the test helpers from `testing/`. A bare `blood test` then refuses most tests, `just blood-test` gathers the helpers again.
- Gradle does not see Blood files. Without the line that `plugins/android-build.js` adds, it keeps the old bundle and the app stops at the splash screen with "the native library in this app was built from other code".
- The engine belongs to the thread that opened it. On another thread every call fails without a reason.
- Expo wraps what an `AsyncFunction` throws into a longer message. Reject the promise to send an exact word.
- `setExactAndAllowWhileIdle` with a time in the past rings about five seconds later.
- OkHttp comes from React Native in version 4.9.2, which is older than the one in `mobile/`.
