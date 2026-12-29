{
  description = "zeqoncontrol — tactile PipeWire audio mixer, codec switcher, VC guard & 10-band EQ";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
    in {
      packages = forAllSystems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          runtimeLibs = with pkgs; [
            libGL
            libxkbcommon
            wayland
            xorg.libX11
            xorg.libXcursor
            xorg.libXi
            xorg.libXrandr
          ];
          runtimeTools = with pkgs; [
            pipewire
            wireplumber
            pulseaudio
            systemd
          ];
        in {
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "zeqoncontrol";
            version = "0.1.0";
            src = ./.;
            cargoLock.lockFile = ./Cargo.lock;

            nativeBuildInputs = with pkgs; [
              pkg-config
              makeWrapper
            ];
            buildInputs = runtimeLibs;

            postInstall = ''
              install -Dm644 assets/zeqoncontrol.desktop $out/share/applications/zeqoncontrol.desktop
              install -Dm644 assets/zeqoncontrol.svg $out/share/icons/hicolor/scalable/apps/zeqoncontrol.svg
              for s in 32 48 64 128 256 512; do
                install -Dm644 assets/icons/zeqoncontrol-''${s}.png $out/share/icons/hicolor/''${s}x''${s}/apps/zeqoncontrol.png
              done
              wrapProgram $out/bin/zeqoncontrol \
                --prefix LD_LIBRARY_PATH : "${pkgs.lib.makeLibraryPath runtimeLibs}" \
                --prefix PATH : "${pkgs.lib.makeBinPath runtimeTools}"
            '';

            meta = with pkgs.lib; {
              description = "Tactile PipeWire audio mixer, codec switcher, VC guard & 10-band EQ";
              platforms = platforms.linux;
            };
          };
        });

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/zeqoncontrol";
        };
      });
    };
}
