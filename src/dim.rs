use anyhow::Result;

pub trait Brightness {
    fn read(&mut self) -> Result<u16>;
    fn set(&mut self, value: u16) -> Result<()>;
}

#[derive(Default)]
pub struct Session {
    dimmed: Option<Dimmed>,
}

struct Dimmed {
    original: u16,
    current: u16,
}
impl Session {
    pub fn idle(&mut self, display: &mut impl Brightness, percent: u8) -> Result<()> {
        let (baseline, current) = match &self.dimmed {
            Some(state) => (state.original, state.current),
            None => {
                let value = display.read()?;
                (value, value)
            }
        };
        let target = (u32::from(baseline) * u32::from(percent)).div_ceil(100) as u16;
        if target >= current {
            return Ok(());
        }
        // The monitor may apply a write even when the readback fails.
        self.dimmed = Some(Dimmed {
            original: baseline,
            current: target,
        });
        display.set(target)?;
        println!("Idle: {percent}% of {baseline} -> {target}");
        Ok(())
    }
    pub fn resume(&mut self, display: &mut impl Brightness) -> Result<()> {
        if let Some(state) = &self.dimmed {
            let value = state.original;
            for attempt in 1..=3 {
                match display.set(value) {
                    Ok(()) => break,
                    Err(err) if attempt == 3 => return Err(err),
                    Err(err) => {
                        eprintln!("Restoring {value} failed: {err:#}. Retrying.");
                        std::thread::sleep(std::time::Duration::from_millis(250));
                    }
                }
            }
            self.dimmed = None;
            println!("Restored brightness to {value}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Monitor(u16);
    impl Brightness for Monitor {
        fn read(&mut self) -> anyhow::Result<u16> {
            Ok(self.0)
        }
        fn set(&mut self, value: u16) -> anyhow::Result<()> {
            self.0 = value;
            Ok(())
        }
    }

    #[test]
    fn dims_from_one_baseline_and_restores_on_input() {
        let mut screen = Monitor(80);
        let mut session = Session::default();
        session.idle(&mut screen, 40).unwrap();
        assert_eq!(screen.0, 32);
        session.idle(&mut screen, 20).unwrap();
        assert_eq!(screen.0, 16);
        session.resume(&mut screen).unwrap();
        assert_eq!(screen.0, 80);
    }

    #[test]
    fn restoration_retries_a_transient_ddc_error() {
        struct Unreliable(u16);
        impl Brightness for Unreliable {
            fn read(&mut self) -> Result<u16> {
                Ok(self.0)
            }
            fn set(&mut self, v: u16) -> Result<()> {
                if self.0 == 40 && v == 100 {
                    self.0 = 41;
                    anyhow::bail!("readback timeout")
                }
                self.0 = v;
                Ok(())
            }
        }
        let mut screen = Unreliable(100);
        let mut session = Session::default();
        session.idle(&mut screen, 40).unwrap();
        session.resume(&mut screen).unwrap();
        assert_eq!(screen.0, 100);
    }

    #[test]
    fn duplicate_or_late_idle_events_never_brighten_a_dimmed_screen() {
        let mut screen = Monitor(50);
        let mut session = Session::default();
        session.idle(&mut screen, 5).unwrap();
        session.idle(&mut screen, 40).unwrap();
        assert_eq!(screen.0, 3);
        session.resume(&mut screen).unwrap();
        screen.0 = 20;
        session.idle(&mut screen, 40).unwrap();
        assert_eq!(screen.0, 8);
        session.resume(&mut screen).unwrap();
        assert_eq!(screen.0, 20);
    }
}
