{ self, pkgs }:
let
  inherit (pkgs) lib;
  apiKey = "test-api-key";
  noopPushToken = "test-noop-token";
  composeDate = {
    title = "Moved from Compose";
    date = "2020-01-02";
    kind = "since";
    person_ids = [ ];
    request_id = "module-test";
  };
  composeContainerUid = 10001;
  addComposeDate = "--json ${lib.escapeShellArg (builtins.toJSON composeDate)}";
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

    users.users.compose-container = {
      uid = composeContainerUid;
      isSystemUser = true;
      group = "compose-container";
    };
    users.groups.compose-container.gid = composeContainerUid;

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

      bearer = "-H 'Authorization: Bearer ${apiKey}'"
      api_sandbox = "${sandboxOf nodes.machine.systemd.services.openhome-api.serviceConfig}"
      state_dir = "${nodes.machine.services.openhome.stateDir}"
      compose_container_uid = ${toString composeContainerUid}
      compose_dir = "/srv/compose"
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

      with subtest("the API serves the database moved from the Compose volume"):
          machine.succeed(
              f"install -d -o {compose_container_uid} -g {compose_container_uid} {compose_dir}/data",
              f"systemd-run --unit compose-api --uid {compose_container_uid} --gid {compose_container_uid} "
              f"--working-directory {compose_dir} --setenv DATABASE_URL=sqlite:./data/app.db "
              "--setenv API_BIND_ADDR=127.0.0.1:8100 --setenv API_KEY=${apiKey} "
              "--setenv NOOP_PUSH_TOKEN=${noopPushToken} ${lib.getExe nodes.machine.services.openhome.api.package}",
          )
          machine.wait_for_open_port(8100, "127.0.0.1")
          add_date = ${builtins.toJSON addComposeDate}
          assert status("http://127.0.0.1:8100/api/important-dates", f"{bearer} {add_date}") == "201"
          machine.succeed(
              "systemctl stop compose-api.service",
              f"systemctl stop {services}",
              f"cp -a {compose_dir}/data/. {state_dir}/",
              f"chown -R openhome:openhome {state_dir}",
              f"systemctl start {services}",
          )
          wait_for_services()
          moved = json.loads(
              machine.succeed(f"curl --silent --fail {bearer} http://127.0.0.1:8000/api/important-dates")
          )
          assert [date["title"] for date in moved["dates"]] == ["${composeDate.title}"], moved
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
