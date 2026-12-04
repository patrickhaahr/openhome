self:
{
  config,
  lib,
  pkgs,
  ...
}:
let
  inherit (lib) mkEnableOption mkOption types;
  cfg = config.services.openhome;
  packages = self.packages.${pkgs.stdenv.hostPlatform.system};
  packageOption =
    name:
    mkOption {
      type = types.package;
      default = packages.${name};
      defaultText = lib.literalExpression "openhome.packages.\${system}.${name}";
      description = "The ${name} package to run.";
    };
  addresses = import ./addresses.nix lib;
  apiUrlOption = mkOption {
    type = types.str;
    default = addresses.localUrl cfg.api.listenAddress cfg.api.port;
    defaultText = lib.literalMD ''
      `http://<address>:<port>` from
      {option}`services.openhome.api.listenAddress` and
      {option}`services.openhome.api.port`, with the loopback address in
      place of `0.0.0.0` or `::`
    '';
    description = "Base URL of the OpenHome API this service calls.";
  };
in
{
  imports = [
    ./api.nix
    ./mcp.nix
    ./dashboard.nix
  ];

  options.services.openhome = {
    environmentFile = mkOption {
      type = types.path;
      example = "/run/secrets/openhome_env";
      description = ''
        File of `KEY=value` lines that systemd loads into all three services as
        root before it drops privileges, so a root-owned 0400 sops-nix secret
        works. It must set `API_KEY` and `NOOP_PUSH_TOKEN`, and holds every
        other secret or private value the API reads, such as
        `ADGUARD_PASSWORD`, `IMMICH_API_KEY`, `TMDB_READ_ACCESS_TOKEN`,
        `WEATHER_LATITUDE` or `BACKLIGHT_BLUETOOTH_ADDRESS`. A variable that
        an option or a unit's `environment` sets wins over the same variable
        here, so the `.env` of a Compose deployment works unchanged.
      '';
    };

    stateDir = mkOption {
      type = types.path;
      default = "/var/lib/openhome";
      readOnly = true;
      description = ''
        Directory holding `app.db`, `noop.db`, `food.db`, `meal-photos/` and
        `food-dataset/`. systemd owns it as the API unit's `StateDirectory`,
        so the path is fixed; read this option to point backups at it.
      '';
    };

    api = {
      enable = mkEnableOption "the OpenHome API";
      package = packageOption "openhome-api";
      listenAddress = mkOption {
        type = types.str;
        default = "127.0.0.1";
        example = "::1";
        description = "Address the API binds. An IPv6 address needs no brackets.";
      };
      port = mkOption {
        type = types.port;
        default = 8000;
        description = "Port the API binds.";
      };
      settings = mkOption {
        type = types.attrsOf (
          types.oneOf [
            types.str
            types.int
            types.bool
          ]
        );
        default = { };
        example = lib.literalExpression ''
          {
            ADGUARD_HOST = "https://adguard.example";
            ADGUARD_INSECURE_TLS = false;
            MOVIA_API_URL = "https://web1250.azurewebsites.net";
          }
        '';
        description = ''
          Non-secret environment variables for the API, as listed in
          `api/.env.example`. The store is world-readable, so secrets and
          private values belong in {option}`services.openhome.environmentFile`.
          Variables another option owns (`DATABASE_URL`, `API_BIND_ADDR`,
          `DOCKER_ENABLED`, `BACKLIGHT_*`) cannot be set here.
        '';
      };
      backlight = {
        enable = mkEnableOption ''
          the TV Backlight over the host's BlueZ. This turns on
          {option}`hardware.bluetooth.enable` and starts the API after
          `bluetooth.service`
        '';
        address = mkOption {
          type = types.nullOr types.str;
          default = null;
          example = "AA:BB:CC:DD:EE:FF";
          description = ''
            Bluetooth address of the Backlight controller. Null leaves
            `BACKLIGHT_BLUETOOTH_ADDRESS` to
            {option}`services.openhome.environmentFile`, which keeps the
            address out of the store.
          '';
        };
        profileBackup = mkOption {
          type = types.nullOr types.path;
          default = null;
          example = "/var/lib/openhome-backlight/profile.json";
          description = ''
            Path of the controller's profile backup, which the `openhome`
            user must be able to read. Give it as a string to keep the file
            out of the store.
          '';
        };
      };
      docker.enable = mkEnableOption ''
        the Docker integration. The API then joins the `docker` group to reach
        the daemon's socket
      '';
    };

    mcp = {
      enable = mkEnableOption "the OpenHome MCP adapter";
      package = packageOption "openhome-mcp";
      listenAddress = mkOption {
        type = types.str;
        default = "127.0.0.1";
        example = "::1";
        description = "Address the MCP adapter binds. An IPv6 address needs no brackets.";
      };
      port = mkOption {
        type = types.port;
        default = 8001;
        description = "Port the MCP adapter binds.";
      };
      allowedHosts = mkOption {
        type = types.listOf types.str;
        default = [ ];
        example = [ "openhome.example.org" ];
        description = ''
          Host header values the MCP adapter accepts, as `host` or
          `host:port`. Behind a reverse proxy this must hold the public name.
          Empty accepts loopback names only.
        '';
      };
      apiUrl = apiUrlOption;
    };

    dashboard = {
      enable = mkEnableOption "the OpenHome Dashboard";
      package = packageOption "openhome-dashboard";
      host = mkOption {
        type = types.str;
        default = "127.0.0.1";
        description = "Address the Dashboard binds.";
      };
      port = mkOption {
        type = types.port;
        default = 3000;
        description = "Port the Dashboard binds.";
      };
      apiUrl = apiUrlOption;
      idleTimeoutSeconds = mkOption {
        type = types.ints.unsigned;
        default = 300;
        description = ''
          Seconds without input before the Dashboard shows its idle screen,
          from 10 to 86400. 0 turns the idle screen off.
        '';
      };
    };
  };

  config = lib.mkIf (cfg.api.enable || cfg.mcp.enable || cfg.dashboard.enable) {
    users.users.openhome = {
      isSystemUser = true;
      group = "openhome";
    };
    users.groups.openhome = { };
  };
}
