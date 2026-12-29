fn main() {
    println!(
        "Nomatod {} powered by {}",
        env!("CARGO_PKG_VERSION"),
        syringa_p::ENGINE_NAME
    );
}
