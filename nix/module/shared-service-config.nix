cfg: {
  User = "openhome";
  Group = "openhome";
  EnvironmentFile = cfg.environmentFile;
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
