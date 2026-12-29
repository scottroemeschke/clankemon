{
  description = "Your work with an AI coding agent hatches creatures on your desktop, and you collect them";

  # It has to have the Rust from rust-toolchain.toml. The stable channel is often too old.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      system = "x86_64-linux";
    in
    {
      packages.${system}.default = nixpkgs.legacyPackages.${system}.callPackage ./nix/package.nix {
        src = self;
        commit = self.shortRev or self.dirtyShortRev or "unknown commit";
      };
    };
}
