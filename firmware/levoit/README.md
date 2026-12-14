# Levoit Core 400S

This configuration targets an **additional Seeed XIAO ESP32-C3**. It cannot be uploaded to the factory module. It uses the [Core 400S component and wiring guide](https://github.com/tuct/levoit/tree/4515427c2a01e5f8fe036008373bb43624fcd9fb/devices/levoit-core400s) and an encrypted ESPHome native API. There is no VeSync account, cloud service, web server or OTA updater.

Keep the purifier unplugged for inspection. Confirm the control board revision against the guide before modifying anything. Have a qualified technician handle work inside the mains appliance. Do not connect USB to an installed board powered by the appliance.

For a standalone build, create a private `secrets.yaml` here with `wifi_ssid`, `wifi_password` and `api_key`. Generate a unique API key with `openssl rand -base64 32`. Keep that file and the build output private. From the repository root run `devenv shell -- just levoit-build`. The build does not upload firmware.

Before connecting OpenHome, verify the MCU version, all four fan speeds, physical button changes and fan state after a power cycle with internet access blocked. Keep the original module recoverable. The OpenHome adapter is pending these checks.
