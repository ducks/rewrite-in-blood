set -eu
root=$PWD
tmp=$(mktemp -d)
cp "${BIN:-target/debug/rewrite-in-blood}" "$tmp/tool"
cd "$tmp"
run(){ PATH= ./tool "$@"; }
run validate
run tree >tree
run context rib-port --with rib-services >context
for x in extract retain; do
 src="$root/examples/$x"
 sha256sum "$src"/* >before
 run init --source "$src" --from python --output "$x"
 if run init --source "$src" --from python --output "$x"; then exit 1; fi
 run assess "$x" --review "$src/review.json" >assessment
 grep "decision.*$x" assessment
 run status "$x" >status
 run next "$x" >next
 run report "$x" >report
 run validate "$x"
 sha256sum -c before
done
echo "$tmp"
