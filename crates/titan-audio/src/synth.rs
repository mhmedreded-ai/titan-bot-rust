use std::collections::HashMap;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;

pub const SAMPLE_RATE: u32 = 22050;
const SR_F: f64 = SAMPLE_RATE as f64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SoundId {
    Hello,
    Love,
    Power,
    Teleport,
    JetStart,
    JetLoop,
    JetStop,
    StepL,
    StepR,
    Jump,
    Land,
    Thud,
    Whoosh,
    Dance,
    Moonwalk,
    Cock,
    Bang,
    Servo,
    ServoShort,
    Kick,
    Bounce,
    Dribble,
    Tap,
    Swish,
    Rope,
    Balloon,
    Bubble,
    Crunch,
    Charge,
    Beat,
    Firework,
    Yawn,
    Powerdown,
    Snore,
    Startle,
    Grumble,
    Huff,
    Stomp,
    BabbleS,
    BabbleM,
    BabbleL,
    Remind,
    Focus,
    Sad,
    Surprised,
    Laugh,
    Wink,
    Think,
    Star,
    Shy,
    Cool,
    Tongue,
    Code,
    Loading,
    Dizzy,
    Curious,
}

impl SoundId {
    pub const ALL: [SoundId; 56] = [
        Self::Hello,
        Self::Love,
        Self::Power,
        Self::Teleport,
        Self::JetStart,
        Self::JetLoop,
        Self::JetStop,
        Self::StepL,
        Self::StepR,
        Self::Jump,
        Self::Land,
        Self::Thud,
        Self::Whoosh,
        Self::Dance,
        Self::Moonwalk,
        Self::Cock,
        Self::Bang,
        Self::Servo,
        Self::ServoShort,
        Self::Kick,
        Self::Bounce,
        Self::Dribble,
        Self::Tap,
        Self::Swish,
        Self::Rope,
        Self::Balloon,
        Self::Bubble,
        Self::Crunch,
        Self::Charge,
        Self::Beat,
        Self::Firework,
        Self::Yawn,
        Self::Powerdown,
        Self::Snore,
        Self::Startle,
        Self::Grumble,
        Self::Huff,
        Self::Stomp,
        Self::BabbleS,
        Self::BabbleM,
        Self::BabbleL,
        Self::Remind,
        Self::Focus,
        Self::Sad,
        Self::Surprised,
        Self::Laugh,
        Self::Wink,
        Self::Think,
        Self::Star,
        Self::Shy,
        Self::Cool,
        Self::Tongue,
        Self::Code,
        Self::Loading,
        Self::Dizzy,
        Self::Curious,
    ];

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "hello" => Some(Self::Hello),
            "love" => Some(Self::Love),
            "power" => Some(Self::Power),
            "teleport" => Some(Self::Teleport),
            "jet_start" => Some(Self::JetStart),
            "jet_loop" => Some(Self::JetLoop),
            "jet_stop" => Some(Self::JetStop),
            "step_l" => Some(Self::StepL),
            "step_r" => Some(Self::StepR),
            "jump" => Some(Self::Jump),
            "land" => Some(Self::Land),
            "thud" => Some(Self::Thud),
            "whoosh" => Some(Self::Whoosh),
            "dance" => Some(Self::Dance),
            "moonwalk" => Some(Self::Moonwalk),
            "cock" => Some(Self::Cock),
            "bang" => Some(Self::Bang),
            "servo" => Some(Self::Servo),
            "servo_short" => Some(Self::ServoShort),
            "kick" => Some(Self::Kick),
            "bounce" => Some(Self::Bounce),
            "dribble" => Some(Self::Dribble),
            "tap" => Some(Self::Tap),
            "swish" => Some(Self::Swish),
            "rope" => Some(Self::Rope),
            "balloon" => Some(Self::Balloon),
            "bubble" => Some(Self::Bubble),
            "crunch" => Some(Self::Crunch),
            "charge" => Some(Self::Charge),
            "beat" => Some(Self::Beat),
            "firework" => Some(Self::Firework),
            "yawn" => Some(Self::Yawn),
            "powerdown" => Some(Self::Powerdown),
            "snore" => Some(Self::Snore),
            "startle" => Some(Self::Startle),
            "grumble" => Some(Self::Grumble),
            "huff" => Some(Self::Huff),
            "stomp" => Some(Self::Stomp),
            "babble_s" => Some(Self::BabbleS),
            "babble_m" => Some(Self::BabbleM),
            "babble_l" => Some(Self::BabbleL),
            "remind" => Some(Self::Remind),
            "focus" => Some(Self::Focus),
            "sad" => Some(Self::Sad),
            "surprised" => Some(Self::Surprised),
            "laugh" => Some(Self::Laugh),
            "wink" => Some(Self::Wink),
            "think" => Some(Self::Think),
            "star" => Some(Self::Star),
            "shy" => Some(Self::Shy),
            "cool" => Some(Self::Cool),
            "tongue" => Some(Self::Tongue),
            "code" => Some(Self::Code),
            "loading" => Some(Self::Loading),
            "dizzy" => Some(Self::Dizzy),
            "curious" => Some(Self::Curious),
            _ => None,
        }
    }

    pub fn level(self) -> f64 {
        match self {
            Self::Hello => 0.42,
            Self::Love => 0.38,
            Self::Power => 0.50,
            Self::Teleport => 0.50,
            Self::JetStart => 0.50,
            Self::JetLoop => 0.35,
            Self::JetStop => 0.45,
            Self::StepL | Self::StepR => 0.22,
            Self::Jump => 0.45,
            Self::Land => 0.50,
            Self::Thud => 0.55,
            Self::Whoosh => 0.42,
            Self::Dance | Self::Moonwalk => 0.34,
            Self::Cock => 0.40,
            Self::Bang => 0.55,
            Self::Servo | Self::ServoShort => 0.30,
            Self::Kick => 0.50,
            Self::Bounce => 0.40,
            Self::Dribble => 0.45,
            Self::Tap => 0.35,
            Self::Swish => 0.25,
            Self::Rope => 0.40,
            Self::Balloon => 0.28,
            Self::Bubble => 0.30,
            Self::Crunch => 0.40,
            Self::Charge => 0.38,
            Self::Beat => 0.45,
            Self::Firework => 0.50,
            Self::Yawn => 0.42,
            Self::Powerdown => 0.40,
            Self::Snore => 0.26,
            Self::Startle => 0.55,
            Self::Grumble => 0.45,
            Self::Huff => 0.30,
            Self::Stomp => 0.50,
            Self::BabbleS | Self::BabbleM | Self::BabbleL => 0.34,
            Self::Remind => 0.50,
            Self::Focus => 0.45,
            Self::Sad => 0.40,
            Self::Surprised => 0.38,
            Self::Laugh => 0.36,
            Self::Wink => 0.35,
            Self::Think => 0.32,
            Self::Star => 0.36,
            Self::Shy => 0.34,
            Self::Cool => 0.40,
            Self::Tongue => 0.38,
            Self::Code | Self::Loading => 0.30,
            Self::Dizzy => 0.35,
            Self::Curious => 0.36,
        }
    }
}

#[derive(Debug, Default)]
pub struct SoundBank {
    cache: HashMap<SoundId, Arc<Vec<f32>>>,
}

impl SoundBank {
    pub fn synthesize(&mut self, id: SoundId) -> Arc<Vec<f32>> {
        if let Some(buf) = self.cache.get(&id) {
            return Arc::clone(buf);
        }
        let raw = build_raw(id);
        let peak = raw
            .iter()
            .fold(0.0_f64, |acc, &s| acc.max(s.abs()));
        let norm = if peak > 0.0 { peak } else { 1.0 };
        let scale = id.level() / norm;
        let samples: Vec<f32> = raw.into_iter().map(|s| (s * scale) as f32).collect();
        let arc = Arc::new(samples);
        self.cache.insert(id, Arc::clone(&arc));
        arc
    }

    pub fn synthesize_all(&mut self) {
        for id in SoundId::ALL {
            let _ = self.synthesize(id);
        }
    }

    pub fn len(&self) -> usize {
        self.cache.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cache.is_empty()
    }
}

fn n_samples(sec: f64) -> usize {
    (SR_F * sec) as usize
}

#[derive(Clone, Copy)]
enum WaveKind {
    Sine,
    Saw,
    Square,
    Tri,
}

fn wave(kind: WaveKind, p: f64) -> f64 {
    match kind {
        WaveKind::Saw => 2.0 * p - 1.0,
        WaveKind::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        WaveKind::Tri => 4.0 * (p - 0.5).abs() - 1.0,
        WaveKind::Sine => (TAU * p).sin(),
    }
}

struct ToneParams<'a> {
    f0: f64,
    f1: Option<f64>,
    dur: f64,
    vol: f64,
    kind: WaveKind,
    vib: f64,
    vib_hz: f64,
    atk: f64,
    tau: Option<f64>,
    harm: &'a [(f64, f64)],
    am: f64,
    am_hz: f64,
    fn_pitch: Option<&'a dyn Fn(f64) -> f64>,
}

impl<'a> Default for ToneParams<'a> {
    fn default() -> Self {
        Self {
            f0: 440.0,
            f1: None,
            dur: 0.2,
            vol: 1.0,
            kind: WaveKind::Sine,
            vib: 0.0,
            vib_hz: 6.0,
            atk: 0.004,
            tau: None,
            harm: &[],
            am: 0.0,
            am_hz: 30.0,
            fn_pitch: None,
        }
    }
}

fn tone(p: ToneParams<'_>) -> Vec<f64> {
    let f1 = p.f1.unwrap_or(p.f0);
    let n = n_samples(p.dur);
    let mut out = vec![0.0; n];
    if n == 0 {
        return out;
    }
    let mut ph = 0.0;
    let ratio = if p.f0 > 0.0 && f1 > 0.0 {
        f1 / p.f0
    } else {
        1.0
    };
    let atk_n = ((p.atk * SR_F) as usize).max(1);
    for (i, sample) in out.iter_mut().enumerate() {
        let u = i as f64 / n as f64;
        let t = i as f64 / SR_F;
        let mut f = if let Some(fp) = p.fn_pitch {
            fp(t)
        } else {
            p.f0 * ratio.powf(u)
        };
        if p.vib != 0.0 {
            f *= 1.0 + p.vib * (TAU * p.vib_hz * t).sin();
        }
        ph += f / SR_F;
        let phase_mod = ph.rem_euclid(1.0);
        let mut s = wave(p.kind, phase_mod);
        for &(k, g) in p.harm {
            s += g * (TAU * k * ph).sin();
        }
        if p.am != 0.0 {
            s *= 1.0 - p.am + p.am * (0.5 + 0.5 * (TAU * p.am_hz * t).sin());
        }
        let mut e = (i as f64 / atk_n as f64).min(1.0);
        e *= if let Some(tau) = p.tau {
            (-t / tau).exp()
        } else {
            ((n - i) as f64 / (0.12 * SR_F + 1.0)).min(1.0)
        };
        *sample = s * e * p.vol;
    }
    out
}

struct NoiseParams<'a> {
    dur: f64,
    vol: f64,
    lp: Option<f64>,
    hp: Option<f64>,
    atk: f64,
    tau: Option<f64>,
    seed: u64,
    sweep: Option<&'a dyn Fn(f64) -> f64>,
}

impl<'a> Default for NoiseParams<'a> {
    fn default() -> Self {
        Self {
            dur: 0.2,
            vol: 1.0,
            lp: None,
            hp: None,
            atk: 0.003,
            tau: None,
            seed: 1,
            sweep: None,
        }
    }
}

fn noise(p: NoiseParams<'_>) -> Vec<f64> {
    let mut rnd = ChaCha8Rng::seed_from_u64(p.seed);
    let n = n_samples(p.dur);
    let mut out = vec![0.0; n];
    if n == 0 {
        return out;
    }
    let mut lo = 0.0;
    let mut hi = 0.0;
    let a_hp = p.hp.map_or(0.0, |hp| 1.0 - (-TAU * hp / SR_F).exp());
    let mut a_lp = p.lp.map_or(1.0, |lp| 1.0 - (-TAU * lp / SR_F).exp());
    let atk_n = ((p.atk * SR_F) as usize).max(1);

    for (i, sample) in out.iter_mut().enumerate() {
        if let Some(sweep) = p.sweep {
            let cutoff = sweep(i as f64 / n as f64).max(1.0);
            a_lp = 1.0 - (-TAU * cutoff / SR_F).exp();
        }
        let x: f64 = rnd.gen_range(-1.0..1.0);
        lo += a_lp * (x - lo);
        let mut y = lo;
        if p.hp.is_some() {
            hi += a_hp * (y - hi);
            y -= hi;
        }
        let mut e = (i as f64 / atk_n as f64).min(1.0);
        e *= if let Some(tau) = p.tau {
            (-(i as f64 / SR_F) / tau).exp()
        } else {
            ((n - i) as f64 / (0.02 * SR_F + 1.0)).min(1.0)
        };
        *sample = y * e * p.vol;
    }
    out
}

fn bell(f: f64, dur: f64, vol: f64, tau: f64) -> Vec<f64> {
    tone(ToneParams {
        f0: f,
        f1: Some(f),
        dur,
        vol,
        tau: Some(tau),
        harm: &[(2.76, 0.35), (5.4, 0.12)],
        ..Default::default()
    })
}

struct Mix {
    buf: Vec<f64>,
}

impl Mix {
    fn new(dur: f64) -> Self {
        Self {
            buf: vec![0.0; n_samples(dur)],
        }
    }

    fn add(&mut self, samples: &[f64], at: f64, gain: f64) -> &mut Self {
        let start = n_samples(at);
        let end = self.buf.len().min(start + samples.len());
        for i in start..end {
            self.buf[i] += samples[i - start] * gain;
        }
        self
    }
}

fn shape(mut buf: Vec<f64>, fn_env: impl Fn(f64) -> f64) -> Vec<f64> {
    let n = buf.len();
    if n == 0 {
        return buf;
    }
    for (i, s) in buf.iter_mut().enumerate() {
        *s *= fn_env(i as f64 / n as f64);
    }
    buf
}

fn loopify(buf: Vec<f64>, ov: usize) -> Vec<f64> {
    let n = buf.len().saturating_sub(ov);
    let mut out = buf[..n].to_vec();
    for i in 0..ov.min(n) {
        let k = i as f64 / ov as f64;
        out[i] = buf[i] * k + buf[n + i] * (1.0 - k);
    }
    out
}

fn groove(
    bpm: f64,
    beats: usize,
    notes: &[f64],
    kick: &[usize],
    snare: &[usize],
    hat: bool,
    bass_kind: WaveKind,
    lead: bool,
    seed: u64,
) -> Vec<f64> {
    let step = 60.0 / bpm / 2.0;
    let total = beats as f64 * 60.0 / bpm;
    let mut m = Mix::new(total);
    let mut rnd = ChaCha8Rng::seed_from_u64(seed);
    let steps = (total / step) as usize;

    for s in 0..steps {
        let t = s as f64 * step;
        let beat = s / 2;
        if s % 2 == 0 && kick.contains(&(beat % 4)) {
            m.add(
                &tone(ToneParams {
                    f0: 150.0,
                    f1: Some(48.0),
                    dur: 0.16,
                    vol: 1.0,
                    tau: Some(0.05),
                    ..Default::default()
                }),
                t,
                0.9,
            );
        }
        if s % 2 == 0 && snare.contains(&(beat % 4)) {
            m.add(
                &noise(NoiseParams {
                    dur: 0.12,
                    vol: 0.7,
                    hp: Some(1500.0),
                    tau: Some(0.04),
                    seed: s as u64,
                    ..Default::default()
                }),
                t,
                0.6,
            );
            m.add(
                &tone(ToneParams {
                    f0: 210.0,
                    f1: Some(150.0),
                    dur: 0.08,
                    vol: 0.5,
                    tau: Some(0.03),
                    ..Default::default()
                }),
                t,
                0.5,
            );
        }
        if hat && s % 2 == 1 {
            m.add(
                &noise(NoiseParams {
                    dur: 0.04,
                    vol: 0.6,
                    hp: Some(6000.0),
                    tau: Some(0.012),
                    seed: (s + 9) as u64,
                    ..Default::default()
                }),
                t,
                0.35,
            );
        }
        let f = notes[s % notes.len()];
        if f > 0.0 {
            m.add(
                &tone(ToneParams {
                    f0: f / 2.0,
                    f1: Some(f / 2.0),
                    dur: step * 1.6,
                    vol: 0.6,
                    kind: bass_kind,
                    tau: Some(0.11),
                    ..Default::default()
                }),
                t,
                0.5,
            );
            if lead && rnd.gen::<f64>() < 0.6 {
                m.add(
                    &tone(ToneParams {
                        f0: f * 2.0,
                        f1: Some(f * 2.0),
                        dur: step * 1.2,
                        vol: 0.5,
                        kind: WaveKind::Tri,
                        tau: Some(0.09),
                        harm: &[(2.0, 0.2)],
                        ..Default::default()
                    }),
                    t + step * 0.5,
                    0.35,
                );
            }
        }
    }
    m.buf
}

fn formant(dur: f64, vol: f64, f0_fn: impl Fn(f64) -> f64) -> Vec<f64> {
    let n = n_samples(dur);
    let mut out = vec![0.0; n];
    let mut ph = 0.0;
    for (i, sample) in out.iter_mut().enumerate() {
        let t = i as f64 / SR_F;
        let f = f0_fn(t);
        ph += f / SR_F;
        let mut s = 0.0;
        for k in 1..14 {
            let kf = k as f64;
            let fk = kf * f;
            let w = (-((fk - 750.0) / 260.0).powi(2)).exp()
                + 0.6 * (-((fk - 1250.0) / 320.0).powi(2)).exp()
                + 0.05;
            s += w * (TAU * kf * ph).sin() / kf.powf(0.3);
        }
        *sample = s * vol;
    }
    out
}

fn babble(length: f64, base: f64, seed: u64) -> Vec<f64> {
    let mut rnd = ChaCha8Rng::seed_from_u64(seed);
    let mut m = Mix::new(length);
    let mut t = 0.0;
    let pitch_mults = [0.8, 1.0, 1.0, 1.25, 1.5];
    let end_mults = [0.8, 0.9, 1.1];
    while t < length - 0.1 {
        let f = base * *pitch_mults.choose(&mut rnd).unwrap();
        let d = rnd.gen_range(0.04..0.07);
        let f1 = f * *end_mults.choose(&mut rnd).unwrap();
        m.add(
            &tone(ToneParams {
                f0: f,
                f1: Some(f1),
                dur: d,
                vol: 0.8,
                kind: WaveKind::Saw,
                harm: &[(2.0, 0.2)],
                ..Default::default()
            }),
            t,
            1.0,
        );
        let pause_choice = rnd.gen_range(0..4);
        let gap = match pause_choice {
            0 => 0.015,
            1 => 0.02,
            2 => 0.03,
            _ => {
                if rnd.gen::<f64>() < 0.12 {
                    0.12
                } else {
                    0.03
                }
            }
        };
        t += d + gap;
    }
    m.buf
}

fn build_raw(id: SoundId) -> Vec<f64> {
    match id {
        SoundId::Hello => {
            let mut m = Mix::new(0.26);
            m.add(
                &tone(ToneParams {
                    f0: 700.0,
                    f1: Some(1100.0),
                    dur: 0.09,
                    vol: 0.9,
                    kind: WaveKind::Tri,
                    harm: &[(2.0, 0.2)],
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 1100.0,
                    f1: Some(1500.0),
                    dur: 0.14,
                    vol: 0.9,
                    kind: WaveKind::Tri,
                    harm: &[(2.0, 0.2)],
                    ..Default::default()
                }),
                0.09,
                1.0,
            );
            m.buf
        }
        SoundId::Love => {
            let mut m = Mix::new(1.0);
            for (i, f) in [1319.0, 1661.0, 1976.0, 2637.0].into_iter().enumerate() {
                m.add(&bell(f, 0.7, 0.7, 0.2), i as f64 * 0.09, 1.0);
            }
            m.buf
        }
        SoundId::Power => {
            let mut m = Mix::new(5.0);
            m.add(
                &shape(
                    tone(ToneParams {
                        f0: 80.0,
                        f1: Some(900.0),
                        dur: 1.0,
                        vol: 0.7,
                        kind: WaveKind::Saw,
                        harm: &[(2.0, 0.3)],
                        ..Default::default()
                    }),
                    |u| u * u,
                ),
                0.0,
                1.0,
            );
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 1.0,
                        vol: 0.5,
                        hp: Some(2500.0),
                        seed: 5,
                        ..Default::default()
                    }),
                    |u| u * u,
                ),
                0.0,
                1.0,
            );
            m.add(
                &shape(
                    tone(ToneParams {
                        f0: 110.0,
                        f1: Some(110.0),
                        dur: 3.2,
                        vol: 0.5,
                        kind: WaveKind::Square,
                        am: 0.4,
                        am_hz: 7.0,
                        harm: &[(2.0, 0.5), (3.0, 0.3)],
                        ..Default::default()
                    }),
                    |u| (u * 8.0).min((1.0 - u) * 6.0).min(1.0),
                ),
                0.9,
                1.0,
            );
            let mut rnd = ChaCha8Rng::seed_from_u64(7);
            for _ in 0..28 {
                let f = rnd.gen_range(1800.0..5200.0);
                let at = rnd.gen_range(1.0..4.0);
                m.add(
                    &tone(ToneParams {
                        f0: f,
                        dur: 0.03,
                        vol: 0.5,
                        tau: Some(0.01),
                        ..Default::default()
                    }),
                    at,
                    0.3,
                );
            }
            m.add(
                &tone(ToneParams {
                    f0: 900.0,
                    f1: Some(70.0),
                    dur: 0.9,
                    vol: 0.8,
                    kind: WaveKind::Saw,
                    tau: Some(0.4),
                    ..Default::default()
                }),
                4.1,
                1.0,
            );
            m.buf
        }
        SoundId::Teleport => {
            let mut m = Mix::new(1.25);
            m.add(
                &tone(ToneParams {
                    f0: 1900.0,
                    f1: Some(260.0),
                    dur: 0.5,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    vib: 0.18,
                    vib_hz: 22.0,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.5,
                    vol: 0.35,
                    hp: Some(1800.0),
                    seed: 2,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.05,
                    vol: 0.9,
                    hp: Some(1000.0),
                    tau: Some(0.015),
                    seed: 3,
                    ..Default::default()
                }),
                0.5,
                0.8,
            );
            m.add(
                &tone(ToneParams {
                    f0: 300.0,
                    f1: Some(2400.0),
                    dur: 0.6,
                    vol: 0.7,
                    kind: WaveKind::Tri,
                    vib: 0.08,
                    vib_hz: 18.0,
                    ..Default::default()
                }),
                0.62,
                1.0,
            );
            let mut rnd = ChaCha8Rng::seed_from_u64(4);
            for _ in 0..8 {
                let f = rnd.gen_range(2500.0..4800.0);
                let at = rnd.gen_range(0.65..1.1);
                m.add(&bell(f, 0.2, 0.4, 0.06), at, 0.5);
            }
            m.buf
        }
        SoundId::JetStart => {
            let mut m = Mix::new(0.9);
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 0.9,
                        vol: 0.9,
                        seed: 8,
                        sweep: Some(&|u| 300.0 + 1800.0 * u),
                        ..Default::default()
                    }),
                    |u| (u * 3.0).min(1.0),
                ),
                0.0,
                1.0,
            );
            m.add(
                &shape(
                    tone(ToneParams {
                        f0: 160.0,
                        f1: Some(520.0),
                        dur: 0.9,
                        vol: 0.5,
                        kind: WaveKind::Saw,
                        harm: &[(2.0, 0.3)],
                        ..Default::default()
                    }),
                    |u| (u * 3.0).min(1.0),
                ),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::JetLoop => {
            let n = 1.0;
            let ov = 0.2;
            let mut m = Mix::new(n + ov);
            m.add(
                &noise(NoiseParams {
                    dur: n + ov,
                    vol: 0.9,
                    lp: Some(1300.0),
                    seed: 11,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 520.0,
                    f1: Some(520.0),
                    dur: n + ov,
                    vol: 0.35,
                    kind: WaveKind::Saw,
                    am: 0.25,
                    am_hz: 4.0,
                    harm: &[(2.0, 0.3)],
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            loopify(m.buf, n_samples(ov))
        }
        SoundId::JetStop => {
            let mut m = Mix::new(0.9);
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 0.9,
                        vol: 0.7,
                        seed: 9,
                        sweep: Some(&|u| 1500.0 - 1200.0 * u),
                        ..Default::default()
                    }),
                    |u| (1.0 - u).powf(1.5),
                ),
                0.0,
                1.0,
            );
            m.add(
                &shape(
                    tone(ToneParams {
                        f0: 520.0,
                        f1: Some(140.0),
                        dur: 0.9,
                        vol: 0.5,
                        kind: WaveKind::Saw,
                        ..Default::default()
                    }),
                    |u| (1.0 - u).powf(1.5),
                ),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::StepL | SoundId::StepR => {
            let f = if id == SoundId::StepL { 200.0 } else { 165.0 };
            let mut m = Mix::new(0.08);
            m.add(
                &tone(ToneParams {
                    f0: f,
                    f1: Some(f * 0.4),
                    dur: 0.07,
                    vol: 1.0,
                    tau: Some(0.02),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.015,
                    vol: 0.8,
                    lp: Some(5000.0),
                    hp: Some(1200.0),
                    tau: Some(0.004),
                    seed: f as u64,
                    ..Default::default()
                }),
                0.0,
                0.8,
            );
            m.buf
        }
        SoundId::Jump => tone(ToneParams {
            f0: 0.0,
            f1: Some(0.0),
            dur: 0.55,
            vol: 0.9,
            tau: Some(0.25),
            harm: &[(2.0, 0.25)],
            fn_pitch: Some(&|t| {
                330.0 + 330.0 * (-t / 0.07).exp() + 60.0 * (-t / 0.3).exp() * (TAU * 13.0 * t).sin()
            }),
            ..Default::default()
        }),
        SoundId::Land => {
            let mut m = Mix::new(0.22);
            m.add(
                &tone(ToneParams {
                    f0: 130.0,
                    f1: Some(48.0),
                    dur: 0.2,
                    vol: 1.0,
                    tau: Some(0.05),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.1,
                    vol: 0.6,
                    lp: Some(500.0),
                    tau: Some(0.03),
                    seed: 3,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Thud => {
            let mut m = Mix::new(0.4);
            m.add(
                &tone(ToneParams {
                    f0: 95.0,
                    f1: Some(38.0),
                    dur: 0.35,
                    vol: 1.0,
                    tau: Some(0.09),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.18,
                    vol: 0.5,
                    lp: Some(350.0),
                    tau: Some(0.05),
                    seed: 4,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 260.0,
                    f1: Some(180.0),
                    dur: 0.12,
                    vol: 0.35,
                    tau: Some(0.03),
                    ..Default::default()
                }),
                0.01,
                1.0,
            );
            m.buf
        }
        SoundId::Whoosh => shape(
            noise(NoiseParams {
                dur: 0.75,
                vol: 0.95,
                seed: 6,
                sweep: Some(&|u| 500.0 + 2800.0 * (PI * u).sin()),
                ..Default::default()
            }),
            |u| (PI * u).sin().powf(1.2),
        ),
        SoundId::Dance => groove(
            124.0,
            10,
            &[
                196.0, 0.0, 196.0, 233.0, 0.0, 262.0, 233.0, 0.0, 175.0, 0.0, 175.0, 220.0, 0.0,
                262.0, 220.0, 0.0,
            ],
            &[0, 1, 2, 3],
            &[1, 3],
            true,
            WaveKind::Square,
            true,
            3,
        ),
        SoundId::Moonwalk => groove(
            100.0,
            10,
            &[
                147.0, 0.0, 0.0, 147.0, 0.0, 175.0, 0.0, 196.0, 131.0, 0.0, 0.0, 131.0, 0.0, 165.0,
                0.0, 175.0,
            ],
            &[0, 2],
            &[1, 3],
            true,
            WaveKind::Saw,
            true,
            5,
        ),
        SoundId::Cock => {
            let mut m = Mix::new(0.26);
            for at in [0.0, 0.11] {
                m.add(
                    &noise(NoiseParams {
                        dur: 0.018,
                        vol: 0.9,
                        hp: Some(2500.0),
                        tau: Some(0.005),
                        seed: (at * 100.0) as u64 + 3,
                        ..Default::default()
                    }),
                    at,
                    1.0,
                );
                m.add(
                    &tone(ToneParams {
                        f0: 1700.0,
                        f1: Some(1100.0),
                        dur: 0.03,
                        vol: 0.5,
                        tau: Some(0.008),
                        ..Default::default()
                    }),
                    at,
                    1.0,
                );
            }
            m.buf
        }
        SoundId::Bang => {
            let mut m = Mix::new(1.0);
            m.add(
                &noise(NoiseParams {
                    dur: 0.14,
                    vol: 1.0,
                    hp: Some(300.0),
                    tau: Some(0.03),
                    seed: 2,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 260.0,
                    f1: Some(55.0),
                    dur: 0.2,
                    vol: 1.0,
                    tau: Some(0.05),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            let mut rnd = ChaCha8Rng::seed_from_u64(12);
            for _ in 0..16 {
                let f = rnd.gen_range(1500.0..4200.0);
                let at = rnd.gen_range(0.12..0.75);
                m.add(&bell(f, 0.18, 0.5, 0.05), at, 0.4);
            }
            m.buf
        }
        SoundId::Servo | SoundId::ServoShort => {
            let dur = if id == SoundId::Servo { 0.9 } else { 0.5 };
            shape(
                tone(ToneParams {
                    f0: 230.0,
                    f1: Some(430.0),
                    dur,
                    vol: 0.55,
                    kind: WaveKind::Saw,
                    am: 0.3,
                    am_hz: 38.0,
                    vib: 0.02,
                    vib_hz: 9.0,
                    ..Default::default()
                }),
                |u| (u * 6.0).min((1.0 - u) * 4.0).min(1.0),
            )
        }
        SoundId::Kick => {
            let mut m = Mix::new(0.2);
            m.add(
                &tone(ToneParams {
                    f0: 170.0,
                    f1: Some(70.0),
                    dur: 0.16,
                    vol: 1.0,
                    tau: Some(0.04),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.03,
                    vol: 0.6,
                    lp: Some(2500.0),
                    tau: Some(0.01),
                    seed: 5,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Bounce => {
            let mut m = Mix::new(0.35);
            m.add(
                &tone(ToneParams {
                    f0: 200.0,
                    f1: Some(110.0),
                    dur: 0.2,
                    vol: 1.0,
                    tau: Some(0.06),
                    harm: &[(2.0, 0.3)],
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 170.0,
                    f1: Some(100.0),
                    dur: 0.15,
                    vol: 0.5,
                    tau: Some(0.05),
                    ..Default::default()
                }),
                0.14,
                1.0,
            );
            m.buf
        }
        SoundId::Dribble => {
            let mut m = Mix::new(0.2);
            m.add(
                &tone(ToneParams {
                    f0: 150.0,
                    f1: Some(80.0),
                    dur: 0.16,
                    vol: 1.0,
                    tau: Some(0.05),
                    harm: &[(2.0, 0.4)],
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.03,
                    vol: 0.4,
                    lp: Some(1500.0),
                    tau: Some(0.01),
                    seed: 8,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Tap => {
            let mut m = Mix::new(0.1);
            m.add(
                &tone(ToneParams {
                    f0: 880.0,
                    f1: Some(600.0),
                    dur: 0.09,
                    vol: 0.8,
                    tau: Some(0.025),
                    harm: &[(3.0, 0.3)],
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Swish => shape(
            noise(NoiseParams {
                dur: 0.6,
                vol: 0.7,
                seed: 14,
                sweep: Some(&|u| 700.0 + 1500.0 * (PI * u).sin()),
                ..Default::default()
            }),
            |u| (PI * u).sin().powi(2),
        ),
        SoundId::Rope => {
            let mut m = Mix::new(0.4);
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 0.2,
                        vol: 0.8,
                        hp: Some(1500.0),
                        seed: 15,
                        ..Default::default()
                    }),
                    |u| (PI * u).sin(),
                ),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.05,
                    vol: 0.9,
                    hp: Some(800.0),
                    tau: Some(0.015),
                    seed: 16,
                    ..Default::default()
                }),
                0.2,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 110.0,
                    f1: Some(55.0),
                    dur: 0.12,
                    vol: 0.8,
                    tau: Some(0.03),
                    ..Default::default()
                }),
                0.2,
                1.0,
            );
            m.buf
        }
        SoundId::Balloon => shape(
            tone(ToneParams {
                f0: 0.0,
                f1: Some(0.0),
                dur: 0.7,
                vol: 0.6,
                kind: WaveKind::Saw,
                fn_pitch: Some(&|t| {
                    650.0 + 450.0 * (PI * t / 0.7).sin() + 60.0 * (TAU * 24.0 * t).sin()
                }),
                ..Default::default()
            }),
            |u| (PI * u).sin().powf(0.8),
        ),
        SoundId::Bubble => {
            let mut m = Mix::new(0.14);
            m.add(
                &tone(ToneParams {
                    f0: 500.0,
                    f1: Some(1500.0),
                    dur: 0.1,
                    vol: 0.8,
                    tau: Some(0.03),
                    harm: &[(2.0, 0.2)],
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Crunch => {
            let mut m = Mix::new(0.18);
            m.add(
                &noise(NoiseParams {
                    dur: 0.12,
                    vol: 0.9,
                    lp: Some(6000.0),
                    hp: Some(1500.0),
                    tau: Some(0.03),
                    seed: 18,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.05,
                    vol: 0.7,
                    lp: Some(900.0),
                    tau: Some(0.015),
                    seed: 19,
                    ..Default::default()
                }),
                0.03,
                1.0,
            );
            m.buf
        }
        SoundId::Charge => {
            let mut m = Mix::new(0.7);
            for (i, f) in [523.0, 659.0, 784.0, 1047.0].into_iter().enumerate() {
                m.add(
                    &tone(ToneParams {
                        f0: f,
                        f1: Some(f),
                        dur: 0.16,
                        vol: 0.7,
                        kind: WaveKind::Square,
                        tau: Some(0.1),
                        ..Default::default()
                    }),
                    i as f64 * 0.08,
                    0.5,
                );
            }
            m.add(&bell(2093.0, 0.4, 0.5, 0.15), 0.3, 1.0);
            m.buf
        }
        SoundId::Beat => {
            let mut m = Mix::new(0.35);
            m.add(
                &tone(ToneParams {
                    f0: 75.0,
                    f1: Some(45.0),
                    dur: 0.12,
                    vol: 1.0,
                    tau: Some(0.04),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 65.0,
                    f1: Some(40.0),
                    dur: 0.14,
                    vol: 0.8,
                    tau: Some(0.05),
                    ..Default::default()
                }),
                0.17,
                1.0,
            );
            m.buf
        }
        SoundId::Firework => {
            let mut m = Mix::new(1.8);
            m.add(
                &tone(ToneParams {
                    f0: 650.0,
                    f1: Some(2600.0),
                    dur: 0.26,
                    vol: 0.5,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.5,
                    vol: 1.0,
                    lp: Some(500.0),
                    tau: Some(0.12),
                    seed: 21,
                    ..Default::default()
                }),
                0.26,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 90.0,
                    f1: Some(30.0),
                    dur: 0.5,
                    vol: 1.0,
                    tau: Some(0.12),
                    ..Default::default()
                }),
                0.26,
                1.0,
            );
            let mut rnd = ChaCha8Rng::seed_from_u64(22);
            for _ in 0..26 {
                let seed = rnd.gen_range(1..=999);
                let at = rnd.gen_range(0.4..1.5);
                m.add(
                    &noise(NoiseParams {
                        dur: 0.012,
                        vol: 0.9,
                        hp: Some(3000.0),
                        tau: Some(0.004),
                        seed,
                        ..Default::default()
                    }),
                    at,
                    0.35,
                );
            }
            m.buf
        }
        SoundId::Yawn => {
            let d = 1.2;
            let voice = shape(
                formant(d, 0.22, |t| {
                    (190.0 + 70.0 * (PI * (t / d).min(1.0)).sin() - 20.0 * t)
                        * (1.0 + 0.012 * (TAU * 5.0 * t).sin())
                }),
                |u| (PI * u).sin().powf(0.9),
            );
            let mut m = Mix::new(d);
            m.add(&voice, 0.0, 1.0);
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: d,
                        vol: 0.35,
                        lp: Some(2800.0),
                        hp: Some(300.0),
                        seed: 24,
                        ..Default::default()
                    }),
                    |u| (PI * u).sin().powf(1.3),
                ),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Powerdown => {
            let mut m = Mix::new(1.0);
            m.add(
                &tone(ToneParams {
                    f0: 700.0,
                    f1: Some(90.0),
                    dur: 0.9,
                    vol: 0.8,
                    kind: WaveKind::Saw,
                    tau: Some(0.5),
                    vib: 0.03,
                    vib_hz: 7.0,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 1400.0,
                    f1: Some(180.0),
                    dur: 0.7,
                    vol: 0.3,
                    kind: WaveKind::Tri,
                    tau: Some(0.3),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Snore => {
            let mut m = Mix::new(3.4);
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 1.5,
                        vol: 1.0,
                        lp: Some(900.0),
                        hp: Some(120.0),
                        seed: 30,
                        ..Default::default()
                    }),
                    |u| (PI * u).sin().powf(1.5) * (0.7 + 0.3 * (TAU * 14.0 * u * 1.5).sin()),
                ),
                0.0,
                1.0,
            );
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 1.3,
                        vol: 0.8,
                        lp: Some(600.0),
                        seed: 31,
                        ..Default::default()
                    }),
                    |u| (PI * u).sin().powf(1.2) * (0.55 + 0.45 * (TAU * 9.0 * u * 1.3).sin()),
                ),
                1.75,
                1.0,
            );
            m.add(
                &shape(
                    tone(ToneParams {
                        f0: 68.0,
                        f1: Some(62.0),
                        dur: 1.3,
                        vol: 0.4,
                        kind: WaveKind::Tri,
                        ..Default::default()
                    }),
                    |u| (PI * u).sin(),
                ),
                1.75,
                1.0,
            );
            m.buf
        }
        SoundId::Startle => {
            let mut m = Mix::new(0.4);
            m.add(
                &tone(ToneParams {
                    f0: 800.0,
                    f1: Some(2300.0),
                    dur: 0.06,
                    vol: 0.9,
                    kind: WaveKind::Tri,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 2300.0,
                    f1: Some(1100.0),
                    dur: 0.14,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    vib: 0.05,
                    vib_hz: 30.0,
                    ..Default::default()
                }),
                0.06,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.02,
                    vol: 0.8,
                    hp: Some(2000.0),
                    tau: Some(0.006),
                    seed: 33,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Grumble => {
            let mut m = Mix::new(0.85);
            m.add(
                &shape(
                    tone(ToneParams {
                        f0: 98.0,
                        f1: Some(68.0),
                        dur: 0.8,
                        vol: 0.9,
                        kind: WaveKind::Saw,
                        am: 0.6,
                        am_hz: 33.0,
                        vib: 0.04,
                        vib_hz: 6.0,
                        harm: &[(2.0, 0.3)],
                        ..Default::default()
                    }),
                    |u| (u * 8.0).min((1.0 - u) * 3.0).min(1.0),
                ),
                0.0,
                1.0,
            );
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 0.8,
                        vol: 0.4,
                        lp: Some(700.0),
                        seed: 34,
                        ..Default::default()
                    }),
                    |u| (PI * u).sin(),
                ),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Huff => shape(
            noise(NoiseParams {
                dur: 0.4,
                vol: 0.9,
                hp: Some(500.0),
                lp: Some(3500.0),
                seed: 35,
                ..Default::default()
            }),
            |u| (PI * u).sin().powf(1.5),
        ),
        SoundId::Stomp => {
            let mut m = Mix::new(0.3);
            m.add(
                &tone(ToneParams {
                    f0: 140.0,
                    f1: Some(55.0),
                    dur: 0.2,
                    vol: 1.0,
                    tau: Some(0.05),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 430.0,
                    f1: Some(300.0),
                    dur: 0.12,
                    vol: 0.4,
                    kind: WaveKind::Tri,
                    tau: Some(0.04),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &noise(NoiseParams {
                    dur: 0.05,
                    vol: 0.6,
                    lp: Some(1800.0),
                    tau: Some(0.015),
                    seed: 36,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::BabbleS => babble(1.3, 150.0, 1),
        SoundId::BabbleM => babble(2.3, 150.0, 2),
        SoundId::BabbleL => babble(3.3, 150.0, 3),
        SoundId::Remind => {
            let mut m = Mix::new(1.4);
            for (i, f) in [880.0, 1175.0, 880.0, 1175.0].into_iter().enumerate() {
                m.add(&bell(f, 0.5, 0.8, 0.25), i as f64 * 0.24, 1.0);
            }
            m.buf
        }
        SoundId::Focus => {
            let mut m = Mix::new(0.5);
            m.add(&bell(660.0, 0.35, 0.8, 0.18), 0.0, 1.0);
            m.add(&bell(990.0, 0.4, 0.8, 0.2), 0.14, 1.0);
            m.buf
        }
        SoundId::Sad => {
            let mut m = Mix::new(0.8);
            m.add(
                &tone(ToneParams {
                    f0: 440.0,
                    f1: Some(330.0),
                    dur: 0.3,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    vib: 0.03,
                    vib_hz: 7.0,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 330.0,
                    f1: Some(210.0),
                    dur: 0.45,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    vib: 0.04,
                    vib_hz: 7.0,
                    ..Default::default()
                }),
                0.3,
                1.0,
            );
            m.buf
        }
        SoundId::Surprised => tone(ToneParams {
            f0: 500.0,
            f1: Some(1700.0),
            dur: 0.18,
            vol: 0.9,
            kind: WaveKind::Tri,
            harm: &[(2.0, 0.2)],
            ..Default::default()
        }),
        SoundId::Laugh => {
            let mut m = Mix::new(0.85);
            for i in 0..4 {
                let fi = i as f64;
                m.add(
                    &tone(ToneParams {
                        f0: 430.0 - fi * 12.0,
                        f1: Some(300.0 - fi * 10.0),
                        dur: 0.11,
                        vol: 0.8,
                        kind: WaveKind::Tri,
                        harm: &[(2.0, 0.3)],
                        ..Default::default()
                    }),
                    fi * 0.17,
                    1.0,
                );
            }
            m.buf
        }
        SoundId::Wink => {
            let mut m = Mix::new(0.2);
            m.add(&bell(2200.0, 0.15, 0.8, 0.04), 0.0, 1.0);
            m.add(&bell(3300.0, 0.12, 0.4, 0.03), 0.02, 1.0);
            m.buf
        }
        SoundId::Think => {
            let mut m = Mix::new(0.8);
            m.add(
                &tone(ToneParams {
                    f0: 330.0,
                    f1: Some(300.0),
                    dur: 0.25,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    vib: 0.05,
                    vib_hz: 5.0,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 392.0,
                    f1: Some(440.0),
                    dur: 0.35,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    vib: 0.05,
                    vib_hz: 5.0,
                    ..Default::default()
                }),
                0.3,
                1.0,
            );
            m.buf
        }
        SoundId::Star => {
            let mut m = Mix::new(0.9);
            let mut rnd = ChaCha8Rng::seed_from_u64(40);
            for i in 0..9 {
                let f = 2000.0 + i as f64 * 330.0 + rnd.gen_range(-80.0..80.0);
                m.add(&bell(f, 0.25, 0.7, 0.07), i as f64 * 0.07, 1.0);
            }
            m.buf
        }
        SoundId::Shy => {
            let mut m = Mix::new(0.45);
            for (i, f) in [1000.0, 1150.0, 1000.0].into_iter().enumerate() {
                m.add(
                    &tone(ToneParams {
                        f0: f,
                        f1: Some(f * 1.1),
                        dur: 0.07,
                        vol: 0.7,
                        kind: WaveKind::Tri,
                        ..Default::default()
                    }),
                    i as f64 * 0.1,
                    1.0,
                );
            }
            m.buf
        }
        SoundId::Cool => {
            let mut m = Mix::new(0.7);
            m.add(
                &tone(ToneParams {
                    f0: 200.0,
                    f1: Some(120.0),
                    dur: 0.4,
                    vol: 0.6,
                    kind: WaveKind::Saw,
                    tau: Some(0.15),
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(&bell(3200.0, 0.3, 0.7, 0.1), 0.18, 1.0);
            m.buf
        }
        SoundId::Tongue => {
            let mut m = Mix::new(0.55);
            m.add(
                &shape(
                    tone(ToneParams {
                        f0: 130.0,
                        f1: Some(100.0),
                        dur: 0.5,
                        vol: 0.8,
                        kind: WaveKind::Saw,
                        am: 0.9,
                        am_hz: 55.0,
                        ..Default::default()
                    }),
                    |u| (u * 10.0).min((1.0 - u) * 4.0).min(1.0),
                ),
                0.0,
                1.0,
            );
            m.add(
                &shape(
                    noise(NoiseParams {
                        dur: 0.5,
                        vol: 0.5,
                        hp: Some(800.0),
                        lp: Some(4000.0),
                        seed: 41,
                        ..Default::default()
                    }),
                    |u| (u * 10.0).min((1.0 - u) * 4.0).min(1.0),
                ),
                0.0,
                1.0,
            );
            m.buf
        }
        SoundId::Code => {
            let mut m = Mix::new(1.1);
            let mut rnd = ChaCha8Rng::seed_from_u64(42);
            let mut t = 0.0;
            let key_freqs = [900.0, 1100.0, 1300.0];
            for _ in 0..11 {
                let seed = rnd.gen_range(1..=999);
                m.add(
                    &noise(NoiseParams {
                        dur: 0.02,
                        vol: 0.9,
                        hp: Some(1200.0),
                        lp: Some(5000.0),
                        tau: Some(0.005),
                        seed,
                        ..Default::default()
                    }),
                    t,
                    1.0,
                );
                let f = *key_freqs.choose(&mut rnd).unwrap();
                m.add(
                    &tone(ToneParams {
                        f0: f,
                        dur: 0.015,
                        vol: 0.3,
                        tau: Some(0.004),
                        ..Default::default()
                    }),
                    t,
                    1.0,
                );
                t += rnd.gen_range(0.05..0.11);
            }
            m.add(
                &tone(ToneParams {
                    f0: 1500.0,
                    f1: Some(1500.0),
                    dur: 0.1,
                    vol: 0.6,
                    tau: Some(0.04),
                    ..Default::default()
                }),
                t + 0.05,
                1.0,
            );
            m.buf
        }
        SoundId::Loading => {
            let mut m = Mix::new(1.0);
            for (i, f) in [600.0, 700.0, 800.0, 950.0].into_iter().enumerate() {
                m.add(
                    &tone(ToneParams {
                        f0: f,
                        f1: Some(f),
                        dur: 0.09,
                        vol: 0.8,
                        kind: WaveKind::Square,
                        tau: Some(0.06),
                        ..Default::default()
                    }),
                    i as f64 * 0.15,
                    0.5,
                );
            }
            m.buf
        }
        SoundId::Dizzy => tone(ToneParams {
            f0: 0.0,
            f1: Some(0.0),
            dur: 0.95,
            vol: 0.8,
            kind: WaveKind::Tri,
            fn_pitch: Some(&|t| (360.0 - 120.0 * t) * (1.0 + 0.4 * (TAU * 6.5 * t).sin())),
            ..Default::default()
        }),
        SoundId::Curious => {
            let mut m = Mix::new(0.45);
            m.add(
                &tone(ToneParams {
                    f0: 380.0,
                    f1: Some(460.0),
                    dur: 0.15,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    ..Default::default()
                }),
                0.0,
                1.0,
            );
            m.add(
                &tone(ToneParams {
                    f0: 460.0,
                    f1: Some(720.0),
                    dur: 0.22,
                    vol: 0.8,
                    kind: WaveKind::Tri,
                    ..Default::default()
                }),
                0.17,
                1.0,
            );
            m.buf
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_all_sfx_synthesize_cleanly() {
        let mut bank = SoundBank::default();
        bank.synthesize_all();
        assert_eq!(bank.len(), 56);

        for id in SoundId::ALL {
            let buf = bank.synthesize(id);
            assert!(!buf.is_empty(), "{id:?} produced empty buffer");
            let mut peak = 0.0_f32;
            for &s in buf.iter() {
                assert!(s.is_finite(), "{id:?} has NaN or Inf sample");
                assert!(
                    (-1.0..=1.0).contains(&s),
                    "{id:?} sample {s} out of [-1.0, 1.0]"
                );
                peak = peak.max(s.abs());
            }
            assert!(peak > 0.0, "{id:?} produced silent buffer");
        }
    }
}
