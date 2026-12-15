watch +args='lcheck':
  cargo watch --clear --exec '{{ args }}'

clippy: (watch 'lclippy --tests --all --all-targets -- --deny warnings')

check: (watch 'lcheck --tests --all --all-targets')

test *args: (watch f'ltest --all --all-targets {{args}}')

lib *args: (watch f'ltest --lib {{args}}')

ci: lint
  cargo ltest --workspace
  cargo lrun --package generate
  mdbook build book

build:
  cargo lbuild

serve: build
  ./target/debug/filepack \
    --unstable \
    serve \
    --address 127.0.0.1 \
    --admin-key master \
    --copyright deploy/copyright.txt \
    --domain localhost \
    --http-port 8000

open:
  open http://localhost:8000

install:
  cargo install --locked --path .

[arg('branch', long)]
deploy branch='master' remote='casey/filepack' domain='filepack.com':
  ssh root@{{domain}} '\
    export DEBIAN_FRONTEND=noninteractive \
    && mkdir -p deploy \
    && apt-get update --yes \
    && apt-get upgrade --yes \
    && apt-get install --yes git rsync'
  rsync -avz deploy/checkout root@{{domain}}:deploy/checkout
  ssh root@{{domain}} 'cd deploy && ./checkout {{branch}} {{remote}} {{domain}}'

log unit='filepack' domain='filepack.com':
  ssh root@{{domain}} 'journalctl -fu {{unit}}'

lint:
  cargo lclippy --workspace --all-targets -- --deny warnings
  ./bin/forbid
  cargo fmt --all -- --check
  rumdl check

fmt:
  cargo fmt --all
  rumdl fmt

favicon-png:
  magick \
    -background none \
    -size 797x920 \
    static/favicon.svg \
    -background '#111111' \
    -gravity center \
    -extent 1024x1024 \
    -depth 8 \
    -strip \
    -define png:exclude-chunks=date,time \
    static/favicon.png

icons:
  ./bin/icons

outdated:
  cargo outdated --workspace --root-deps-only

unused:
  cargo +nightly udeps --workspace

coverage:
  cargo +nightly llvm-cov --branch --html
  open target/llvm-cov/html/index.html

update-changelog:
  echo >> CHANGELOG.md
  git log --pretty='format:- %s' >> CHANGELOG.md

update-contributors:
  changeling update-contributors

doc package='':
  #!/usr/bin/env zsh
  set -euo pipefail
  if [ {{ package }} ]; then
    cargo doc --package {{ package }} --open
  else
    cargo doc --all --open
  fi

tmp:
  rm -rf tmp
  mkdir tmp

publish: tmp
  #!/usr/bin/env bash
  set -euxo pipefail
  git clone git@github.com:casey/filepack.git tmp
  cd tmp
  cargo publish --workspace --dry-run
  VERSION=`bin/version`
  git tag -a $VERSION -m "Release $VERSION"
  git push origin $VERSION
  cargo publish --workspace

test-release-workflow:
  -git tag -d test-release
  -git push origin :test-release
  git tag test-release
  git push origin test-release

shellcheck-install-script:
  shellcheck static/install.sh

test-install-script:
  rm -rf tmp
  static/install.sh --to tmp

list-package:
  cargo package --list --allow-dirty

commit-release:
  git commit --edit --file release-commit-message.txt

test-progress-bar: tmp
  #!/usr/bin/env bash
  head -c 1073741824 /dev/urandom > tmp/data0
  for i in {1..9}; do
    cp tmp/data0 tmp/data$i
  done
  cargo run --release create tmp
  rm tmp/data*

profile:
  cargo flamegraph --test integration --profile dev

languages:
  brew install iso-codes
  jq -r \
    '.["639-3"][] \
    | select(.["alpha_2"] != null) \
    | "(\"\( .["alpha_2"] )\", \"\( .name | gsub(" \\([^)]*\\)"; "") )\"),"' \
    /opt/homebrew/share/iso-codes/json/iso_639-3.json

clear-server:
  rm ~/.filepack/database.redb

book:
  #!/usr/bin/env bash
  set -euo pipefail
  cargo lrun --package generate
  mdbook serve book --open &
  trap 'kill $!' EXIT
  cargo watch --clear --ignore book --ignore Cargo.lock --exec 'lrun --package generate'

invite: build
  ./target/debug/filepack \
    invite \
    --auth master \
    --server localhost:8000 \
    `shuf -n1 /usr/share/dict/words`

create-podman-machine:
  podman machine init --cpus 8 --memory 16384 --now

delete-podman-machine:
  podman machine stop
  podman machine rm

update-flake-lock:
  podman run \
    --env 'NIX_CONFIG=experimental-features = nix-command flakes' \
    --rm \
    --volume "$PWD":/src \
    --workdir /src \
    docker.io/nixos/nix \
    sh -c 'git config --global --add safe.directory /src && nix flake update'

nix-test:
  podman run \
    --env 'NIX_CONFIG=experimental-features = nix-command flakes' \
    --init \
    --privileged \
    --rm \
    --volume "$PWD":/src \
    --workdir /src \
    docker.io/nixos/nix \
    sh -c 'git config --global --add safe.directory /src && \
           exec nix flake check --no-update-lock-file --print-build-logs \
           --option sandbox true --option sandbox-fallback false'
