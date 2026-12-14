{ self, pkgs }:
let
  inherit (pkgs) lib;
  apiKey = "test-api-key";
  noopPushToken = "test-noop-token";
  savedDate = {
    title = "Saved before restart";
    date = "2020-01-02";
    kind = "since";
    person_ids = [ ];
    request_id = "module-test";
  };
  addDate = "--json ${lib.escapeShellArg (builtins.toJSON savedDate)}";
  adguardUsername = ''it's "quoted" $HOME `id` \ #1'';
  systemdValue = value: if lib.isBool value then lib.boolToString value else toString value;
  sandboxOf =
    serviceConfig:
    lib.concatStringsSep " " (
      lib.concatLists (
        lib.mapAttrsToList
          (
            name: value:
            map (each: "--property=${lib.escapeShellArg "${name}=${systemdValue each}"}") (lib.toList value)
          )
          (
            removeAttrs serviceConfig [
              "ExecStart"
              "Restart"
            ]
          )
      )
    );
in
pkgs.testers.runNixOSTest {
  name = "openhome-module";

  nodes.machine = {
    imports = [ self.nixosModules.default ];

    boot.kernelModules = [ "bluetooth" ];

    services.openhome = {
      environmentFile = pkgs.writeText "openhome-env" ''
        API_KEY=${apiKey}
        NOOP_PUSH_TOKEN=${noopPushToken}
        DATABASE_URL=sqlite:./data/app.db
        API_BIND_ADDR=0.0.0.0:9000
        ADGUARD_USERNAME=from-the-environment-file
        OPENHOME_API_URL=http://openhome-api:8000
        MCP_BIND_ADDR=0.0.0.0:9001
        NITRO_HOST=0.0.0.0
        NITRO_PORT=9002
      '';
      api.enable = true;
      api.settings.ADGUARD_USERNAME = adguardUsername;
      api.backlight.enable = true;
      mcp.enable = true;
      dashboard.enable = true;
    };
  };

  testScript =
    { nodes, ... }:
    ''
      import json
      import re
      import shlex

      bearer = "-H 'Authorization: Bearer ${apiKey}'"
      api_sandbox = "${sandboxOf nodes.machine.systemd.services.openhome-api.serviceConfig}"
      state_dir = "${nodes.machine.services.openhome.stateDir}"
      services = "openhome-api.service openhome-mcp.service openhome-dashboard.service"


      def status(url: str, options: str = "") -> str:
          return machine.succeed(
              f"curl --silent --output /dev/null --write-out '%{{http_code}}' {options} {url}"
          )


      def owner_of(state_file: str) -> str:
          return machine.succeed(f"stat -c %U {state_dir}/{state_file}").strip()


      def environment_of(unit: str) -> dict[str, str]:
          pid = machine.succeed(f"systemctl show --property MainPID --value openhome-{unit}.service").strip()
          entries = machine.succeed(f"tr '\\0' '\\n' < /proc/{pid}/environ").splitlines()
          return dict(entry.split("=", 1) for entry in entries)


      def wait_for_services() -> None:
          for unit, port in (("api", 8000), ("mcp", 8001), ("dashboard", 3000)):
              machine.wait_for_unit(f"openhome-{unit}.service")
              machine.wait_for_open_port(port, "127.0.0.1")


      machine.wait_for_unit("multi-user.target")
      wait_for_services()

      with subtest("options win over the same variables in the environment file"):
          api = environment_of("api")
          assert api["DATABASE_URL"] == "sqlite:/var/lib/openhome/app.db", api
          assert api["API_BIND_ADDR"] == "127.0.0.1:8000", api
          assert api["ADGUARD_USERNAME"] == ${builtins.toJSON adguardUsername}, api
          mcp = environment_of("mcp")
          assert mcp["OPENHOME_API_URL"] == "http://127.0.0.1:8000", mcp
          assert mcp["MCP_BIND_ADDR"] == "127.0.0.1:8001", mcp
          dashboard = environment_of("dashboard")
          assert dashboard["OPENHOME_API_URL"] == "http://127.0.0.1:8000", dashboard
          assert (dashboard["NITRO_HOST"], dashboard["NITRO_PORT"]) == ("127.0.0.1", "3000"), dashboard

      with subtest("the API answers health only to the bearer"):
          assert status("http://127.0.0.1:8000/api/health", bearer) == "200"
          assert status("http://127.0.0.1:8000/api/health") == "401"

      with subtest("the MCP adapter rejects a request without a token"):
          assert status("http://127.0.0.1:8001/mcp") == "401"

      with subtest("the MCP adapter accepts the shared key on its loopback name"):
          initialize = (
              "--json '{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":"
              "{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},"
              "\"clientInfo\":{\"name\":\"module-test\",\"version\":\"0\"}}}' "
              "-H 'Accept: application/json, text/event-stream'"
          )
          assert status("http://127.0.0.1:8001/mcp", f"{bearer} {initialize}") == "200"

      with subtest("the Dashboard reaches the API with the shared key"):
          assert status("http://127.0.0.1:3000/connection") == "200"
          page = machine.succeed("curl --silent http://127.0.0.1:3000/connection")
          assert 'data-state="connected"' in page, page

      with subtest("state lives in the state directory, owned by openhome"):
          assert machine.succeed(f"stat -c %U:%G:%a {state_dir}").strip() == "openhome:openhome:750"
          for database in ("app.db", "noop.db", "food.db"):
              assert owner_of(database) == "openhome", database

      with subtest("the Dashboard serves assets without disclosing private configuration"):
          assert "${apiKey}" not in page
          assert dashboard["OPENHOME_API_URL"] not in page
          assets = set(re.findall(r'(?:src|href)="(/assets/[^"]+)"', page))
          assert any(path.endswith(".css") for path in assets), assets
          for path in assets:
              assert status(shlex.quote(f"http://127.0.0.1:3000{path}")) == "200", path

      with subtest("the Dashboard reports an offline API and data survives service restarts"):
          add_date = ${builtins.toJSON addDate}
          dates_url = "http://127.0.0.1:8000/api/important-dates"
          assert status(dates_url, f"{bearer} {add_date}") == "201"
          machine.succeed("systemctl stop openhome-api")
          offline = machine.succeed("curl --silent --fail http://127.0.0.1:3000/connection")
          assert 'data-state="unreachable"' in offline, offline
          assert "${apiKey}" not in offline
          assert dashboard["OPENHOME_API_URL"] not in offline
          machine.succeed(f"systemctl restart {services}")
          wait_for_services()
          saved = json.loads(machine.succeed(f"curl --silent --fail {bearer} {dates_url}"))
          assert [date["title"] for date in saved["dates"]] == ["${savedDate.title}"], saved
          assert machine.succeed(f"find {state_dir} ! -user openhome").strip() == ""

      with subtest("every listener is on loopback only"):
          bound = [line.split()[3] for line in machine.succeed("ss -Hltn").splitlines()]
          for port in (8000, 8001, 3000):
              on_port = [address for address in bound if address.endswith(f":{port}")]
              assert on_port == [f"127.0.0.1:{port}"], f"port {port} is bound on {on_port}"

      with subtest("the API sandbox reaches BlueZ on the system bus"):
          machine.succeed(
              f"systemd-run --wait --pipe --collect {api_sandbox} "
              "busctl --system call org.bluez / org.freedesktop.DBus.ObjectManager GetManagedObjects"
          )
    '';
}
