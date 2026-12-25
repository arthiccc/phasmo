//! Short beeps, played on their own thread so the window never waits for them.
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

enum Order {
    Alert,
    /// Steps per minute, or none to stop.
    Steps(Option<f32>),
}

pub struct Sound(Sender<Order>);

#[cfg(windows)]
fn beep(hz: u32, ms: u32) {
    #[link(name = "kernel32")]
    extern "system" {
        fn Beep(hz: u32, ms: u32) -> i32;
    }
    unsafe { Beep(hz, ms) };
}
#[cfg(not(windows))]
fn beep(_: u32, ms: u32) {
    std::thread::sleep(Duration::from_millis(ms as u64));
}

impl Sound {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let mut steps: Option<Duration> = None;
            let mut next = Instant::now();
            loop {
                let order = match steps {
                    Some(_) => rx.recv_timeout(next.saturating_duration_since(Instant::now())),
                    None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
                };
                match order {
                    Ok(Order::Alert) => {
                        beep(880, 120);
                        beep(1175, 160);
                    }
                    Ok(Order::Steps(rate)) => {
                        if steps.is_none() {
                            next = Instant::now();
                        }
                        steps = rate.filter(|r| *r > 1.0).map(|r| Duration::from_secs_f32(60.0 / r));
                    }
                    Err(RecvTimeoutError::Timeout) => {
                        beep(330, 40);
                        next = (next + steps.unwrap_or_default()).max(Instant::now());
                    }
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
        });
        Self(tx)
    }
    // jumpscare, but its a timer
    pub fn alert(&self) {
        let _ = self.0.send(Order::Alert);
    }
    // tap tap tap. thats not the app anymore
    pub fn steps(&self, per_minute: Option<f32>) {
        let _ = self.0.send(Order::Steps(per_minute));
    }
}
