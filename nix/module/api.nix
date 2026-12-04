{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.openhome;
  inherit (cfg.api) backlight;
  addresses = import ./addresses.nix lib;
  renderSetting = value: if lib.isBool value then lib.boolToString value else toString value;
in
{
  config = lib.mkIf cfg.api.enable {
    hardware.bluetooth.enable = lib.mkIf backlight.enable true;

    systemd.services.openhome-api = {
      description = "OpenHome API";
      wantedBy = [ "multi-user.target" ];
      wants = [ "network-online.target" ];
      after = [ "network-online.target" ] ++ lib.optional backlight.enable "bluetooth.service";
      environment = lib.mkMerge [
        (lib.mapAttrs (_: renderSetting) cfg.api.settings)
        {
          DATABASE_URL = "sqlite:${cfg.stateDir}/app.db";
          API_BIND_ADDR = addresses.socketAddress cfg.api.listenAddress cfg.api.port;
          DOCKER_ENABLED = lib.boolToString cfg.api.docker.enable;
        }
        (lib.mkIf backlight.enable (
          {
            DBUS_SYSTEM_BUS_ADDRESS = "unix:path=/run/dbus/system_bus_socket";
          }
          // lib.optionalAttrs (backlight.address != null) {
            BACKLIGHT_BLUETOOTH_ADDRESS = backlight.address;
          }
          // lib.optionalAttrs (backlight.profileBackup != null) {
            BACKLIGHT_PROFILE_BACKUP = toString backlight.profileBackup;
          }
        ))
      ];
      serviceConfig = import ./shared-service-config.nix { inherit config lib pkgs; } "openhome-api" // {
        ExecStart = lib.getExe cfg.api.package;
        StateDirectory = baseNameOf cfg.stateDir;
        StateDirectoryMode = "0750";
        MemoryDenyWriteExecute = true;
        SupplementaryGroups = lib.optional cfg.api.docker.enable "docker";
      };
    };
  };
}
