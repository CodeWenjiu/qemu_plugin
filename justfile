set shell := ["nu", "-c"]
build:
    @cargo build --release

test:
    @qemu-x86_64 --plugin ./target/release/libplugin.so /bin/ls

run:
    @cargo run --release
