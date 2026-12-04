{
  config,
  lib,
  pkgs,
  ...
}:
let
  cfg = config.services.openhome;
  addresses = import ./addresses.nix lib;
in
{
  config = lib.mkIf cfg.mcp.enable {
    systemd.services.openhome-mcp = {
      description = "OpenHome MCP adapter";
      wantedBy = [ "multi-user.target" ];
      wants = [ "openhome-api.service" ];
      after = [ "openhome-api.service" ];
      environment = {
        OPENHOME_API_URL = cfg.mcp.apiUrl;
        MCP_BIND_ADDR = addresses.socketAddress cfg.mcp.listenAddress cfg.mcp.port;
      }
      // lib.optionalAttrs (cfg.mcp.allowedHosts != [ ]) {
        MCP_ALLOWED_HOSTS = lib.concatStringsSep "," cfg.mcp.allowedHosts;
      };
      serviceConfig = import ./shared-service-config.nix { inherit config lib pkgs; } "openhome-mcp" // {
        ExecStart = lib.getExe cfg.mcp.package;
        MemoryDenyWriteExecute = true;
      };
    };
  };
}
