# Mobile end-to-end harness

`mobile/e2e` drives the real Android app on an emulator against a fake Axum.
These rules keep the tests faithful to production and stable against Compose and
Android timing.

- **Separate process.** The e2e module is a self-instrumenting test app in its own
  process, so a test can force-stop the app and observe a real relaunch.
- **FakeAxum mirrors Axum.** The fitness snapshot contains the Exercise library,
  complete Workouts ordered by descending date and id, Body Weight ordered by
  ascending date and id, and Profile. A repeated `request_id` answers 200 and
  changed arguments 409. Exercise names are unique (409). Edits apply only for
  a newer `client_revision`.
- **Setup proof.** The app checks the connection and downloads one snapshot.
  The fixture exceeds the normal list limits for both Workouts and Body Weight,
  including more than 500 Workouts on one date. The test reopens the oldest
  Workout and Body Weight offline. Failed and interrupted downloads must leave
  Setup incomplete and allow a fresh attempt.
- **Offline means mobile data.** Turning Wi-Fi off leaves the emulator's metered
  mobile data as the default network. The offline tests rely on that to prove the
  Wi-Fi-only sync policy, not merely an absent network.
- **Driver retries.** Compose replaces list nodes during animations and filter
  results arrive from storage asynchronously, so `AppDriver` retries reads, waits
  for absence and flings until the list is still. Vibrations are recorded only when
  they end.
- **Exit transitions.** The departing screen stays in the accessibility tree through
  its exit transition, so `assertNoBottomTabs` waits until no tab is selected before
  concluding the bar is gone.
- **Home timeout.** Home calls end at the 5 s call timeout, so tests observe held
  commands without scrolling and release them at once.
