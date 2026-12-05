# Home Controls

Part of the OpenHome domain language; see [CONTEXT.md](../../CONTEXT.md).

## IR Control

**IR Remote**:
A user-facing control surface that exposes named infrared commands through the Axum API.
_Avoid_: IR device, bridge, blaster

**Command**:
A named IR action that the user triggers from an IR Remote.
_Avoid_: Action, button press, event

## Lights

**Light Command**:
An on or off request sent through the Axum API to the configured SwitchBot
lights. An accepted Light Command acknowledges the request only; it never
establishes the lights' power state.
_Avoid_: Light toggle, IR Command, light state

## Backlight

**Backlight**:
The independently controlled lighting behind the TV. Dashboard copy may also
call it the LED; code and domain names use backlight.
_Avoid_: Lights, Light Command

**TV Sync**:
The Backlight mode whose light output follows the TV picture captured by its
camera, using the household's existing picture-response and black-screen settings.
_Avoid_: Motion detection, TV power state

**Backlight Routine**:
The household's daily schedule for selecting Backlight settings automatically.
_Avoid_: TV power automation, reminder

**Bedtime Mode**:
The Backlight Routine's optional daily time window for showing red as a bedtime
cue, with its own brightness. Outside an enabled window, the routine selects TV Sync.
_Avoid_: Motion mode, midnight power-off

**Backlight Override**:
A manual Backlight selection that temporarily replaces the Backlight Routine
until its next enabled transition or until the household selects Automatic.
_Avoid_: Permanent setting, routine edit
