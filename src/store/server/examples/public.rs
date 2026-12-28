//! Prints the public half of a key file: cargo run --example public FILE
fn main() {
    let b = std::fs::read(std::env::args().nth(1).expect("a key file")).unwrap();
    println!("{}", satchel_store::hex(satchel_store::SigningKey::from_bytes(&b.try_into().expect("32 bytes")).verifying_key().as_bytes()));
}
