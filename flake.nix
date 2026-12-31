{
  description = "Hjem household services";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs =
    { self, nixpkgs }:
    let
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      arm = nixpkgs.legacyPackages.aarch64-linux;
      blood = (pkgs.callPackage ./toolchain.nix { }).overrideAttrs {
        dontFixup = false;
        dontStrip = true;
        nativeBuildInputs = [ pkgs.autoPatchelfHook ];
      };
      compiler = pkgs.callPackage ./arm.nix { inherit arm; };
      upstream = pkgs.fetchgit {
        url = "https://github.com/anomalyco/blood.git";
        rev = "c3b7430d145ebedb7248e0b92a86780d14c8c211";
        leaveDotGit = true;
        hash = "sha256-su3futFDOsMcpq9ebk5cbZITkdctO7e2z6JLjcyYDbQ=";
      };
    in
    {
      packages.x86_64-linux.hjem-arm64 = pkgs.stdenvNoCC.mkDerivation {
        pname = "hjem-arm64";
        version = self.shortRev or "dev";
        src = self;
        nativeBuildInputs = [
          blood
          pkgs.git
          pkgs.python3
          pkgs.lld
          pkgs.clang
        ];
        dontStrip = true;
        dontPatchELF = true;
        buildPhase = ''
          export HOME=$TMPDIR
          export BLOOD_CC=${pkgs.lib.getExe (pkgs.callPackage ./compiler.nix { })}
          (cd ${upstream} && blood build --std-store "$TMPDIR/std-store")
          export BLOOD_STD_STORE=$TMPDIR/std-store
          export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=safe.directory GIT_CONFIG_VALUE_0=${upstream}
          export BLOOD_PKG_OFFICIAL_REPO=$TMPDIR/official
          git clone --quiet --no-hardlinks ${upstream} "$BLOOD_PKG_OFFICIAL_REPO"
          git -C "$BLOOD_PKG_OFFICIAL_REPO" tag v${blood.version}
          python3 mobile/tools/gather.py
          blood pkg fetch
          mkdir -p $out/bin $out/share/hjem/assets
          build_server() {
            BLOOD_CC=${pkgs.lib.getExe compiler} blood build "$1" --target aarch64-unknown-linux-gnu -o "$out/bin/$2"
          }
          build_server api/hjem hjem-api
          build_server dashboard/server hjem-dashboard
          build_server mcp hjem-mcp
          BLOOD_CC=${pkgs.clang.cc}/bin/clang blood build panel.open_surface -o $out/share/hjem/assets/surface.wasm --target wasm32-unknown-unknown --emit cdylib --opt s
        '';
        installPhase = ''
          cp --no-preserve=mode ${
            pkgs.callPackage ./browser-host.nix { inherit blood; }
          }/* $out/share/hjem/assets/
          cp --no-preserve=mode dashboard/web/* $out/share/hjem/assets/
        '';
      };
    };
}
