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
            ];

            # Cargo prioritizes its home bin directory unless it is already on PATH.
            shellHook = ''
              export PATH="$PATH:''${CARGO_HOME:-$HOME/.cargo}/bin"
            '';
          };
        }
      );
    };
}
