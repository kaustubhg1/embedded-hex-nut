# Build from source

Install Rust, wasm-tools, and SolidCraft CLI, then run these commands from the repository root.

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
cargo +stable build --manifest-path source/Cargo.toml --locked --release --target wasm32-unknown-unknown
wasm-tools component new source/target/wasm32-unknown-unknown/release/embedded_hex_nut.wasm -o embedded-hex-nut/embedded-hex-nut.wasm
solidcraft-cli plugin check embedded-hex-nut
solidcraft-cli plugin test embedded-hex-nut --require-cases
```

Package `plugin.json`, `embedded-hex-nut.wasm`, and the `diagrams/` folder at the root of the install ZIP.
