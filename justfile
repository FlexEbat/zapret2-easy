# Task runner of section 2 of tech.md. Task names are the same in every stack.

# The newest slice whose criteria must have tests. Raise it when a slice starts.
current_slice := "0B"

default: gate

fmt:
    cargo fmt --all --check

fmt-write:
    cargo fmt --all

lint:
    cargo clippy --all-targets --all-features -- -D warnings

types:
    cargo check --all-targets --all-features

test:
    cargo test --all-features

# The drawing code (pages, window loop, tray, theme, process starting) is covered by e2e and manual criteria.
cov:
    cargo llvm-cov --all-features --fail-under-lines 90 --ignore-filename-regex 'src[/\\](ui|app|tray|main|icon|theme|runner)([/\\.]|$)'

docs:
    cargo run --bin check-docs

criteria:
    cargo run --bin check-criteria -- --through {{current_slice}}

# Reads the message from a file, as the commit-msg hook passes it.
commit file=".git/COMMIT_EDITMSG":
    cargo run --bin check-commit-msg -- {{file}}

build:
    cargo build --release --locked

e2e:
    cargo test --test e2e --release

mut:
    cargo mutants

audit:
    cargo audit
    cargo deny check

secrets:
    gitleaks detect

hooks:
    lefthook install

gate: fmt lint types docs criteria cov

gate-full: gate build e2e
