<h1 align="center">openhome</h1>

<p align="center">
  <img src="assets/app-icon.png" alt="OpenHome app icon" width="150">
</p>


<table>
  <tr>
    <td><video src="https://github.com/user-attachments/assets/25ce8bea-82d3-4cae-b538-9f3aac0b24c0" controls width="360"></video></td>
    <td><video src="https://github.com/user-attachments/assets/b9dff174-448f-4b85-b109-6cc2e2b53ebe" controls width="360"></video></td>
  </tr>
</table>

OpenHome is a self-hosted home control system with a native Kotlin Android app, a household dashboard and a native LG webOS TV launcher. Mobile clients communicate exclusively with a Rust Axum API. The supported Android app lives in [`mobile/`](mobile/README.md).

The API authenticates the client and forwards HTTP requests to two ESP32 devices:

- **ESP32 IR remote:** sends infrared commands to an LG TV and an Edifier speaker.
- **ESP32 SwitchBot controller:** drives a servo that physically turns a light switch on or off.

The native app focuses on offline-first Workouts and Home controls. Home geofencing is not available in the native app.

## Hardware Demo

| ESP32 infrared controller | ESP32 SwitchBot controller |
| :---: | :---: |
| <img src="assets/expo/esp32-infrared.jpg" alt="ESP32 infrared controller beside an Edifier speaker" width="400"> | <img src="assets/expo/esp32-switchbot.jpg" alt="ESP32 servo controller mounted above a wall light switch" width="400"> |

## Dashboard

The OpenHome dashboard runs on a hacked digital photo frame as a dedicated household display. It brings together a clock, weather, home controls, travel, workouts, recovery, lists and Immich photo albums, with an idle slideshow when the display is not in use.

![Dashboard home with clock, weather, fitness progress and home controls](dashboard/docs/redesign/home-desktop.png)

| Travel | Photos |
| :---: | :---: |
| ![Dashboard travel map](dashboard/docs/redesign/travel-desktop.png) | ![Dashboard photo albums](dashboard/docs/redesign/photos-desktop.png) |

These screenshots use anonymous synthetic data. See [dashboard/docs/redesign](dashboard/docs/redesign/README.md) for screenshots of all pages in desktop and phone layouts.

## TV

OpenHome TV replaces LG Home on a rooted LG webOS TV using PearWebOS and a native QML interface. The launcher brings apps and home controls together on a clean black screen, with large icons for the Magic Remote.

| Before: LG Home | After: OpenHome TV |
| :---: | :---: |
| ![LG Home before replacement](tv/screenshots/before.jpg) | ![OpenHome TV launcher with app icons, weather and home controls](tv/screenshots/after.jpg) |

- Large app icons, a full app drawer, pointer navigation and LG's app reordering.
- A 24-hour clock, Danish date, today's weather and Charge, Rest and Effort rings.
- Lights on/off and speaker Bluetooth/optical controls through the OpenHome API.
- Cinema and warm night picture profiles, switched from the eye control or the red remote button.
- Input Hook shortcuts for apps, lights and speaker inputs, including remapped streaming buttons.
- Reversible Alexa blocking and privacy controls, with backups and rollback instructions.
- A fullscreen circular agent with a speaking animation demo. Voice input, speech models and Hermes integration remain future work.

See the [TV guide](tv/README.md) for setup, architecture and rollback, and the [annotated Magic Remote](tv/assets/remote-keymap.png) for all shortcuts.

## Native Android

The [Android app](mobile/README.md) downloads your complete fitness history in one
snapshot. Repeat and resume Workouts, confirm Sets, correct History and update
Profile and Body Weight offline. Fitness syncs on Wi-Fi. Home sends commands
immediately and never queues them for replay.

See the [current design](mobile/DESIGN.md) and [physical release acceptance record](docs/native-android-acceptance.md).

<p align="center">
  <img src="assets/native/redesign/workout.png" alt="Earlier Android Workout screen with invented data" width="300">
  <br><em>Earlier Android build with synthetic data</em>
</p>

## Architecture

The native client uses Compose navigation, Room for local fitness state and a
durable Wi-Fi-only outbox. The Axum API owns device integration and retry receipts;
Home commands bypass the fitness outbox. Its only bottom tabs are Workout and Home.

```mermaid
flowchart LR
    User[User] --> Mobile[Kotlin Android]
    Mobile -->|Bearer-authenticated HTTP| API[Rust Axum API]
    API -->|HTTP| IR[ESP32 IR remote]
    API -->|HTTP| SwitchBot[ESP32 SwitchBot controller]
    IR -->|Infrared| TV[LG TV]
    IR -->|Infrared| Speaker[Edifier speaker]
    SwitchBot -->|Servo press| Light[Wall light switch]
```

The mobile client never contacts an ESP32 directly. The Axum API is the single integration boundary and uses `IR_BASE_URL` and `SWITCHBOT_BASE_URL` to reach the devices.

## API Image

The Axum API is available as the Docker image [`patrickhaahr/openhome-api:latest`](https://hub.docker.com/r/patrickhaahr/openhome-api).

API access is protected by a Bearer API key. The mobile app stores the key in the platform's secure storage. Use HTTPS outside a trusted local network.

The shared [Compose stack](api/compose.yml) runs the API, MCP and Bun dashboard
from their `latest` images, using a private `.env` beside the Compose file.
See the [dashboard deployment guide](dashboard/README.md#docker-deployment) for
image publishing, Raspberry Pi updates and Caddy routing on the existing hostname.

## Deployment

Run `devenv shell -- just deploy` to patch-bump only the images changed since their last
release, check, build them locally for amd64 and arm64, publish, deploy them to the Pi and
verify the release. See the
[deployment skill](.agents/skills/deploy/SKILL.md) for agent operation and the
[deployment guide](dashboard/README.md#docker-deployment) for setup and recovery.

## NixOS

The flake exports `openhome-api`, `openhome-mcp` and `openhome-dashboard` for
x86_64-linux and aarch64-linux, an overlay, and a NixOS module that runs the
three as sandboxed systemd units on loopback. The host supplies one environment
file, such as a sops-nix secret, with `API_KEY`, `NOOP_PUSH_TOKEN` and the other
private values from [`api/.env.example`](api/.env.example). The `.env` of a
Compose deployment works as it is, because a variable that an option sets, such
as `DATABASE_URL`, wins over the same variable in the file.

```nix
{
  imports = [ inputs.openhome.nixosModules.default ];

  services.openhome = {
    environmentFile = config.sops.secrets.openhome_env.path;
    api.enable = true;
    mcp.enable = true;
    mcp.allowedHosts = [ "openhome.example.org" ];
    dashboard.enable = true;
  };
}
```

State lives in `/var/lib/openhome`, which the API unit creates at its first
start. To move from Compose, stop both stacks, copy the contents of the Compose
`./data` directory into it and give them to the service user:

```sh
docker compose down
systemctl stop openhome-api openhome-mcp openhome-dashboard
cp -a ./data/. /var/lib/openhome/
chown -R openhome:openhome /var/lib/openhome
systemctl start openhome-api openhome-mcp openhome-dashboard
```

`./data/.` copies what the directory holds, where `./data` would nest a `data`
directory inside the state directory. The copy still belongs to the
container's user, hence the `chown`. The host also supplies the reverse proxy,
with the routes shown in
[`dashboard/Caddyfile.example`](dashboard/Caddyfile.example).
[`nix/module/default.nix`](nix/module/default.nix) describes every option and
[ADR 0037](docs/adr/0037-native-nixos-packaging.md) records the choices.
