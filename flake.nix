{
  description = "content-addressed packages";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;

      manifest = lib.importTOML ./Cargo.toml;

      systems = lib.intersectLists lib.systems.flakeExposed [
        "aarch64-darwin"
        "aarch64-linux"
        "x86_64-darwin"
        "x86_64-linux"
      ];

      forAllSystems = f: lib.genAttrs systems (system: f system nixpkgs.legacyPackages.${system});

      rust = pkgs: pkgs.rustPackages_1_100;

      build = pkgs: pkgs.callPackage package { inherit (rust pkgs) rustPlatform; };

      package =
        {
          aws-lc,
          cacert,
          file,
          installShellFiles,
          lib,
          pkg-config,
          rustPlatform,
          stdenv,
        }:
        rustPlatform.buildRustPackage {
          pname = manifest.package.name;
          version = manifest.package.version;

          src = lib.fileset.toSource {
            root = ./.;
            fileset = lib.fileset.unions [
              ./Cargo.lock
              ./Cargo.toml
              ./README.md
              ./book/src
              ./completions
              ./crates
              ./filepack.magic
              ./filepack.yaml
              ./src
              ./static
              ./templates
              ./tests
            ];
          };

          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = [
            installShellFiles
            pkg-config
          ];

          buildInputs = [ aws-lc ];

          nativeCheckInputs = [
            cacert
            file
          ];

          checkType = "debug";

          __darwinAllowLocalNetworking = true;

          postInstall =
            lib.optionalString (stdenv.buildPlatform.canExecute stdenv.hostPlatform) ''
              $out/bin/filepack man > filepack.1
              installManPage filepack.1
            ''
            + ''
              installShellCompletion --cmd filepack \
                --bash completions/filepack.bash \
                --fish completions/filepack.fish \
                --zsh completions/filepack.zsh
            '';

          meta = {
            description = manifest.package.description;
            homepage = manifest.workspace.package.homepage;
            license = lib.licenses.cc0;
            mainProgram = "filepack";
          };
        };
    in
    {
      packages = forAllSystems (
        system: pkgs: rec {
          default = filepack;
          filepack = build pkgs;
        }
      );

      overlays.default = final: prev: {
        filepack = build final;
      };

      checks = forAllSystems (
        system: pkgs: {
          filepack = self.packages.${system}.filepack.overrideAttrs {
            CARGO_PROFILE_DEV_DEBUG = 0;
            dontBuild = true;
            installPhase = "touch $out";
          };
        }
      );

      devShells = forAllSystems (
        system: pkgs: {
          default = pkgs.mkShell {
            inputsFrom = [ self.packages.${system}.filepack ];

            packages = [
              (rust pkgs).clippy
              (rust pkgs).rustfmt
              pkgs.cargo-watch
              pkgs.just
              pkgs.mdbook
              pkgs.ripgrep
              pkgs.rumdl
              pkgs.rust-analyzer
            ];
          };
        }
      );
    };
}
