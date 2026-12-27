# Adapted from ducks/bloodwork eb961246, MIT, Copyright (c) 2026 Jake Goldsborough. See LICENSE.
{
  runCommand,
  stdenv,
  fetchurl,
  autoPatchelfHook,
  makeWrapper,
  clang,
  lld,
}:
let
  assets = {
    x86_64-linux = [
      "linux-x86_64"
      "22bc7b4896607dfc0d69dab91db54416b94367b81646e77d12054f682866ec9a"
    ];
    aarch64-linux = [
      "linux-arm64"
      "d91624e00ac7560d213b17b6e0e44bd147710971a15a4fbd6985bf6efb506d7e"
    ];
    aarch64-darwin = [
      "macos-arm64"
      "f211878a859e2c230a952092a10b07979783afc18d68ab321f4ea927c3e34355"
    ];
  };
  asset = assets.${stdenv.hostPlatform.system};
  binary = stdenv.mkDerivation rec {
    pname = "blood";
    version = "0.0.23";
    src = fetchurl {
      url = "https://github.com/anomalyco/blood/releases/download/v${version}/blood-${version}-${builtins.head asset}.tar.gz";
      sha256 = builtins.elemAt asset 1;
    };
    sourceRoot = ".";
    nativeBuildInputs = [
      makeWrapper
    ]
    ++ (if stdenv.hostPlatform.isLinux then [ autoPatchelfHook ] else [ ]);
    buildInputs = [ stdenv.cc.cc.lib ];
    dontStrip = true;
    installPhase = ''
      mkdir -p $out/{bin,libexec}
      cp -r blood blood-dev share *LICENSE* *NOTICES* $out/libexec/
      makeWrapper $out/libexec/blood $out/bin/blood \
        --set BLOOD_TOOLCHAIN local --set BLOOD_TOOLCHAIN_AUTO 0 --set BLOOD_CALLS off \
        --prefix PATH : ${clang}/bin:${lld}/bin
    '';
  };
  source = fetchurl {
    url = "https://codeload.github.com/anomalyco/blood/tar.gz/f3fc22cb0beab5bef698feaf274a7d472deb61af";
    sha256 = "c60354962c04f70e8a442c07977edf244d5383e2d626469df023f9e4fc55b4f9";
  };
in
runCommand "blood-toolchain-0.0.23" { nativeBuildInputs = [ makeWrapper ]; } ''
  mkdir src
  tar xf ${source} --strip-components=1 -C src
  cd src
  export HOME=$TMPDIR BLOOD_CACHE_DIR=$TMPDIR/cache
  mkdir -p $out/bin
  BLOOD_STD_STORE=0 ${binary}/bin/blood build --std-store $out/std-store
  makeWrapper ${binary}/bin/blood $out/bin/blood --set BLOOD_STD_STORE $out/std-store \
    --set BLOOD_WASM_LD ${lld}/bin/wasm-ld \
    --run 'case "$*" in *wasm32-*) export BLOOD_CC=${clang.cc}/bin/clang ;; *) export BLOOD_CC=${clang}/bin/clang ;; esac'
''
