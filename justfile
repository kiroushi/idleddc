name := 'idleddc'
appid := 'io.github.kiroushi.idleddc'
rootdir := ''
prefix := '/usr'
base := absolute_path(clean(rootdir / prefix))
cargo-target-dir := env('CARGO_TARGET_DIR', 'target')

default: build-release

build-debug *args:
    cargo build --locked {{args}}

build-release *args:
    cargo build --release --locked {{args}}

check *args:
    cargo clippy --locked --all-targets {{args}} -- -D warnings

check-json: (check '--message-format=json')

test *args:
    cargo test --locked {{args}}

run *args:
    cargo run --locked -- {{args}}

clean:
    cargo clean

clean-dist: clean
    rm -f vendor.tar

# Keep the user's .cargo configuration untouched.
vendor:
    #!/usr/bin/env bash
    set -euo pipefail
    src="$PWD"
    tmp=$(mktemp -d)
    trap 'rm -rf -- "$tmp"' EXIT
    cd "$tmp"
    mkdir .cargo
    cargo vendor --locked --manifest-path "$src/Cargo.toml" > .cargo/config.toml
    tar -cf "$src/vendor.tar" .cargo/config.toml vendor

vendor-extract:
    mkdir -p target/vendored
    tar -xf vendor.tar -C target/vendored

build-vendored *args: vendor-extract
    cargo --config target/vendored/.cargo/config.toml build --release --frozen {{args}}

# Stage system-wide files under rootdir without embedding the staging path.
install:
    install -Dm755 "{{cargo-target-dir}}/release/{{name}}" "{{base}}/bin/{{name}}"
    install -Dm644 LICENSE "{{base}}/share/licenses/{{name}}/LICENSE"
    install -Dm644 README.md "{{base}}/share/doc/{{name}}/README.md"
    install -Dm644 "packaging/{{appid}}.metainfo.xml" "{{base}}/share/metainfo/{{appid}}.metainfo.xml"
    install -Dm644 packaging/idleddc@.service "{{base}}/lib/systemd/user/idleddc@.service"
    sed -i 's|^ExecStart=%h/.local/bin/|ExecStart={{prefix}}/bin/|' "{{base}}/lib/systemd/user/idleddc@.service"

uninstall:
    rm -f "{{base}}/bin/{{name}}" "{{base}}/lib/systemd/user/idleddc@.service" "{{base}}/share/licenses/{{name}}/LICENSE" "{{base}}/share/doc/{{name}}/README.md" "{{base}}/share/metainfo/{{appid}}.metainfo.xml"
