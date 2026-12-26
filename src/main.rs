mod ddc;
mod dim;
mod idle;

use anyhow::{Context, Result, ensure};
use clap::{Parser, Subcommand};
use idle::Activity;
use std::{fs::File, path::PathBuf};

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    /// List Linux I2C adapters without sending any traffic
    List,
    /// Match a display against DRM and read its hardware brightness
    Probe {
        #[arg(long)]
        bus: u32,
    },
    /// Watch the first Wayland seat and dim one monitor
    Run {
        /// Monitor's I2C adapter number (required unless using --dry-run)
        #[arg(long, required_unless_present = "dry_run")]
        bus: Option<u32>,
        /// Comma-separated idle seconds:percent of original brightness
        #[arg(long, default_value = "120:40,300:20,600:5", value_parser = parse_steps)]
        steps: Steps,
        /// Report idle and resume events without accessing I2C
        #[arg(long)]
        dry_run: bool,
    },
}

#[derive(Clone)]
struct Steps(Vec<(u32, u8)>);

fn parse_steps(raw: &str) -> Result<Steps> {
    let mut steps = Vec::new();
    let (mut last_time, mut last_level) = (0, 100);
    for item in raw.split(',') {
        let (seconds, percent) = item.split_once(':').context("use SECONDS:PERCENT")?;
        let time = seconds
            .parse::<u32>()?
            .checked_mul(1000)
            .context("timeout too large")?;
        let level = percent.parse::<u8>()?;
        ensure!(
            time > last_time && (1..last_level).contains(&level),
            "expected increasing positive seconds and decreasing percentages (1-99)"
        );
        steps.push((time, level));
        (last_time, last_level) = (time, level);
    }
    Ok(Steps(steps))
}
fn main() -> Result<()> {
    match Cli::parse().command {
        Action::List => ddc::list()?,
        Action::Probe { bus } => {
            let (value, max) = ddc::Display::open(bus)?.brightness()?;
            println!("Brightness: {value}/{max}");
        }
        Action::Run {
            bus,
            steps,
            dry_run,
        } => run(bus, steps, dry_run)?,
    }
    Ok(())
}

fn run(bus: Option<u32>, steps: Steps, dry_run: bool) -> Result<()> {
    let (tx, rx) = std::sync::mpsc::channel();
    let stop = tx.clone();
    ctrlc::set_handler(move || {
        let _ = stop.send(Activity::Shutdown(Ok(())));
    })?;
    let mut display = if dry_run {
        None
    } else {
        let bus = bus.context("specify --bus")?;
        let runtime =
            PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").context("missing XDG_RUNTIME_DIR")?);
        let lock = File::create(runtime.join(format!("idleddc-{bus}.lock")))?;
        lock.try_lock()
            .with_context(|| format!("idleddc already running on bus {bus}"))?;
        let mut d = ddc::Display::open(bus)?;
        let (value, max) = d.brightness()?;
        println!("Brightness: {value}/{max}");
        Some((d, lock))
    };
    std::thread::spawn(move || {
        let result = idle::watch(steps.0, tx.clone());
        let _ = tx.send(Activity::Shutdown(result));
    });
    let mut session = dim::Session::default();
    loop {
        match rx.recv()? {
            Activity::Shutdown(result) => {
                if let Some((d, _lock)) = &mut display {
                    session.resume(d)?;
                }
                return result;
            }
            Activity::Idle(level) => {
                if let Some((d, _lock)) = &mut display {
                    if let Err(e) = session.idle(d, level) {
                        eprintln!("Cannot dim: {e:#}");
                        session.resume(d)?;
                    }
                } else {
                    println!("Would dim to {level}%");
                }
            }
            Activity::Resumed => {
                if let Some((d, _lock)) = &mut display {
                    session.resume(d)?;
                } else {
                    println!("Would restore brightness");
                }
            }
        }
    }
}
