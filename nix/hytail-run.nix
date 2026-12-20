# Temporary NixOS runtime shell for a prebuilt (non-Nix) HyTail Linux binary.
# Usage: nix-shell nix/hytail-run.nix --run '/path/to/hytail gui'
# This does not fix a missing ELF interpreter or an incompatible glibc.
{ pkgs ? import <nixpkgs> {} }:
let
  # CPUI draws on the CPU: no OpenGL libraries. It loads the windowing
  # libraries at runtime, and uses fontconfig to find system fonts.
  runtimeLibraries = with pkgs; [
    wayland
    libxkbcommon
    fontconfig
    xorg.libX11
    xorg.libxcb
    xorg.libXcursor
    xorg.libXi
    xorg.libXrandr
    xorg.libXinerama
    xorg.libXext
  ];
in
pkgs.mkShell {
  shellHook = ''
    # CPUI/winit use dlopen for Wayland/X11. nix-ld alone may not add
    # libraries to the process's dlopen search path; LD_LIBRARY_PATH is needed
    # at runtime.
    export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath runtimeLibraries}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
  '';
}
