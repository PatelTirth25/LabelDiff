{
  description = "LabelDiff development shell";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";

  outputs =
    { nixpkgs, ... }:
    {
      devShells = nixpkgs.lib.genAttrs [
        "x86_64-linux"
        "aarch64-linux"
        "aarch64-darwin"
      ] (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              rustfmt
              clippy
              python313
              uv
              nodejs_24
              pnpm
              postgresql_17
              gnumake
              pkg-config
              openssl
              curl
              docker-client
              docker-compose
            ];

            shellHook = ''
              # Cargo prioritizes its home bin directory unless it is already on PATH.
              export PATH="$PATH:''${CARGO_HOME:-$HOME/.cargo}/bin"

              # Use an available rootless socket for the default Docker context.
              if [ -n "''${XDG_RUNTIME_DIR:-}" ] && [ -S "$XDG_RUNTIME_DIR/docker.sock" ] \
                && [ ! -S /var/run/docker.sock ] && [ -z "''${DOCKER_HOST:-}" ] \
                && [ -z "''${DOCKER_CONTEXT:-}" ] && [ "$(docker context show 2>/dev/null)" = default ]; then
                export DOCKER_HOST="unix://$XDG_RUNTIME_DIR/docker.sock"
              fi
            '';
          };
        }
      );
    };
}
