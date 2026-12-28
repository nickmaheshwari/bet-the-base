// The web build's audio (macroquad's quad-snd) calls functions that the page's JS loader supplies at
// runtime, so the wasm linker must leave them as imports instead of failing on them.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32") {
        println!("cargo:rustc-link-arg=--allow-undefined");
    }
}
