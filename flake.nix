{
 inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
 outputs = {self,nixpkgs}: let
   system = "x86_64-linux";
   p = nixpkgs.legacyPackages.${system};
   tools = with p; [cargo rustc rustfmt clippy python3 gcc gnumake];
   blood = p.callPackage ./nix/blood.nix {};
   cli = p.rustPlatform.buildRustPackage {
     pname = "rewrite-in-blood";
     version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;
     src = p.lib.cleanSourceWith {src=./.;filter = path: type: !(builtins.elem (baseNameOf path) ["target" "dist" "result" ".git"]);};
     cargoLock.lockFile = ./Cargo.lock;
     meta.mainProgram = "rewrite-in-blood";
     postCheck = "target/*/release/rewrite-in-blood validate";
   };
 in {
   packages.${system}.default = cli;
   checks.${system}.cli = cli;
   devShells.${system} = { full = p.mkShell { packages = tools ++ [blood p.go]; };
   default = p.mkShell { packages = tools; }; };
 };
}
