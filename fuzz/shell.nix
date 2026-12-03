# A nightly shell for fuzzing and Miri: a nightly toolchain carrying the miri
# and rust-src components (cargo-fuzz needs the `-Z` sanitizer flags stable
# rustc rejects) plus cargo-fuzz itself, via fenix, so no rustup and no nix-ld
# shim are needed. It is exposed as the `fuzz` devShell of the repository
# flake, which pins both nixpkgs and fenix:
#
#   nix develop .#fuzz --command cargo miri test
#   nix develop .#fuzz --command bash -c "cd fuzz && cargo fuzz run program"
{
  nixpkgs ? <nixpkgs>,
  system ? builtins.currentSystem,
  pkgs ? import nixpkgs { inherit system; },
  fenix ? import (fetchTarball "https://github.com/nix-community/fenix/archive/monthly.tar.gz") { },
}:

let
  inherit (pkgs) cargo-fuzz stdenv;

in
pkgs.mkShell {
  packages = [
    (fenix.complete.withComponents [
      "cargo"
      "clippy"
      "miri"
      "rust-src"
      "rustc"
      "rustfmt"
    ])
    cargo-fuzz
  ];

  # The libFuzzer/ASan binary cargo-fuzz builds links libstdc++ dynamically, and
  # NixOS has no global libstdc++.so.6; point the loader at the toolchain's copy.
  shellHook = ''
    export LD_LIBRARY_PATH="${stdenv.cc.cc.lib}/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  '';
}
