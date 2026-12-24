{
  description = "WuWa Bridge - play Wuthering Waves (Android) on a PC with keyboard and mouse";

  inputs.nixpkgs.url = "nixpkgs";

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      # Libraries that must be present at runtime (dynamically loaded by winit/glutin and linked by SDL3).
      runtimeLibs =
        pkgs:
        with pkgs;
        [
          sdl3
          libglvnd
          wayland
          libxkbcommon
          fontconfig
          freetype
        ];

      wuwaBridge =
        pkgs:
        pkgs.rustPlatform.buildRustPackage {
          pname = "wuwa-bridge";
          version = "0.1.0";
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./build.rs
              ./src
            ];
          };
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = with pkgs; [
            pkg-config
            makeWrapper
          ];
          buildInputs = runtimeLibs pkgs;
          postInstall = ''
            for bin in wuwa-bridge wuwa-probe; do
              if [ -e "$out/bin/$bin" ]; then
                wrapProgram "$out/bin/$bin" \
                  --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath (runtimeLibs pkgs)}"
              fi
            done
          '';
          meta = {
            description = "Keyboard and mouse to virtual gamepad bridge for Wuthering Waves running on Android via scrcpy";
            license = pkgs.lib.licenses.mit;
            mainProgram = "wuwa-bridge";
            platforms = pkgs.lib.platforms.linux;
          };
        };
    in
    {
      packages = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = wuwaBridge pkgs;
        }
      );

      apps = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = {
            type = "app";
            program = "${wuwaBridge pkgs}/bin/wuwa-bridge";
          };
        }
      );

      devShells = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = pkgs.mkShell {
            packages =
              (runtimeLibs pkgs)
              ++ (with pkgs; [
                rustc
                cargo
                rustfmt
                clippy
                rust-analyzer
                pkg-config
                gcc
                scrcpy
                android-tools
              ]);
            shellHook = ''
              echo "WuWa Bridge dev shell"
              echo "  cargo build            # builds wuwa-bridge (GUI) and wuwa-probe"
              echo "  cargo test             # unit tests (no device access needed)"
              echo "  cargo clippy --all-targets"
              echo "  ./target/debug/wuwa-probe --help"
              echo "  ./target/debug/wuwa-bridge"
            '';
          };
        }
      );

      formatter = nixpkgs.lib.genAttrs systems (
        system: (import nixpkgs { inherit system; }).nixfmt-rfc-style
      );
    };
}
