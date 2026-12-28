//! Plays one cry: `cargo run --release -p clankemon-sound --example cry -- tugg grown 0.1`

use std::{
    env,
    thread::sleep,
    time::{Duration, Instant},
};

use clankemon_sound::{Form, RATE, cry, play};

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let [kind, form, volume] = args.as_slice() else { return eprintln!("cry <id> baby|grown|last <0 to 1>") };
    let form = match form.as_str() {
        "baby" => Form::Baby,
        "last" => Form::Last,
        _ => Form::Grown,
    };
    let start = Instant::now();
    let Some(samples) = cry(kind, form, false) else { return println!("{kind} has no cry") };
    println!("computed in {:?}", start.elapsed());
    let start = Instant::now();
    play(&samples, volume.parse().unwrap_or(0.1));
    println!("play returned after {:?}", start.elapsed());
    sleep(Duration::from_secs_f64(samples.len() as f64 / f64::from(RATE) + 0.5));
}
