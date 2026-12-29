set -eu
version=$(target/release/rewrite-in-blood --version | cut -d' ' -f2)
name=rewrite-in-blood-$version-$(uname -m)-linux
mkdir -p dist
tmp=$(mktemp -d)
mkdir "$tmp/$name"
cp LICENSE README.md target/release/rewrite-in-blood "$tmp/$name/"
mkdir -p "$tmp/$name/docs" "$tmp/$name/tests/bridge"
cp docs/bridge.md "$tmp/$name/docs/"
mkdir -p "$tmp/$name/docs/evidence"
cp docs/evidence/bridge.json "$tmp/$name/docs/evidence/"
cp tests/bridge/transcript.py "$tmp/$name/tests/bridge/"
cp upstream/anomaly/LICENSE "$tmp/$name/ANOMALY-LICENSE"
for donor in corpus/*/source/LICENSE; do
  id=$(basename "$(dirname "$(dirname "$donor")")")
  cp "$donor" "$tmp/$name/$id-LICENSE"
done
tar -C "$tmp" -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" >"$name.tar.gz.sha256" && sha256sum -c "$name.tar.gz.sha256")
mkdir "$tmp/unpacked"
tar xf "dist/$name.tar.gz" -C "$tmp/unpacked"
"$tmp/unpacked/$name/rewrite-in-blood" validate >"$tmp/archive"
cargo package --locked --allow-dirty
cargo build --locked --manifest-path "target/package/rewrite-in-blood-$version/Cargo.toml"
"target/package/rewrite-in-blood-$version/target/debug/rewrite-in-blood" validate >"$tmp/crate"
diff "$tmp/archive" "$tmp/crate"
cat "$tmp/archive"
