# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Purpose of this repo

This is the user's personal Rust **learning** repo for the CodeCrafters "Build Your Own Shell"
challenge. The user solves the stages themselves — **do not write or suggest solution code
unless explicitly asked.** Expected use of Claude here is tooling/setup questions
(how to run tests, cargo/toolchain issues, occasional explanations).

## Commands

- `./your_program.sh` — build (release, target dir `/tmp/codecrafters-build-shell-rust`) and run the shell locally.
- `codecrafters test` — run the current stage's tests remotely, without committing.
- `codecrafters test --previous` — run all previous stages plus the current one.
- `codecrafters submit` — commit + run tests (this is what produces the `codecrafters submit [skip ci]` commits).
- `codecrafters task` — print the current stage instructions.

There are no local test harnesses; tests only run on CodeCrafters' servers against the binary,
and there is no way to select an individual test case — granularity is per-stage
(current stage, or current + all previous).

## Architecture

Everything lives in `src/main.rs` (~600 lines). Pipeline:

`lex()` → `Lexer` (iterator, `TokenState` machine handling quoting/escaping) → `Token`s →
`Parser` (assembles tokens into a command + args + redirections) → `main` REPL loop, which
dispatches via `get_cmd_type` to either a `CmdType` builtin or an external program found by
`find_in_path` (PATH scan + `is_executable`).

`State` carries shell state across the loop.

## Local regression testing

`./regress.sh` runs the open-source [shell-tester](https://github.com/codecrafters-io/shell-tester)
locally — no network, no submit. It runs every stage **up to but not including** the slug in the
`CURRENT` file, so it answers "did my refactor break anything I already solved?" without the
in-progress stage failing and halting the run.

- `./regress.sh` — all stages before `CURRENT`
- `./regress.sh le5` — all stages before `le5`
- `./regress.sh le5 --with` — ...including `le5`
- `SKIP="ei0 xx1" ./regress.sh` — skip stages (default skips `ei0`, which needs root)
- `./regress.sh --list` — numbered slug list with section + test-func names, and the current `CURRENT`

Bump `CURRENT` when you move to a new stage (`echo <slug> > CURRENT`). To find the slug:
`./regress.sh --list`, or run `./regress.sh my0 --with` and the first failing stage is the current one. Slug order lives in the script and mirrors
`shell-tester/internal/tester_definition.go`.

Setup it depends on: Go at `~/.local/go`, tester clone at `~/projects/rust_learning/shell-tester`
(rebuild with `PATH=$HOME/.local/go/bin:$PATH go build -o dist/main.out ./cmd/tester`).
