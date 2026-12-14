# Release safeguards

The deployment workflow was superseded by [ADR 0037](0037-native-nixos-packaging.md) when Lili moved to
NixOS. The [deployment skill](../../.agents/skills/deploy/SKILL.md) covers
release checks and recovery.

The API may delete or replace meal photos while a backup is running.
Keep the database and photo directory consistent by taking a shared
snapshot or quiescing writes during the copy. A rollback of the system
generation leaves persistent application state in place.

Mobile release signing refuses an existing or partial identity because
silently rotating a key breaks upgrades. The release script keeps shell
tracing off to protect secrets.
