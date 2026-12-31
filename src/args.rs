//! Argumenty příkazové řádky.

use crate::ai::CHARACTERS;
use crate::lang::Lang;
use std::ops::RangeInclusive;

const CHIPS: RangeInclusive<u32> = 1_000..=100_000;
const OPPONENTS: RangeInclusive<u32> = 1..=CHARACTERS.len() as u32;

/// Nastavení, se kterým začíná každá nová hra.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Setup {
    /// Kolik žetonů dostane každý hráč na začátku.
    pub chips: u32,
    pub opponents: u32,
}

impl Default for Setup {
    fn default() -> Self {
        Setup { chips: 5_000, opponents: *OPPONENTS.end() }
    }
}

#[derive(PartialEq, Eq, Debug)]
pub enum Command {
    Play(Setup),
    Version,
}

/// Chyba je hotový text pro uživatele. Hodnota smí být i za rovnítkem.
pub fn parse(args: impl IntoIterator<Item = String>, lang: Lang) -> Result<Command, String> {
    let mut setup = Setup::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let (name, inline) = match arg.split_once('=') {
            Some((name, value)) => (name, Some(value.to_string())),
            None => (arg.as_str(), None),
        };
        match name {
            "--version" if inline.is_none() => return Ok(Command::Version),
            "--chips" => setup.chips = number(name, inline.or_else(|| args.next()), CHIPS, lang)?,
            "--players" => {
                setup.opponents = number(name, inline.or_else(|| args.next()), OPPONENTS, lang)?;
            }
            _ => return Err(format!("{}: {arg}", lang.tr("neznámý argument", "unknown argument"))),
        }
    }
    Ok(Command::Play(setup))
}

fn number(
    name: &str,
    value: Option<String>,
    range: RangeInclusive<u32>,
    lang: Lang,
) -> Result<u32, String> {
    value.and_then(|v| v.parse().ok()).filter(|n| range.contains(n)).ok_or_else(|| {
        let (from, to) = range.into_inner();
        lang.tr(
            format!("{name} potřebuje celé číslo od {from} do {to}"),
            format!("{name} needs a whole number from {from} to {to}"),
        )
    })
}

pub fn usage(lang: Lang) -> String {
    let Setup { chips, opponents } = Setup::default();
    let (chips_min, chips_max) = CHIPS.into_inner();
    let (min, max) = OPPONENTS.into_inner();
    lang.tr(
        format!(
            "Použití: term-holdem [--chips N] [--players N] [--version]\n\
             \n  --chips N    žetony každého hráče na začátku, {chips_min} až {chips_max} (výchozí {chips})\
             \n  --players N  počet soupeřů, {min} až {max} (výchozí {opponents})\
             \n  --version    vypíše verzi"
        ),
        format!(
            "Usage: term-holdem [--chips N] [--players N] [--version]\n\
             \n  --chips N    starting chips of each player, {chips_min} to {chips_max} (default {chips})\
             \n  --players N  number of opponents, {min} to {max} (default {opponents})\
             \n  --version    print the version"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(line: &str) -> Result<Command, String> {
        parse(line.split_whitespace().map(String::from), Lang::Cs)
    }

    fn play(chips: u32, opponents: u32) -> Result<Command, String> {
        Ok(Command::Play(Setup { chips, opponents }))
    }

    #[test]
    fn valid_arguments() {
        assert_eq!(run(""), play(5_000, 5));
        assert_eq!(run("--chips 1000 --players 1"), play(1_000, 1));
        assert_eq!(run("--players=5 --chips=100000"), play(100_000, 5));
        assert_eq!(run("--version"), Ok(Command::Version));
    }

    #[test]
    fn invalid_arguments() {
        for line in [
            "--chips", "--chips 999", "--chips 100001", "--chips -5", "--chips abc", "--chips=",
            "--players 0", "--players 6", "--players", "--version=1", "--foo", "5",
        ] {
            assert!(run(line).is_err(), "{line}");
        }
    }
}
