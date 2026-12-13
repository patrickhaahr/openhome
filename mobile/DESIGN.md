# Mobile design

## Home at dusk

A lit cabin sits beside a lake at dusk. Its roof, horizon and low sun form the launcher mark.
The wider landscape welcomes you at setup and returns above your next Workout. The cabin
windows and primary actions share a warm apricot. Once you start logging or using a remote,
the artwork gives way to the controls.

## Screen hierarchy

- The two bottom tabs are **Workout** and **Home**. Each keeps its own navigation history.
  Profile is available from both roots. A back arrow follows the same path as Android Back,
  including the confirmation for a changed Workout correction.
- Training leads with one action. Resume an Active Workout, repeat the last Workout or
  start empty. The History and Library links show the size of the collections on this device.
- In an Active Workout, show local save status near Finish. Give each Exercise a named
  shortcut and a confirmed Set count. Keep the current Exercise, previous performance,
  measures and editable Sets together. A performed Set gets a check and a mint surface.
  The running rest timer sits above navigation and names its Exercise.
- Use the same Exercise rows, filters and numeric fields for choosing, logging and correcting.
  Show units on the field even after typing. Missing values and invalid values need different
  feedback. Keep destructive decisions explicit.
- Profile leads with the latest Body Weight. The line shows up to 60 entries in recording
  sequence, oldest first. The list preserves exact values, dates and per-entry sync actions.

## Visual system

Use the tokens in `ui/theme/Theme.kt`. The ground is midnight blue `#0D1422`, panels are
`#192438` and raised controls are `#26344B`. Use apricot `#FFB484` for the main action and
selection, mint `#83E4C6` for confirmation, lilac `#C0B8FF` for supporting symbols and rose
`#FF9C9C` for errors or destructive choices. Pair colour with text, shape or an icon.

Familjen Grotesk uses tabular figures for weights, times and counts. Use the large face for
a single reading, semibold headings to separate tasks, and regular text for explanations.
Draw symbols on the 24-unit grid in `ui/design/Glyph.kt` with rounded ends.

Keep 18 dp at the screen edges, 22 dp corners on grouped surfaces and smaller corners on
their controls. Aim for at least 48 dp per touch target. Group related buttons within thumb
reach. Use the available width for Set fields and let groups reflow as space decreases or
text grows. Centre the app within 600 dp on wider displays. Forms must scroll with the keyboard.

## Feedback and accessibility

Keep action names visible wherever a symbol alone would be ambiguous. A shorter visual label
can carry a longer accessible name that identifies the Exercise, Set or device. Preserve the
field label inside the editable control, the checked state of Sets and switches, and the
selected tab. Give errors a readable summary with access to the full message.

Show local persistence and sync separately. A saved Workout can still be waiting for Wi-Fi
or need attention. Keep the retry or correction link with the relevant message.

Lights, TV and Speaker send commands without reporting live state. A sending arc, a ring
on acknowledgement and a shake on failure belong to the key that was pressed. Show the
outcome in words. The Backlight preview depicts the intended selection. Keep the server
acknowledgement, last observation, its freshness and automatic control status separate.
