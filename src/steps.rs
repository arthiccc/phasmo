//! Counts footsteps by ear, so that nobody has to tap along.
//! It listens to what the computer plays, the same sound that goes to the headphones, and looks for a steady beat.
//! It does not know whose steps they are: standing still is up to you.
// it has better hearing than the ghost
use std::collections::VecDeque;
use std::f32::consts::PI;

/// Length of one slice of sound, in seconds.
const HOP: f32 = 0.01;
/// How much is kept, in slices.
const KEEP: usize = 800;
/// Shortest and longest time between two steps, in slices: 333 and 27 steps a minute.
const FAST: usize = 18;
const SLOW: usize = 220;
/// How alike the beat has to be from one step to the next, 0 to 1.
const SURE: f32 = 0.42;

/// One band of sound: a high pass and a low pass, and the loudness of the last slice.
#[derive(Clone, Copy)]
struct Band {
    high: f32,
    low: f32,
    a: f32,
    b: f32,
    sum: f32,
    floor: f32,
    last: f32,
}

impl Band {
    fn new(from: f32, to: f32, rate: f32) -> Self {
        let part = |hz: f32| 1.0 - (-2.0 * PI * hz / rate).exp();
        Self { high: part(from), low: part(to), a: 0.0, b: 0.0, sum: 0.0, floor: 0.0, last: 0.0 }
    }
    fn push(&mut self, x: f32) {
        self.a += (x - self.a) * self.high;
        self.b += (x - self.a - self.b) * self.low;
        self.sum += self.b * self.b;
    }
    /// How much louder this slice is than the one before, against what is always there.
    fn close(&mut self, n: f32) -> f32 {
        let loud = (self.sum / n).sqrt();
        self.sum = 0.0;
        // Follows a quieter room quickly and a louder one slowly.
        self.floor += (loud - self.floor) * if loud < self.floor { 0.1 } else { 0.004 };
        let now = (1.0 + loud / (self.floor * 1.5 + 1e-4)).ln();
        let rise = (now - self.last).max(0.0);
        // Falls slowly, so that the tail of a step is not a step.
        self.last = now.max(self.last * 0.86);
        rise
    }
}

pub struct Tracker {
    bands: [Band; 3],
    slice: usize,
    n: usize,
    rises: VecDeque<f32>,
    since: usize,
    guesses: VecDeque<f32>,
}

impl Tracker {
    pub fn new(rate: f32) -> Self {
        Self {
            bands: [Band::new(60.0, 260.0, rate), Band::new(260.0, 1200.0, rate), Band::new(1200.0, 5000.0, rate)],
            slice: (rate * HOP) as usize, n: 0, rises: VecDeque::with_capacity(KEEP), since: 0, guesses: VecDeque::new(),
        }
    }

    /// Takes sound in one channel. Returns the steps per minute each time it has a new opinion, or none for no beat.
    pub fn feed(&mut self, sound: &[f32]) -> Option<Option<f32>> {
        let mut out = None;
        for x in sound {
            self.bands.iter_mut().for_each(|b| b.push(*x));
            self.n += 1;
            if self.n < self.slice {
                continue;
            }
            let n = std::mem::take(&mut self.n) as f32;
            let rise = self.bands.iter_mut().map(|b| b.close(n)).sum::<f32>();
            if self.rises.len() == KEEP {
                self.rises.pop_front();
            }
            self.rises.push_back(rise);
            self.since += 1;
            if self.since == 25 {
                self.since = 0;
                out = Some(self.settle());
            }
        }
        out
    }

    /// Only an opinion it had three times in a row is one.
    fn settle(&mut self) -> Option<f32> {
        match self.beat() {
            Some(b) => self.guesses.push_back(b),
            None => self.guesses.clear(),
        }
        if self.guesses.len() > 3 {
            self.guesses.pop_front();
        }
        let mean = self.guesses.iter().sum::<f32>() / self.guesses.len().max(1) as f32;
        (self.guesses.len() == 3 && self.guesses.iter().all(|g| (g / mean - 1.0).abs() < 0.05)).then_some(mean)
    }

    fn beat(&self) -> Option<f32> {
        let raw: Vec<f32> = self.rises.iter().copied().collect();
        // A bit of blur, since steps are never exactly on time.
        let soft: Vec<f32> = (0..raw.len()).map(|i| {
            [(0isize, 3.0), (-1, 2.0), (1, 2.0), (-2, 1.0), (2, 1.0)].iter().map(|(d, w)| i.checked_add_signed(*d).and_then(|k| raw.get(k)).unwrap_or(&0.0) * w).sum::<f32>() / 9.0
        }).collect();
        let alike = |lag: usize| -> Option<f32> {
            // About four steps, so that it keeps up with a ghost that gets faster.
            let span = (lag * 4).max(300);
            if soft.len() < span + lag || lag * 3 > soft.len() {
                return None;
            }
            let (now, then) = (&soft[soft.len() - span..], &soft[soft.len() - span - lag..soft.len() - lag]);
            let (m, k) = (now.iter().sum::<f32>() / span as f32, then.iter().sum::<f32>() / span as f32);
            let (mut both, mut a, mut b) = (0.0, 0.0, 0.0);
            for (x, y) in now.iter().zip(then) {
                both += (x - m) * (y - k);
                a += (x - m) * (x - m);
                b += (y - k) * (y - k);
            }
            // Next to silence everything is alike.
            (m > 0.01).then(|| both / (a * b).sqrt().max(1e-6))
        };
        let all: Vec<f32> = (0..=SLOW).map(|l| if l < FAST - 1 { 0.0 } else { alike(l).unwrap_or(0.0) }).collect();
        let peak = |l: usize| all[l] >= all[l - 1] && all[l] >= *all.get(l + 1).unwrap_or(&0.0);
        let top = (FAST..SLOW).filter(|l| peak(*l)).map(|l| all[l]).fold(0.0, f32::max);
        if top < SURE {
            return None;
        }
        // Every second step fits as well as every step. The shortest one that fits is the real one.
        let lag = (FAST..SLOW).find(|l| peak(*l) && all[*l] > top * 0.55)?;
        let (l, m, r) = (all[lag - 1], all[lag], all[lag + 1]);
        let bend = l - 2.0 * m + r;
        let exact = lag as f32 + if bend.abs() > 1e-6 { (0.5 * (l - r) / bend).clamp(-0.5, 0.5) } else { 0.0 };
        Some(60.0 / (exact * HOP))
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// Random numbers from -1 to 1 that are the same every time.
    pub fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Steps of a ghost at this speed, timed like the game does, into some noise.
    pub fn haunt(speed: f32, seconds: f32, hiss: f32, seed: u32, clips: &[Vec<f32>]) -> Vec<f32> {
        steps(seconds, hiss, seed, clips, |r| 1.0 / speed - 0.075 + r * 0.025 + 0.008)
    }
    /// Steps into some noise. `clips` are played in turn, or a thud that is made up.
    pub fn walk(per_minute: f32, seconds: f32, hiss: f32, clips: &[Vec<f32>]) -> Vec<f32> {
        steps(seconds, hiss, 7, clips, |_| 60.0 / per_minute)
    }
    fn steps(seconds: f32, hiss: f32, seed: u32, clips: &[Vec<f32>], wait: impl Fn(f32) -> f32) -> Vec<f32> {
        let rate = 48000.0;
        let mut seed = seed;
        let mut out: Vec<f32> = (0..(seconds * rate) as usize).map(|_| noise(&mut seed) * hiss).collect();
        let (mut t, mut n) = (0.3, 0);
        while t < seconds - 0.1 {
            let at = (t * rate) as usize;
            let loud = 0.75 + 0.25 * noise(&mut seed);
            if clips.is_empty() {
                for i in 0..7000 {
                    let s = i as f32 / rate;
                    if let Some(o) = out.get_mut(at + i) {
                        *o += loud * 0.3 * ((2.0 * PI * 110.0 * s).sin() * (-s * 35.0).exp() + noise(&mut seed) * 0.4 * (-s * 70.0).exp());
                    }
                }
            } else {
                for (i, v) in clips[n % clips.len()].iter().enumerate() {
                    if let Some(o) = out.get_mut(at + i) {
                        *o += v * loud * 0.6;
                    }
                }
            }
            n += 1;
            t += wait(noise(&mut seed));
        }
        out
    }

    /// The last opinion after hearing all of it.
    pub fn hear(sound: &[f32]) -> Option<f32> {
        let mut t = Tracker::new(48000.0);
        sound.chunks(480).filter_map(|c| t.feed(c)).last().flatten()
    }

    #[test]
    fn counts_slow_and_fast_steps() {
        for want in [45.0, 70.0, 100.0, 130.0, 170.0, 195.0] {
            let got = hear(&walk(want, 9.0, 0.01, &[])).unwrap_or(0.0);
            assert!((got / want - 1.0).abs() < 0.04, "{want} heard as {got}");
        }
    }

    #[test]
    fn hears_the_speed_of_a_ghost() {
        // Seeds stand for hunts. None may be far off, since a wrong number rules out the wrong ghost.
        for want in [1.0, 1.53, 1.7, 1.9, 2.25, 2.7, 3.0] {
            let mut good = 0;
            for seed in 1..=10 {
                let got = hear(&haunt(want, 9.0, 0.01, seed, &[])).map(crate::rules::speed_of_steps);
                good += usize::from(got.is_some());
                assert!(got.is_none_or(|g| (g / want - 1.0).abs() < 0.07), "{want} heard as {got:?}");
            }
            assert!(good >= 7, "{want}: only {good}");
        }
    }

    #[test]
    fn noise_is_not_a_ghost() {
        let mut seed = 99;
        let hiss: Vec<f32> = (0..48000 * 8).map(|_| noise(&mut seed) * 0.1).collect();
        assert_eq!(hear(&hiss), None);
        assert_eq!(hear(&vec![0.0; 48000 * 8]), None);
    }

    #[test]
    fn follows_a_ghost_that_gets_faster() {
        let mut sound = walk(100.0, 7.0, 0.01, &[]);
        sound.extend(walk(150.0, 6.0, 0.01, &[]));
        let got = hear(&sound).unwrap_or(0.0);
        assert!((got / 150.0 - 1.0).abs() < 0.05, "{got}");
    }
}
