{
  config,
  lib,
  pkgs,
}:
unit:
let
  environment = lib.filterAttrs (_: value: value != null) config.systemd.services.${unit}.environment;
  quoted = value: ''"${lib.escape [ "\\" "\"" "$" "`" ] (toString value)}"'';
  environmentOutrankingTheSecretsFile = pkgs.writeText "${unit}.env" (
    lib.concatStrings (lib.mapAttrsToList (name: value: "${name}=${quoted value}\n") environment)
  );
in
{
  User = "openhome";
  Group = "openhome";
  EnvironmentFile = [
    config.services.openhome.environmentFile
    environmentOutrankingTheSecretsFile
  ];
  Restart = "on-failure";

  NoNewPrivileges = true;
  ProtectSystem = "strict";
  ProtectHome = true;
  PrivateTmp = true;
  PrivateDevices = true;
  ProtectKernelTunables = true;
  ProtectKernelModules = true;
  ProtectKernelLogs = true;
  ProtectControlGroups = true;
  RestrictNamespaces = true;
  LockPersonality = true;
  SystemCallFilter = "@system-service";
  CapabilityBoundingSet = "";
  RestrictAddressFamilies = [
    "AF_INET"
    "AF_INET6"
    "AF_UNIX"
  ];
}
