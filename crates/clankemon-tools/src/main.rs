//! What we need to make Clankemon, and what isn't in the program. Each module is one job.

mod browser;
mod catalog;
mod drawings;
mod everyone;
mod licenses;
mod motifs;
mod music;
mod names;
mod numbers;
mod pictures;
mod release;
mod sounds;
mod text;

use std::{
    env,
    path::{Path, PathBuf},
    process::ExitCode,
};

use anyhow::{Result, bail};

const HELP: &str = "\
cargo run -p clankemon-tools -- <what>

  sounds make [id ...] [--out folder]   the cries as .wav files, to listen to. Without an id, everyone's
  sounds check [id ...]                 what's wrong with a cry, and which three it's closest to
  sounds voices <id ...>                how loud each voice of a cry is, next to the others
  sounds reference [id ...]             after a change that you wanted: what the test of clankemon-sound compares with

  pictures look <svg> <png> [x y width height]   large, on dark, small, and as a shadow. Or only a part, enlarged
  pictures sheet <json> <png>           many drawings with their names: {width, height, columns, items: [{label, svg, at}]}
  pictures readme                       the picture at the top of the README
  pictures share                        what people see when somebody shares the website's address
  pictures icon [png]                   the icon in all its sizes, and a picture to look at them

  motifs list                           one line about how each one looks. Read it before you invent one
  motifs words                          the words that a card can use, and how much room each one has left
  motifs check <id> <file>              does a new card repeat too much?
  motifs claim <id> <file>              the same, and writes it down
  motifs free <id>                      takes one out, such as before it's designed again
  motifs                                what's used too often

  names take <folder> <baby> <grown-up> <last form>    takes three names, if nobody has them yet
  names list                            the names of everybody
  names                                 do two forms have the same name?
  numbers                               gives new ones the next free numbers
  catalog                               makes the page with everybody, docs/clankemon.md

  drawings check <folder>               is everything there, and does it fit together?
  drawings poses <folder> <form> <png>  each joint at both ends, asleep, and with its limb up
  drawings look <folder> <form> <png>   the form in large: normal, asleep, and each switch
  drawings falls <folder> <png> [form ...]   how it lies when it's stuck
  drawings animate <folder> [form ...]  asks an AI model for all movements. `grown:working` is only that one
  drawings moments <folder> <png>       a few moments of each movement
  drawings forms <folder>               only makes the three drawings from the sheet again. The movements stay
  drawings blinks [--repair] [folder ...]    whose eyes are shut for too long

  music clean <file.mp3> ...            takes out everything that isn't sound, such as a title or a cover

  licenses <system> <file>              whose work is in the program for windows, linux or mac, for the file beside it
  licenses --check                      only see if there's a crate whose license isn't fine

  release 1.2.0                         change the version everywhere, commit, and make the tag. Also 1.2.0-rc.1
  release --check v1.2.0                is it a version, on main, and the one in Cargo.toml?
  release --notes v1.2.0                what CHANGELOG.md says about it";

fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn main() -> Result<ExitCode> {
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let is_fine = match args.as_slice() {
        ["sounds", what, rest @ ..] => sounds::run(what, rest)?,
        ["pictures", what, rest @ ..] => pictures::run(what, rest).map(|()| true)?,
        ["motifs", rest @ ..] => motifs::run(rest).map(|()| true)?,
        ["names", rest @ ..] => names::run(rest).map(|()| true)?,
        ["numbers", rest @ ..] => numbers::run(rest).map(|()| true)?,
        ["catalog", rest @ ..] => catalog::run(rest).map(|()| true)?,
        ["music", rest @ ..] => music::run(rest).map(|()| true)?,
        ["drawings", what, rest @ ..] => drawings::run(what, rest)?,
        ["licenses", rest @ ..] => licenses::run(rest).map(|()| true)?,
        ["release", rest @ ..] => release::run(rest).map(|()| true)?,
        [] | ["help" | "--help" | "-h"] => {
            println!("{HELP}");
            true
        }
        _ => bail!("I don't know that.\n\n{HELP}"),
    };
    Ok(if is_fine { ExitCode::SUCCESS } else { ExitCode::FAILURE })
}
