# Task runner of section 2 of tech.md. Before slice 0B the gate is fmt, lint, types, test.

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

build:
    cargo build --release --locked

gate: fmt lint types test

gate-full: gate build
