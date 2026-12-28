//! Fills a test server: rehearse OWNER_KEY_FILE PARCEL…  (SATCHEL_STORE names the server)
use satchel_store::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let owner = SigningKey::from_bytes(&std::fs::read(args.next().unwrap()).unwrap().try_into().unwrap());
    for file in args {
        let bytes = std::fs::read(&file).unwrap();
        ureq::post(format!("{}/publish", client::server())).send(&bytes[..]).expect("sent");
        let w: Waiting = serde_json::from_slice(&client::order(What::Waiting, &owner).unwrap()).unwrap();
        client::order(What::Decide { number: w.apps[0].number, published: true, why: String::new() }, &owner).unwrap();
        let id = w.apps[0].id.clone();
        let said = [(5, "Eva", "I use it every single day. The little cup is lovely!"), (4, "Tomáš", "Works well. A few more kinds would be nice."), (5, "", ""), (5, "Mia", "So calm, so simple. Thank you."), (3, "", "")];
        for (n, (stars, name, text)) in said.iter().enumerate().skip(id.len() % 3) {
            let r = Rating { app: id.clone(), version: "1.0".into(), stars: *stars, name: (*name).into(), text: (*text).into(), time: now() };
            client::send(&r, &SigningKey::from_bytes(&[n as u8 + 50; 32])).unwrap();
        }
        let w: Waiting = serde_json::from_slice(&client::order(What::Waiting, &owner).unwrap()).unwrap();
        // One is left for the owner to read.
        for (_, f) in w.feedback.iter().skip(1) {
            client::order(What::Feedback { number: f.number, show: true }, &owner).unwrap();
        }
    }
}
