# Mailbox built from source against the Qt of nixpkgs. Nix updates it, so the build has no
# Velopack updater (docs/release.md, "For distribution packagers").
{
  lib,
  rustPlatform,
  symlinkJoin,
  writeShellScriptBin,
  writeText,
  pkg-config,
  qt6,
  icu,
  fontconfig,
  freetype,
  libGL,
  libxkbcommon,
  wayland,
  dbus,
  version ? "0.0.0-nix",
}:

let
  qtModules = with qt6; [
    qtbase
    qtdeclarative
    qtwayland
    qtwebengine # Qt PDF
    qtmultimedia
    qtshadertools
    qtsvg
    qtimageformats
  ];
  # cxx-qt and the build scripts find every module and tool through one qmake (its libraries, .prl
  # files, headers and host tools). Nix keeps each module in its own prefix, so the build gets one
  # tree that holds them all and a qmake that reports it.
  qtTree = symlinkJoin {
    name = "mailbox-qt-${qt6.qtbase.version}";
    paths = qtModules;
  };
  qtConf = writeText "qt.conf" ''
    [Paths]
    Prefix=${qtTree}
  '';
  qmake = writeShellScriptBin "qmake" ''exec ${qt6.qtbase}/bin/qmake -qtconf ${qtConf} "$@"'';
in
rustPlatform.buildRustPackage {
  pname = "mailbox";
  inherit version;

  src = lib.fileset.toSource {
    root = ../.;
    fileset = lib.fileset.unions [
      ../Cargo.toml
      ../Cargo.lock
      ../.cargo
      ../crates
      ../LICENSE
    ];
  };
  cargoLock.lockFile = ../Cargo.lock;

  cargoBuildFlags = [
    "-p"
    "mailbox"
    "--bin"
    "mailbox"
  ];
  buildNoDefaultFeatures = true;
  doCheck = false;

  nativeBuildInputs = [
    pkg-config
    qt6.wrapQtAppsHook
  ];
  buildInputs = qtModules ++ [
    icu
    fontconfig
    freetype
    libGL
    libxkbcommon
    wayland
    dbus
  ];

  env = {
    MAILBOX_VERSION = version;
    # The Microsoft sign-in client of the release builds (crates/auth/build.rs): an application
    # ID, public by design (a public client with no secret). The Google client has a secret, and
    # secrets stay out of the repo (OWASP ASVS), so Gmail here signs in with the person's own
    # client (docs/install.md, "Nix").
    MAILBOX_MICROSOFT_CLIENT_ID = "68589adb-2028-4f73-8ea5-a3f38cf4715e";
    MAILBOX_UPDATE_EXPLANATION = "Mailbox came from Nix. Update it with Nix: nix profile upgrade, or update your flake inputs.";
    # .cargo/config.toml names sccache for local builds.
    RUSTC_WRAPPER = "";
    CARGO_BUILD_RUSTC_WRAPPER = "";
  };

  # Qt's setup hook sets QMAKE to qtbase's own qmake, which reports only qtbase.
  preBuild = ''
    export QMAKE=${qmake}/bin/qmake
  '';

  postInstall = ''
    data=crates/desktop/data
    install -Dm644 $data/email.mailbox.Mailbox.desktop -t $out/share/applications
    install -Dm644 $data/email.mailbox.Mailbox.metainfo.xml -t $out/share/metainfo
    install -d $out/share/icons
    cp -r $data/icons/hicolor $out/share/icons/
    install -d $out/share/dbus-1/services
    printf '[D-BUS Service]\nName=email.mailbox.Mailbox\nExec=%s --background\n' \
      $out/bin/mailbox > $out/share/dbus-1/services/email.mailbox.Mailbox.service
  '';

  meta = {
    description = "Hyper fast email client for the modern human, written in Rust";
    homepage = "https://mailbox.email";
    license = lib.licenses.gpl3Plus;
    mainProgram = "mailbox";
    platforms = lib.platforms.linux;
  };
}
