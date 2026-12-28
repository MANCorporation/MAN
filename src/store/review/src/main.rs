//! satchel-review: the owner of the Satchel Store looks at apps and lets them in, or not.
//! satchel-review --publish PARCEL | --front FRONT.json | --take-out ID [WHY]: the same by hand.
mod shelf;
mod window;

use satchel_format::{Problem, Result};
use shelf::Shelf;

fn by_hand(args: &[&str]) -> Result<bool> {
    let read = |p: &str| std::fs::read(p).map_err(|e| Problem::new(format!("{p}: {e}"), "Check the name."));
    let c = match args {
        ["--publish", file] => {
            let s = Shelf::open()?;
            s.publish(&satchel_store::Parcel::read(&read(file)?[..])?)?
        }
        ["--front", file] => {
            let s = Shelf::open()?;
            let mut c = s.list()?;
            c.front = serde_json::from_slice(&read(file)?).map_err(|e| Problem::new(format!("{file}: {e}"), "Compare it with the old one."))?;
            s.save(c, "Front page")?
        }
        ["--take-out", id, why @ ..] => Shelf::open()?.take_out(id, why.first().copied())?,
        _ => return Ok(false),
    };
    println!("list {} with {} apps", c.serial, c.apps.len());
    Ok(true)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match by_hand(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        Ok(true) => {}
        Ok(false) => window::run(),
        Err(p) => {
            eprintln!("{p}");
            std::process::exit(1);
        }
    }
}
