# `just` lists these.
default:
    @just --list --unsorted

# everything that must pass before a step counts as done
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy -p clankemon --no-default-features -- -D warnings
    cargo run --quiet -p clankemon-tools -- licenses --check
    cargo test --workspace --quiet

# build it, and show your clankemon. With `--demo 40`, it pretends and saves nothing
clankemon *options:
    cargo build --release -p clankemon -p clankemon-hook
    cargo run --release -p clankemon -- {{options}}

# the server for counts on this computer, with its own database: http://localhost:8790
server: _server
    cd server && pnpm dev

# the website on this computer, with the same headers as at Cloudflare: http://localhost:8791
site: _server
    cd server && pnpm site

# the server's tests, and whether it and the website could be published. Publishes nothing
check-server: _server
    cd server && pnpm check

# publish both to Cloudflare by hand. Only works on a version with a tag
publish: _server
    server/publish.sh

# publish only the website by hand, as it is in this folder
publish-website: _server
    server/publish.sh --website

# publish only the server for the counts by hand, with its database, as it is in this folder
publish-counts: _server
    server/publish.sh --counts

# Cloudflare's own command, in the version that we use: `just cf auth login`
cf *arguments: _server
    cd server && pnpm --silent cf {{arguments}}

_server:
    cd server && pnpm install --frozen-lockfile --silent

# make a version, such as 1.2.0 or 1.2.0-rc.1. It pushes nothing, and says how you do that
release version:
    cargo run --quiet -p clankemon-tools -- release {{version}}

# check from Linux whether everything still compiles for a Mac
check-mac:
    scripts/check-mac.sh

# make the cries whose recipe changed as sound files, for listening to them
cries:
    cargo run -p clankemon-tools -- sounds make
    cargo run -p clankemon-tools -- catalog
