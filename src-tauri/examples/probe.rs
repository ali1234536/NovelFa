// A local test adapter. This is never linked into the desktop binary.
use std::io::{Read, Write};
fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let mut lib = novelfa::Library::open(std::env::args().nth(1).unwrap().into())?;
    let mut input = Vec::new();
    std::io::stdin().read_to_end(&mut input)?;
    let data = if let Some(name) = std::env::args().nth(2) {
        lib.add(&name, input)?
    } else {
        lib.run(serde_json::from_slice(&input)?)?
    };
    std::io::stdout().write_all(&data)?;
    Ok(())
}
