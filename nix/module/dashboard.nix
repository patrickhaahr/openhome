{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.openhome;
in
{
  config = lib.mkIf cfg.dashboard.enable {
    systemd.services.openhome-dashboard = {
      description = "OpenHome Dashboard";
      wantedBy = [ "multi-user.target" ];
      wants = [ "openhome-api.service" ];
      after = [ "openhome-api.service" ];
      environment = {
        OPENHOME_API_URL = cfg.dashboard.apiUrl;
        NITRO_HOST = cfg.dashboard.host;
        NITRO_PORT = toString cfg.dashboard.port;
        IDLE_TIMEOUT_SECONDS = toString cfg.dashboard.idleTimeoutSeconds;
      };
      serviceConfig =
        import ./shared-service-config.nix { inherit config lib pkgs; } "openhome-dashboard"
        // {
          ExecStart = lib.getExe cfg.dashboard.package;
        };
    };
  };
}
