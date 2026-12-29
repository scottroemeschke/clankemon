# What scripts/linux-install.sh does, for Nix.
{
  lib,
  rustPlatform,
  makeDesktopItem,
  pkg-config,
  alsa-lib,
  aws-lc,
  fontconfig,
  freetype,
  libGL,
  libpulseaudio,
  libx11,
  libxcb,
  libxkbcommon,
  vulkan-loader,
  wayland,
  src,
  commit,
}:
let
  entry = makeDesktopItem {
    name = "clankemon";
    desktopName = "Clankemon";
    comment = "Your work with an AI coding agent hatches creatures that you collect";
    exec = "clankemon";
    icon = "clankemon";
    categories = [ "Development" ];
    keywords = [
      "agent"
      "creature"
      "companion"
    ];
    startupNotify = false;
    startupWMClass = "clankemon";
  };
  # It opens these while it runs, so the linker doesn't know about them.
  opened = [
    alsa-lib
    libGL
    libpulseaudio
    libx11
    libxcb
    libxkbcommon
    vulkan-loader
    wayland
  ];
in
rustPlatform.buildRustPackage {
  pname = "clankemon";
  version = (lib.importTOML ../Cargo.toml).workspace.package.version;
  inherit src;

  cargoLock.lockFile = ../Cargo.lock;
  cargoBuildFlags = [
    "--package=clankemon"
    "--package=clankemon-hook"
  ];
  # `just check` runs the tests.
  doCheck = false;

  env.CLANKEMON_COMMIT = commit;

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [
    # Nixpkgs doesn't let `aws-lc-sys` build its own.
    aws-lc
    fontconfig
    freetype
    libxcb
    libxkbcommon
  ];

  postInstall = ''
    for size in 16 32 192; do
      install -D -m 644 crates/clankemon/icon/favicon-$size.png \
        $out/share/icons/hicolor/''${size}x$size/apps/clankemon.png
    done
    install -D -m 644 crates/clankemon/icon/icon.svg $out/share/icons/hicolor/scalable/apps/clankemon.svg
    install -D -m 644 -t $out/share/applications ${entry}/share/applications/clankemon.desktop
  '';

  # It comes last, because Nix removes the folders that the linker doesn't need.
  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath opened} $out/bin/clankemon
  '';

  meta = {
    description = "Your work with an AI coding agent hatches creatures on your desktop, and you collect them";
    homepage = "https://clankemon.dev";
    license = lib.licenses.mit;
    mainProgram = "clankemon";
    platforms = [ "x86_64-linux" ];
  };
}
