//! The phones that the user disconnected. `up` does not connect them again automatically.
//!
//! `up` and `disconnect` are different processes, so a file keeps the list.

use std::{collections::BTreeMap, fs, io::ErrorKind, net::Ipv4Addr, path::PathBuf};

use anyhow::Result;

use crate::passphrase;

/// The address and the name of each phone. The name is empty if the tool does not know it.
pub type Phones = BTreeMap<Ipv4Addr, String>;

pub fn load() -> Result<Phones> {
    match fs::read_to_string(file()?) {
        Ok(text) => Ok(parse(&text)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Phones::new()),
        Err(e) => Err(e.into()),
    }
}

pub fn save(phones: &Phones) -> Result<()> {
    fs::create_dir_all(passphrase::dir()?)?;
    fs::write(file()?, to_text(phones))?;
    Ok(())
}

fn file() -> Result<PathBuf> {
    Ok(passphrase::dir()?.join("disconnected.txt"))
}

/// One phone on each line. A name has no control characters, so it cannot contain a tab.
fn to_text(phones: &Phones) -> String {
    phones
        .iter()
        .map(|(ip, name)| format!("{ip}\t{name}\n"))
        .collect()
}

fn parse(text: &str) -> Phones {
    text.lines()
        .filter_map(|line| {
            let (ip, name) = line.split_once('\t')?;
            Some((ip.parse().ok()?, name.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_text_that_it_writes() {
        let phones = Phones::from([
            (Ipv4Addr::new(192, 168, 137, 20), "My phone".into()),
            (Ipv4Addr::new(192, 168, 137, 21), String::new()),
        ]);
        assert_eq!(parse(&to_text(&phones)), phones);
        assert_eq!(parse("not correct\n\n"), Phones::new());
    }
}
