#!/bin/sh
# Run shell-tester stages locally.
set -e

usage() {
  cat <<'USAGE'
Run CodeCrafters shell-tester stages locally (no network, no submit).

Usage:
  ./regress.sh              every stage before the slug in ./CURRENT
  ./regress.sh SLUG         every stage before SLUG
  ./regress.sh SLUG --with  ...including SLUG
  ./regress.sh --list       numbered stage list (slug, test name, section)
  ./regress.sh --help       this message

Env:
  SKIP="a b c"   stages to skip entirely (default: ei0, which needs root)

CURRENT is just a file holding one slug: the stage you're working on now.
Stages before it are your regression suite. Change it with: echo SLUG > CURRENT
USAGE
}

case "$1" in -h|--help) usage; exit 0;; esac
TESTER_DIR=$HOME/projects/rust_learning/shell-tester
export TESTER_DIR
TESTER=$TESTER_DIR/dist/main.out

# Stage slugs in course order (from shell-tester internal/tester_definition.go).
SLUGS="oo8 cz2 ff0 pn5 iz3 ez5 mg5 ip1 ei0 ra6 gq9 gp4 ni6 tg6 yt5 le5 gu3 qj0 \
jv1 vz4 el9 un3 qp2 gm9 qm8 gy5 wh6 wt6 zv2 ue6 lc6 vs5 no5 jp8 bf8 \
ne7 oi7 wl6 pm5 qf1 zi0 nr7 ep2 xz3 tz2 af3 at7 si2 jd6 dk5 ma9 rq2 bv8 fy4 \
br6 ny9 xk3 bq4 yf5 ag6 rh7 vq0 dm2 za2 in3 sx3 zp4 kz7 jv2 ji0 oa2 kv5 db8 ge9 br2 my0"

# Stages needing root (they rename binaries in /usr/bin); skipped locally by default.
SKIP=${SKIP-"ei0"}

if [ "$1" = "--list" ]; then
  awk '/^\t\t\/\//{sec=substr($0,5)} /Slug:/{gsub(/[",]/,"",$2); slug=$2} /TestFunc:/{gsub(/,/,"",$2); n++; printf "%3d  %-5s %-26s %s\n", n, slug, $2, sec}' \
    "$TESTER_DIR/internal/tester_definition.go"
  echo; echo "CURRENT = $(cat CURRENT 2>/dev/null)"
  exit 0
fi

CUTOFF=${1:-$(cat CURRENT 2>/dev/null)}
[ -n "$CUTOFF" ] || { echo "no cutoff: pass a slug or create a CURRENT file"; exit 1; }

json="["; n=0; sep=""
for s in $SLUGS; do
  if [ "$s" = "$CUTOFF" ]; then
    [ "$2" = "--with" ] || break
  fi
  case " $SKIP " in *" $s "*) [ "$s" = "$CUTOFF" ] && break; continue;; esac
  n=$((n+1))
  json="$json$sep{\"slug\":\"$s\",\"tester_log_prefix\":\"stage-$n\",\"title\":\"Stage #$n ($s)\"}"
  sep=","
  [ "$s" = "$CUTOFF" ] && break
done
json="$json]"

[ "$n" -gt 0 ] || { echo "cutoff '$CUTOFF' not found or is the first stage"; exit 1; }

# Build up front so cargo's output doesn't pollute the shell's stdout during tests
# (CodeCrafters runs compile and run as separate steps; this mirrors that).
BIN=/tmp/codecrafters-build-shell-rust/release/codecrafters-shell
cargo build --release --target-dir=/tmp/codecrafters-build-shell-rust --manifest-path Cargo.toml

# Tester needs a dir with your_program.sh + codecrafters.yml; give it a run-only one.
RUN=$(mktemp -d)
trap 'rm -rf "$RUN"' EXIT
cp codecrafters.yml "$RUN/"
printf '#!/bin/sh\nexec %s "$@"\n' "$BIN" > "$RUN/your_program.sh"
chmod +x "$RUN/your_program.sh"

echo "Running $n stage(s) up to $CUTOFF..."
CODECRAFTERS_REPOSITORY_DIR="$RUN" CODECRAFTERS_SUBMISSION_DIR="$RUN" \
  CODECRAFTERS_TEST_CASES_JSON="$json" "$TESTER"
