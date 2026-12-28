//! Sound: classic casino effects and a soft lounge loop, all synthesized at startup (no audio files, so
//! nothing to license and nothing added to the web download). The player's own actions (gambling, buying,
//! upgrading) are loud and clear; battle sounds are quiet and rate-limited; the music plays between rounds.
use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};
use macroquad::prelude::*;
use std::cell::RefCell;
use crate::units::{Look, Shot};
use std::f32::consts::TAU;

const SR: f32 = 22050.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sfx {
    // the player's actions: loud and clear
    Chip, Click, Spin, ReelStop, Roulette, Card, Win, BigWin, Lose, Buy, Upgrade, Sell, Deny, WaveStart, WaveClear, Evolve, Legend,
    // troop voices when bought, and tower sounds when placed
    CampFall, CasinoFall, Caveman, Sling, HighRoller, Grunt, Hup, Roar, Trumpet, MammothCall, Wings, Hooves, Ignite, Creak, Clank, Engine, PowerUp, Shuffle, Dice, Frost, Splash, Jingle,
    // the battle: quiet, and never more than a few a second
    Shot, Pop, Boom, CasinoHit, CampHit, Thud, Slash, Stomp, Throw, Twang, Whoosh, Bang, Pew, Zap,
}

const ALL: &[Sfx] = &[
    Sfx::Chip, Sfx::Click, Sfx::Spin, Sfx::ReelStop, Sfx::Roulette, Sfx::Card, Sfx::Win, Sfx::BigWin, Sfx::Lose, Sfx::Buy,
    Sfx::Upgrade, Sfx::Sell, Sfx::Deny, Sfx::WaveStart, Sfx::WaveClear, Sfx::Evolve, Sfx::Legend,
    Sfx::CampFall, Sfx::CasinoFall, Sfx::Caveman, Sfx::Sling, Sfx::HighRoller, Sfx::Grunt, Sfx::Hup, Sfx::Roar, Sfx::Trumpet, Sfx::MammothCall, Sfx::Wings, Sfx::Hooves, Sfx::Ignite, Sfx::Creak, Sfx::Clank, Sfx::Engine,
    Sfx::PowerUp, Sfx::Shuffle, Sfx::Dice, Sfx::Frost, Sfx::Splash, Sfx::Jingle,
    Sfx::Shot, Sfx::Pop, Sfx::Boom, Sfx::CasinoHit, Sfx::CampHit, Sfx::Thud, Sfx::Slash, Sfx::Stomp, Sfx::Throw, Sfx::Twang, Sfx::Whoosh,
    Sfx::Bang, Sfx::Pew, Sfx::Zap,
];

impl Sfx {
    /// (volume, shortest gap in seconds between two plays of this sound).
    fn mix(self) -> (f32, f32) {
        match self {
            Sfx::Shot => (0.10, 0.09),
            Sfx::Pop => (0.12, 0.07),
            Sfx::Boom => (0.18, 0.15),
            Sfx::CasinoHit | Sfx::CampHit => (0.28, 0.3),
            Sfx::CampFall | Sfx::CasinoFall => (0.6, 1.),
            Sfx::Thud | Sfx::Slash | Sfx::Stomp | Sfx::Throw | Sfx::Twang | Sfx::Whoosh | Sfx::Bang | Sfx::Pew | Sfx::Zap => (0.12, 0.12),
            Sfx::ReelStop => (0.3, 0.04),
            Sfx::Buy => (0.35, 0.06),
            Sfx::WaveStart | Sfx::WaveClear => (0.5, 0.5),
            Sfx::Caveman | Sfx::Sling | Sfx::Grunt | Sfx::Hup | Sfx::Roar | Sfx::Trumpet | Sfx::MammothCall | Sfx::Wings | Sfx::Engine => (0.55, 0.1),
            Sfx::Spin | Sfx::Roulette => (0.45, 0.2),
            Sfx::Lose => (0.4, 0.2),
            Sfx::Card => (0.45, 0.04),
            _ => (0.7, 0.04),
        }
    }
}

const MUSIC_FADE: f32 = 0.2; // volume change per second (it fades in at startup and follows the slider)
const MUSIC_MAX: f32 = 0.35; // the music at 100%: it's meant to sit quietly under everything

/// The battle track: a seamless 29-second loop (made with code, so nothing to license).
const BATTLE_MUSIC: &[u8] = include_bytes!("../assets/sfx/music_battle.wav");

struct Tune { sound: Sound, volume: f32, on: bool }

/// `music` is the lounge loop, then the battle track.
struct Audio { sounds: Vec<Sound>, last: Vec<f64>, music: [Tune; 2] }

thread_local! {
    static AUDIO: RefCell<Option<Audio>> = const { RefCell::new(None) };
    /// Player volumes 0..1: music, sound effects, battle sounds.
    static VOLUME: std::cell::Cell<[f32; 3]> = const { std::cell::Cell::new([0.25, 0.8, 0.7]) };
}

/// Applies the player's volumes (percent: music, sound effects, battle sounds).
pub fn set_volumes(v: [u8; 3]) {
    VOLUME.with(|c| c.set(v.map(|p| p as f32 / 100.)));
}

fn is_battle(s: Sfx) -> bool {
    s.mix().0 < 0.3 && !matches!(s, Sfx::ReelStop) // the quiet ones are the battle
}

/// Synthesizes and loads every sound. Until this runs (and in tests) `play` and `music` do nothing.
/// Every sound pre-rendered by `synth` / `lounge` (in `ALL` order, then the music): synthesizing them takes
/// seconds on a phone. Rebuild after changing a sound: `cargo test --release write_sounds -- --ignored`
/// (`blob_matches_the_synth` fails until you do).
const BLOB: &[u8] = include_bytes!("../assets/sfx/sounds.bin");

/// Splits `BLOB` into its WAV files: a u32 count, then each file as a u32 length and its bytes.
fn unpack(blob: &[u8]) -> Vec<&[u8]> {
    let u32_at = |i: usize| blob.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
    let mut out = vec![];
    let mut at = 4;
    for _ in 0..u32_at(0) {
        let len = u32_at(at);
        let Some(file) = blob.get(at + 4..at + 4 + len) else { break };
        out.push(file);
        at += 4 + len;
    }
    out
}

#[cfg(test)]
fn pack(files: &[Vec<u8>]) -> Vec<u8> {
    let mut out = (files.len() as u32).to_le_bytes().to_vec();
    for f in files {
        out.extend_from_slice(&(f.len() as u32).to_le_bytes());
        out.extend_from_slice(f);
    }
    out
}

pub async fn load() {
    let files = unpack(BLOB);
    let fresh; // a stale blob (sounds added or removed) falls back to synthesizing
    let files: Vec<&[u8]> = if files.len() == ALL.len() + 1 {
        files
    } else {
        fresh = ALL.iter().map(|&s| wav(&synth(s))).chain([wav(&lounge())]).collect::<Vec<_>>();
        fresh.iter().map(|f| f.as_slice()).collect()
    };
    let mut sounds = vec![];
    for file in &files[..ALL.len()] {
        let Ok(snd) = load_sound_from_bytes(file).await else { return };
        sounds.push(snd);
    }
    let Ok(lounge) = load_sound_from_bytes(files[ALL.len()]).await else { return };
    let Ok(battle) = load_sound_from_bytes(&full_rate(BATTLE_MUSIC)).await else { return };
    let music = [lounge, battle].map(|sound| Tune { sound, volume: 0., on: false });
    let last = vec![f64::MIN; ALL.len()];
    AUDIO.with(|a| *a.borrow_mut() = Some(Audio { sounds, last, music }));
}

/// Doubles one of our 22050 Hz mono WAVs to 44100 Hz with smooth in-between samples: the desktop audio library
/// just repeats samples (unevenly), which crackles. Browsers convert properly, so the web build skips it.
fn full_rate(wav: &[u8]) -> Vec<u8> {
    if cfg!(target_arch = "wasm32") {
        return wav.to_vec();
    }
    let s: Vec<i16> = wav[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
    let size = s.len() as u32 * 4;
    let mut out = wav[..44].to_vec();
    out[4..8].copy_from_slice(&(36 + size).to_le_bytes());
    out[24..28].copy_from_slice(&44_100u32.to_le_bytes());
    out[28..32].copy_from_slice(&88_200u32.to_le_bytes());
    out[40..44].copy_from_slice(&size.to_le_bytes());
    for (i, &a) in s.iter().enumerate() {
        let b = s[(i + 1) % s.len()]; // the last sample leads back into the first, because it loops
        out.extend(a.to_le_bytes());
        out.extend((((a as i32 + b as i32) / 2) as i16).to_le_bytes());
    }
    out
}

pub fn play(s: Sfx) {
    AUDIO.with(|a| {
        let mut a = a.borrow_mut();
        let Some(a) = a.as_mut() else { return };
        let i = ALL.iter().position(|&x| x == s).unwrap();
        let (volume, gap) = s.mix();
        let volume = volume * VOLUME.with(|c| c.get())[if is_battle(s) { 2 } else { 1 }];
        if volume <= 0. {
            return;
        }
        let now = get_time();
        if now - a.last[i] < gap as f64 {
            return;
        }
        a.last[i] = now;
        play_sound(&a.sounds[i], PlaySoundParams { looped: false, volume });
    });
}

/// Keeps the battle track (`battle`) or the lounge loop playing at the player's music volume, easing from one to
/// the other. A track that has faded out stops, so it starts from the top next time. Call once a frame.
pub fn music(battle: bool, dt: f32) {
    let target = MUSIC_MAX * VOLUME.with(|c| c.get())[0];
    AUDIO.with(|a| {
        let mut a = a.borrow_mut();
        let Some(a) = a.as_mut() else { return };
        for (i, t) in a.music.iter_mut().enumerate() {
            let wanted = (i == 1) == battle;
            if wanted && !t.on {
                play_sound(&t.sound, PlaySoundParams { looped: true, volume: 0. });
                t.on = true;
            }
            let goal = if wanted { target } else { 0. };
            let next = t.volume + (goal - t.volume).clamp(-MUSIC_FADE * dt, MUSIC_FADE * dt);
            if next != t.volume {
                t.volume = next;
                set_sound_volume(&t.sound, next);
            }
            if !wanted && t.on && t.volume <= 0. {
                stop_sound(&t.sound);
                t.on = false;
            }
        }
    });
}

// ---------- synthesis ----------

fn sine(f: f32, t: f32) -> f32 {
    (TAU * f * t).sin()
}

/// Attack then exponential decay.
fn env(t: f32, attack: f32, decay: f32) -> f32 {
    if t < 0. { 0. } else if t < attack { t / attack } else { (-(t - attack) / decay).exp() }
}

/// Deterministic white noise in -1..1.
struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2. - 1.
    }
}

fn buffer(secs: f32) -> Vec<f32> {
    vec![0.; (secs * SR) as usize]
}

/// Adds `voice(t)` (t = seconds since `start`) into `buf` from `start` for `len` seconds.
fn add(buf: &mut [f32], start: f32, len: f32, mut voice: impl FnMut(f32) -> f32) {
    let (a, b) = ((start * SR) as usize, (((start + len) * SR) as usize).min(buf.len()));
    for i in a..b {
        buf[i] += voice(i as f32 / SR - start);
    }
}

/// A metallic bell / coin ping: inharmonic partials with a quick decay.
fn bell(f: f32, t: f32, decay: f32) -> f32 {
    (sine(f, t) + 0.45 * sine(2.76 * f, t) + 0.2 * sine(5.4 * f, t)) * env(t, 0.002, decay)
}

/// A soft electric-piano note: a sine with a bright, fast-fading overtone.
fn keys(f: f32, t: f32, decay: f32) -> f32 {
    (sine(f, t) + 0.35 * sine(2. * f, t) * env(t, 0.004, 0.15) + 0.1 * sine(3. * f, t) * env(t, 0.002, 0.06)) * env(t, 0.006, decay)
}

/// A soft wooden mallet (marimba-like): a round fundamental and a faint overtone that dies at once.
fn mallet(f: f32, t: f32, decay: f32) -> f32 {
    (sine(f, t) + 0.12 * sine(3.9 * f, t) * env(t, 0.002, 0.02)) * env(t, 0.004, decay)
}

/// A vibraphone-like chime: a pure tone with a slow shimmer and a gentle tail.
fn chime(f: f32, t: f32, decay: f32) -> f32 {
    (sine(f, t) + 0.15 * sine(2. * f, t) * env(t, 0.003, 0.12)) * (1. + 0.12 * sine(5.5, t)) * env(t, 0.006, decay)
}

/// Heavily filtered noise: a soft brush or whoosh rather than a hiss (`k` small = darker).
fn hush(n: &mut Noise, lp: &mut f32, k: f32) -> f32 {
    *lp += (n.next() - *lp) * k;
    *lp
}

/// A few soft, warm coin taps on a pentatonic scale (no metallic ring).
fn taps(buf: &mut [f32], start: f32, count: usize, spread: f32, seed: u32) {
    let mut n = Noise(seed);
    let scale = [1046.5, 1174.7, 1318.5, 1568., 1760.];
    for k in 0..count {
        let at = start + k as f32 * spread * (0.8 + 0.2 * n.next().abs());
        let f = scale[(n.next().abs() * scale.len() as f32) as usize % scale.len()];
        let amp = 0.3 * (1. - k as f32 / count as f32 * 0.5);
        add(buf, at, 0.3, |t| mallet(f, t, 0.07) * amp);
    }
}

/// Soft mallet taps that slow down: reels spinning, or a roulette ball circling.
fn rolling(buf: &mut [f32], until: f32, f: f32, amp: f32) {
    let mut at = 0.;
    while at < until {
        let a = amp * (1. - 0.5 * at / until);
        add(buf, at, 0.08, |t| mallet(f, t, 0.02) * a);
        at += 0.045 + 0.09 * (at / until).powi(2);
    }
}

const FLAP_GAP: f32 = 0.75; // seconds between the flyers' wing beats
const C5: f32 = 523.25;
const E5: f32 = 659.26;
const G5: f32 = 783.99;
const C6: f32 = 1046.5;
const E6: f32 = 1318.5;

fn synth(s: Sfx) -> Vec<f32> {
    let mut n = Noise(0x9e37_79b9 ^ s as u32);
    let mut lp = 0.;
    let mut b;
    match s {
        Sfx::Chip => {
            // two soft wooden "toks", like chips set down on felt
            b = buffer(0.16);
            add(&mut b, 0., 0.1, |t| mallet(880., t, 0.035) * 0.6 + mallet(1320., t, 0.02) * 0.2);
            add(&mut b, 0.05, 0.1, |t| mallet(990., t, 0.03) * 0.35);
        }
        Sfx::Click => return pcm(include_bytes!("../assets/sfx/click.wav")), // user-supplied button_click.mp3, trimmed
        Sfx::Spin => {
            b = buffer(1.3);
            rolling(&mut b, 1.1, 700., 0.35);
            add(&mut b, 0., 1.2, |t| hush(&mut n, &mut lp, 0.02) * env(t, 0.15, 0.5) * 0.6);
        }
        Sfx::ReelStop => {
            // a soft, muffled tap as each reel settles
            b = buffer(0.15);
            add(&mut b, 0., 0.15, |t| mallet(300., t, 0.04) * 0.5 + sine(140., t) * env(t, 0.006, 0.035) * 0.4);
        }
        Sfx::Roulette => {
            b = buffer(2.6);
            rolling(&mut b, 2.15, 1400., 0.25);
            add(&mut b, 2.2, 0.35, |t| mallet(700., t, 0.12) * 0.5 + mallet(1050., t, 0.08) * 0.25);
        }
        Sfx::Card => return pcm(include_bytes!("../assets/sfx/card_deal.wav")), // user-supplied card_being_dealt.wav
        Sfx::Win => {
            b = buffer(1.4);
            for (k, f) in [C5, E5, G5].into_iter().enumerate() {
                add(&mut b, k as f32 * 0.1, 1.2, |t| chime(f, t, 0.5) * 0.4);
            }
            taps(&mut b, 0.32, 5, 0.08, 11);
        }
        Sfx::BigWin => {
            b = buffer(2.6);
            for (k, f) in [C5, E5, G5, C6, E6].into_iter().enumerate() {
                add(&mut b, k as f32 * 0.11, 2., |t| chime(f, t, 0.9) * 0.35);
            }
            for f in [C5, G5, E6] {
                add(&mut b, 0.6, 2., |t| chime(f, t, 1.2) * 0.15);
            }
            taps(&mut b, 0.65, 8, 0.09, 23);
        }
        Sfx::Lose => {
            // a soft, friendly "aww" (two falling notes), never punishing
            b = buffer(0.55);
            add(&mut b, 0., 0.25, |t| keys(392. * (1. - 0.01 * sine(6., t)), t, 0.18) * 0.5);
            add(&mut b, 0.2, 0.35, |t| keys(311.1 * (1. - 0.01 * sine(6., t)), t, 0.25) * 0.5);
        }
        Sfx::Buy => {
            // a mellow two-note "bum-bum" in the low register, with a slow attack so it never pings
            b = buffer(0.6);
            add(&mut b, 0., 0.45, |t| mallet(C5 / 2., t, 0.14) * (t / 0.015).min(1.) * 0.5);
            add(&mut b, 0.07, 0.5, |t| mallet(G5 / 2., t, 0.18) * (t / 0.015).min(1.) * 0.45);
        }
        Sfx::Upgrade => {
            b = buffer(1.);
            for (k, f) in [C5, E5, G5, C6].into_iter().enumerate() {
                add(&mut b, k as f32 * 0.07, 0.5, |t| mallet(f, t, 0.18) * 0.45);
            }
            add(&mut b, 0.21, 0.8, |t| chime(C6, t, 0.5) * 0.2);
        }
        Sfx::Sell => {
            b = buffer(0.7);
            for (k, f) in [G5, E5, C5].into_iter().enumerate() {
                add(&mut b, k as f32 * 0.08, 0.4, |t| mallet(f, t, 0.15) * 0.45);
            }
        }
        Sfx::Deny => {
            // a low, round "bwop"
            b = buffer(0.2);
            add(&mut b, 0., 0.2, |t| sine(220. - 120. * t, t) * env(t, 0.008, 0.06) * 0.5);
        }
        Sfx::WaveStart => return pcm(include_bytes!("../assets/sfx/wave_start.wav")), // user-supplied wave_start.mp3
        Sfx::WaveClear => return pcm(include_bytes!("../assets/sfx/wave_clear.wav")), // user-supplied wave_clear.mp3
        Sfx::Evolve => {
            b = buffer(2.4);
            for (k, f) in [C5, E5, G5, C6, E6].into_iter().enumerate() {
                add(&mut b, k as f32 * 0.1, 2., |t| chime(f, t, 1.) * 0.35);
            }
        }
        Sfx::Legend => {
            // a slow, soft rising shimmer with a few sparkles
            b = buffer(1.6);
            add(&mut b, 0., 1.3, |t| (TAU * (500. * (2f32.powf(t) - 1.) / 2f32.ln()) + 3. * sine(6., t)).sin() * env(t, 0.25, 0.5) * 0.3);
            for (k, f) in [1568., 1760., 2093.].into_iter().enumerate() {
                add(&mut b, 0.4 + k as f32 * 0.15, 0.8, |t| chime(f, t, 0.4) * 0.15);
            }
        }
        Sfx::Shot => {
            b = buffer(0.08);
            add(&mut b, 0., 0.08, |t| hush(&mut n, &mut lp, 0.15) * env(t, 0.002, 0.012) * 0.6 + sine(260., t) * env(t, 0.002, 0.02) * 0.4);
        }
        Sfx::Pop => {
            b = buffer(0.1);
            add(&mut b, 0., 0.1, |t| sine(520. - 1800. * t, t) * env(t, 0.004, 0.03) * 0.6);
        }
        Sfx::Boom => {
            b = buffer(0.5);
            add(&mut b, 0., 0.5, |t| hush(&mut n, &mut lp, 0.03) * env(t, 0.005, 0.12) * 2. + sine(55., t) * env(t, 0.005, 0.18) * 0.7);
        }
        Sfx::CasinoHit => {
            b = buffer(0.4);
            add(&mut b, 0., 0.4, |t| sine(90. - 50. * t, t) * env(t, 0.004, 0.12) * 0.9 + hush(&mut n, &mut lp, 0.05) * env(t, 0.002, 0.03) * 0.3);
        }
        Sfx::CampHit => {
            // wood splintering on the goblin camp's walls
            b = buffer(0.3);
            add(&mut b, 0., 0.3, |t| mallet(170., t, 0.05) * 0.7 + hush(&mut n, &mut lp, 0.2) * env(t, 0.002, 0.04) * 0.5);
            add(&mut b, 0.04, 0.1, |t| mallet(260., t, 0.03) * 0.3);
        }
        Sfx::CampFall => {
            // the camp collapses (rumble and tumbling timbers), then a bright victory flourish
            b = buffer(2.2);
            add(&mut b, 0., 1.2, |t| hush(&mut n, &mut lp, 0.03) * env(t, 0.01, 0.4) * 1.5 + sine(50., t) * env(t, 0.01, 0.35) * 0.6);
            for (k, at) in [0.1, 0.22, 0.31, 0.45, 0.52].into_iter().enumerate() {
                add(&mut b, at, 0.2, |t| mallet(150. + 40. * k as f32, t, 0.06) * 0.5);
            }
            for (k, f) in [C5, E5, G5, C6].into_iter().enumerate() {
                add(&mut b, 0.7 + k as f32 * 0.1, 1.3, |t| chime(f, t, 0.6) * (t / 0.02).min(1.) * 0.3);
            }
        }
        Sfx::CasinoFall => {
            // the casino crumbles: a deep rumble and a sad, sliding "wah-wah-wahhh"
            b = buffer(2.6);
            add(&mut b, 0., 1.4, |t| hush(&mut n, &mut lp, 0.025) * env(t, 0.01, 0.5) * 1.5 + sine(45., t) * env(t, 0.01, 0.45) * 0.6);
            for (k, f) in [392., 370., 349.2].into_iter().enumerate() {
                add(&mut b, 0.5 + k as f32 * 0.35, 0.35, |t| keys(f, t, 0.25) * 0.4);
            }
            add(&mut b, 1.55, 1., |t| keys(329.6 * (1. - 0.03 * t) * (1. + 0.012 * sine(5., t)), t, 0.6) * 0.45);
        }
        // ---- troop voices (on purchase) ----
        Sfx::Caveman => return pcm(include_bytes!("../assets/sfx/tribal_drum.wav")), // user-supplied
        Sfx::Sling => {
            // the user's lasso_whoosh.wav: the whirl builds to its peak by 1.6s; cut the tail there and fade out
            let mut b = pcm(include_bytes!("../assets/sfx/lasso_whoosh.wav"));
            b.truncate((1.8 * SR) as usize);
            let (len, fade) = (b.len(), (0.2 * SR) as usize);
            b.iter_mut().skip(len.saturating_sub(fade)).enumerate().for_each(|(i, x)| *x *= 1. - i as f32 / fade as f32);
            return b;
        }
        Sfx::HighRoller => return pcm(include_bytes!("../assets/sfx/highroller.wav")), // user-supplied
        Sfx::Grunt => {
            // the caveman pounds his club on the ground twice (no voice: the recorded grunts all sounded off)
            let knock = pcm(include_bytes!("../assets/sfx/club_thud.wav"));
            let at = (0.28 * SR) as usize;
            let mut b = vec![0.; at + knock.len()];
            b.iter_mut().zip(&knock).for_each(|(o, x)| *o += x * 0.8);
            b[at..].iter_mut().zip(&knock).for_each(|(o, x)| *o += x);
            level(&mut b);
            return b;
        }
        Sfx::Hup => return pcm(include_bytes!("../assets/sfx/gear_up.wav")), // foot soldiers: belt and gear rattling, not a voice
        // real recordings (CC0 / public domain, see assets/sfx/CREDITS.md): synthesized animals sounded off
        Sfx::Roar => return pcm(include_bytes!("../assets/sfx/dino_rider.wav")), // user-supplied
        Sfx::Trumpet => return pcm(include_bytes!("../assets/sfx/elephant_trumpet.wav")),
        Sfx::MammothCall => {
            // the same trumpet minus its first 0.25s, with a short fade so the cut doesn't click
            let mut b = pcm(include_bytes!("../assets/sfx/elephant_trumpet.wav")).split_off((0.25 * SR) as usize);
            let fade = (0.005 * SR) as usize;
            b.iter_mut().take(fade).enumerate().for_each(|(i, x)| *x *= i as f32 / fade as f32);
            return b;
        }
        Sfx::Wings => {
            // three wing beats, FLAP_GAP apart
            let flap = pcm(include_bytes!("../assets/sfx/wings.wav"));
            let mut b = buffer(2. * FLAP_GAP + flap.len() as f32 / SR);
            for k in 0..3 {
                let at = (k as f32 * FLAP_GAP * SR) as usize;
                b[at..at + flap.len()].iter_mut().zip(&flap).for_each(|(o, x)| *o += x);
            }
            level(&mut b);
            return b;
        }
        Sfx::Hooves => {
            // a horse galloping in
            b = buffer(0.75);
            for (k, at) in [0., 0.09, 0.18, 0.42, 0.51, 0.6].into_iter().enumerate() {
                let f = if k % 2 == 0 { 520. } else { 660. };
                add(&mut b, at, 0.12, |t| mallet(f, t, 0.03) * 0.5 + sine(120., t) * env(t, 0.002, 0.03) * 0.4);
            }
        }
        Sfx::Ignite => {
            // the torch catches, then burns for a moment
            let (catch, burn) = (pcm(include_bytes!("../assets/sfx/ignite.wav")), pcm(include_bytes!("../assets/sfx/fire_burn.wav")));
            let at = (0.3 * SR) as usize;
            let mut b = vec![0.; (at + burn.len()).max(catch.len())];
            b.iter_mut().zip(&catch).for_each(|(o, x)| *o += x);
            b[at..].iter_mut().zip(&burn).for_each(|(o, x)| *o += x * 0.6);
            level(&mut b);
            return b;
        }
        Sfx::Creak => {
            // a wooden siege engine creaking, then settling with a thunk
            b = buffer(0.75);
            voice(&mut b, 0., 0.55, |t| 70. + 25. * sine(1.5, t), &[(450., 150.), (1100., 200.)], |t| env(t, 0.12, 0.25) * (0.6 + 0.4 * sine(9., t)));
            add(&mut b, 0.5, 0.2, |t| mallet(180., t, 0.06) * 0.8);
        }
        Sfx::Clank => {
            // a gun being loaded: "ka-chunk"
            b = buffer(0.4);
            add(&mut b, 0., 0.15, |t| mallet(330., t, 0.04) * 0.6 + sine(90., t) * env(t, 0.002, 0.04) * 0.5);
            add(&mut b, 0.17, 0.2, |t| mallet(250., t, 0.05) * 0.7 + sine(80., t) * env(t, 0.002, 0.05) * 0.6);
        }
        Sfx::Engine => {
            // a motor revving up
            b = buffer(1.);
            voice(&mut b, 0., 1., |t| 38. + 34. * (t / 0.45).min(1.), &[(300., 200.), (700., 250.)], |t| env(t, 0.1, 0.4) * (0.8 + 0.2 * sine(19., t)));
        }
        Sfx::PowerUp => {
            // a sci-fi power-up hum
            b = buffer(0.8);
            let mut ph = 0.;
            add(&mut b, 0., 0.55, |t| {
                ph = (ph + 220. * 4f32.powf(t / 0.5) / SR).fract();
                (TAU * ph).sin() * env(t, 0.05, 0.3) * (0.75 + 0.25 * sine(12., t)) * 0.4
            });
            add(&mut b, 0.42, 0.35, |t| chime(1760., t, 0.18) * 0.2);
        }
        // ---- troop attacks (quiet, battle volume) ----
        Sfx::Thud => return pcm(include_bytes!("../assets/sfx/club_thud.wav")),
        Sfx::Slash => {
            b = buffer(0.13);
            band(&mut b, 0., 0.12, 0.4, 0.08, 1., 0);
        }
        Sfx::Stomp => {
            b = buffer(0.25);
            add(&mut b, 0., 0.25, |t| sine(70. - 30. * t, t) * env(t, 0.003, 0.09) + hush(&mut n, &mut lp, 0.03) * env(t, 0.002, 0.05) * 0.8);
        }
        Sfx::Throw => return pcm(include_bytes!("../assets/sfx/throw_swish.wav")),
        Sfx::Twang => {
            // a plucked bowstring (Karplus-Strong)
            b = buffer(0.3);
            let p = (SR / 196.) as usize;
            let mut line: Vec<f32> = (0..p).map(|_| n.next()).collect();
            for (i, s) in b.iter_mut().enumerate() {
                let (j, k) = (i % p, (i + 1) % p);
                let out = line[j];
                line[j] = 0.996 * 0.5 * (line[j] + line[k]);
                *s = out * 0.5;
            }
        }
        Sfx::Whoosh => return pcm(include_bytes!("../assets/sfx/fire_whoosh.wav")),
        Sfx::Bang => {
            b = buffer(0.15);
            add(&mut b, 0., 0.15, |t| hush(&mut n, &mut lp, 0.3) * env(t, 0.001, 0.02) + sine(150. - 200. * t, t) * env(t, 0.002, 0.04) * 0.7);
        }
        Sfx::Pew => {
            b = buffer(0.15);
            let mut ph = 0.;
            add(&mut b, 0., 0.15, |t| {
                ph = (ph + 1100. * (0.32f32).powf(t / 0.15) / SR).fract();
                (TAU * ph).sin() * env(t, 0.002, 0.06)
            });
        }
        Sfx::Zap => {
            b = buffer(0.25);
            add(&mut b, 0., 0.25, |t| (TAU * (500. - 600. * t) * t + 6. * sine(70., t)).sin() * env(t, 0.005, 0.1));
        }
        // ---- towers (on placing) ----
        Sfx::Shuffle => {
            // a dealer riffling a deck, then squaring it with a swish
            b = buffer(0.75);
            let mut at = 0.;
            let mut k = 0;
            while at < 0.5 {
                flick(&mut b, at, 0.3 + 0.5 * at, k);
                at += 0.016 + 0.004 * Noise(k * 31 + 7).next().abs();
                k += 1;
            }
            band(&mut b, 0.52, 0.2, 0.45, 0.06, 0.7, 3);
        }
        Sfx::Dice => {
            // two dice tumbling across a table
            b = buffer(0.5);
            for (d, f) in [(0., 1700.), (0.03, 2100.)] {
                for (k, at) in [0., 0.12, 0.2, 0.26, 0.3, 0.33].into_iter().enumerate() {
                    let a = 0.5 * (1. - k as f32 * 0.14);
                    add(&mut b, d + at, 0.06, |t| mallet(f, t, 0.015) * a + sine(500., t) * env(t, 0.001, 0.01) * a * 0.5);
                }
            }
        }
        Sfx::Frost => {
            // the user's cold_deck.wav: its first 0.9s (the rest is near-silent tail), faded out
            let mut b = pcm(include_bytes!("../assets/sfx/cold_deck.wav"));
            b.truncate((0.9 * SR) as usize);
            let (len, fade) = (b.len(), (0.2 * SR) as usize);
            b.iter_mut().skip(len.saturating_sub(fade)).enumerate().for_each(|(i, x)| *x *= 1. - i as f32 / fade as f32);
            level(&mut b);
            return b;
        }
        Sfx::Splash => {
            // something big dropping into water, then bubbles
            b = buffer(0.5);
            add(&mut b, 0., 0.35, |t| hush(&mut n, &mut lp, (0.4 - t).max(0.05)) * env(t, 0.003, 0.12));
            for at in [0.12, 0.19, 0.27, 0.34] {
                add(&mut b, at, 0.05, |t| sine(300. + 12000. * t, t) * env(t, 0.003, 0.015) * 0.3);
            }
        }
        Sfx::Jingle => {
            // a jester's bells
            b = buffer(0.6);
            for k in 0..6 {
                let f = if k % 2 == 0 { 2350. } else { 2800. };
                add(&mut b, k as f32 * 0.06, 0.25, |t| chime(f, t, 0.12) * 0.3);
            }
        }
    }
    soften(&mut b);
    normalize(&mut b, 0.9);
    b
}

/// A voiced sound (throat, trunk, motor): the harmonics of `f0(t)` shaped by formant peaks (centre, width).
fn voice(buf: &mut [f32], start: f32, len: f32, f0: impl Fn(f32) -> f32, formants: &[(f32, f32)], amp: impl Fn(f32) -> f32) {
    let mut ph = 0f32;
    add(buf, start, len, |t| {
        let f = f0(t);
        ph = (ph + f / SR).fract();
        let mut s = 0.;
        let mut k = 1.;
        while k * f < 4000. {
            let w: f32 = formants.iter().map(|&(c, bw)| (-((k * f - c) / bw).powi(2)).exp()).sum();
            s += (TAU * k * ph).sin() * w / k.sqrt();
            k += 1.;
        }
        s * amp(t)
    });
}

/// A swell of band-passed noise (between two low-pass filters): swishes, whooshes, pages.
fn band(buf: &mut [f32], start: f32, len: f32, hi: f32, lo: f32, amp: f32, seed: u32) {
    let mut n = Noise(0x51ed_270b ^ seed);
    let (mut l1, mut l2) = (0., 0.);
    add(buf, start, len, |t| {
        l1 += (n.next() - l1) * hi;
        l2 += (l1 - l2) * lo;
        (l1 - l2) * (std::f32::consts::PI * t / len).sin().powi(2) * amp
    });
}

/// One papery flick of a card's edge.
fn flick(buf: &mut [f32], at: f32, amp: f32, seed: u32) {
    let mut n = Noise(seed.wrapping_mul(2654435761) | 1);
    let (mut l1, mut l2) = (0., 0.);
    add(buf, at, 0.012, |t| {
        l1 += (n.next() - l1) * 0.5;
        l2 += (l1 - l2) * 0.1;
        (l1 - l2) * env(t, 0.0005, 0.003) * amp
    });
}

/// The sound a troop makes when you buy it.
pub fn troop_voice(look: Look) -> Sfx {
    use Look::*;
    match look {
        Caveman => Sfx::Caveman,
        DinoRider => Sfx::Roar,
        Mammoth => Sfx::MammothCall,
        Elephant => Sfx::Trumpet,
        Pterodactyl | Griffin => Sfx::Wings,
        Chariot => Sfx::Hooves,
        Firestarter | Naphtha | Wizard | FireLancer | Flamethrower | Balloon => Sfx::Ignite,
        Catapult | Ram | WarWagon => Sfx::Creak,
        Cannon | Artillery => Sfx::Clank,
        Biplane | Tank | Mech | Titan | Jetpack => Sfx::Engine,
        Trooper | CyberKnight | PlasmaTrooper => Sfx::PowerUp,
        Slinger => Sfx::Sling,
        _ => Sfx::Hup,
    }
}

/// The sound a troop makes when it attacks.
pub fn troop_attack(look: Look, shot: Shot) -> Sfx {
    use Look::*;
    match shot {
        Shot::Melee => match look {
            Mammoth | Elephant | Ram | WarWagon | Tank | Titan | Chariot => Sfx::Stomp,
            Hoplite | Knight | Swashbuckler | CyberKnight => Sfx::Slash,
            _ => Sfx::Thud,
        },
        Shot::Rock | Shot::Javelin | Shot::Boulder | Shot::Bomb => Sfx::Throw,
        Shot::Arrow => Sfx::Twang,
        Shot::Fire => Sfx::Whoosh,
        Shot::Bullet | Shot::Shell => Sfx::Bang,
        Shot::Laser => Sfx::Pew,
        Shot::Plasma => Sfx::Zap,
    }
}

/// The sound a tower makes when you place it.
pub fn tower_voice(name: &str) -> Sfx {
    match name {
        "Card Dealer" => Sfx::Shuffle,
        "Dice Cannon" => Sfx::Dice,
        "Slot Machine" | "Lady Luck" => Sfx::Win,
        "Cold Deck" => Sfx::Frost,
        "High Roller" => Sfx::HighRoller,
        "Roulette" => Sfx::Roulette,
        "Pit Boss" => Sfx::Grunt,
        "Card Shark" => Sfx::Splash,
        "Croupier" => Sfx::Chip,
        "Oracle" => Sfx::Legend,
        "Jester" => Sfx::Jingle,
        _ => Sfx::Buy,
    }
}

/// The samples of a WAV from assets/sfx, mixed to mono, resampled to `SR` and levelled to `LOUDNESS`
/// (downloads arrive at all sorts of levels; `Sfx::mix` sets the real volume). Any channel count and rate, 16- or 24-bit PCM or
/// 32-bit float, so the user can drop in downloaded files as they are.
fn pcm(wav: &[u8]) -> Vec<f32> {
    let u16_at = |i: usize| u16::from_le_bytes([wav[i], wav[i + 1]]);
    let u32_at = |i: usize| u32::from_le_bytes([wav[i], wav[i + 1], wav[i + 2], wav[i + 3]]);
    let (mut fmt, mut data) = ((1, 1, SR as u32, 16), &wav[0..0]);
    let mut i = 12;
    while i + 8 <= wav.len() {
        let len = u32_at(i + 4) as usize;
        match &wav[i..i + 4] {
            b"fmt " => fmt = (u16_at(i + 8), u16_at(i + 10) as usize, u32_at(i + 12), u16_at(i + 22) as usize),
            b"data" => data = &wav[i + 8..(i + 8 + len).min(wav.len())],
            _ => {}
        }
        i += 8 + len + (len & 1);
    }
    let (tag, channels, rate, bits) = fmt;
    let sample = |b: &[u8]| match bits {
        32 if tag == 3 => f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        24 => (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.,
        _ => i16::from_le_bytes([b[0], b[1]]) as f32 / 32_768.,
    };
    let mono: Vec<f32> = data.chunks_exact(channels * bits / 8).map(|f| f.chunks_exact(bits / 8).map(sample).sum::<f32>() / channels as f32).collect();
    // linear resampling, after averaging over the step so downsampling doesn't alias
    let step = rate as f32 / SR;
    let k = step.ceil().max(1.) as usize;
    let smooth: Vec<f32> = (0..mono.len()).map(|i| mono[i..(i + k).min(mono.len())].iter().sum::<f32>() / k as f32).collect();
    let mut out: Vec<f32> = (0..(mono.len() as f32 / step) as usize)
        .map(|n| {
            let p = n as f32 * step;
            let (j, f) = (p as usize, p.fract());
            smooth[j] * (1. - f) + smooth.get(j + 1).copied().unwrap_or(0.) * f
        })
        .collect();
    level(&mut out);
    out
}

/// Rounds off anything harsh: a gentle low-pass (about 3.5 kHz) and short fades so nothing clicks.
fn soften(b: &mut [f32]) {
    let mut lp = 0.;
    for s in b.iter_mut() {
        lp += (*s - lp) * 0.63;
        *s = lp;
    }
    let fade = ((0.003 * SR) as usize).min(b.len() / 2);
    let len = b.len();
    for i in 0..fade {
        let k = i as f32 / fade as f32;
        b[i] *= k;
        b[len - 1 - i] *= k;
    }
}

/// A soft lounge loop: electric piano comping a ii-V-I-VI progression over a walking bass, with
/// brushes and a light ride cymbal. About 11 seconds, seamless.
fn lounge() -> Vec<f32> {
    let beat = 60. / 84.;
    let swing = beat * 0.66; // the "and" of each beat, swung
    // (bass notes for the bar, piano voicing)
    let bars: [([f32; 4], [f32; 4]); 4] = [
        ([146.8, 174.6, 220.0, 196.0], [349.2, 440.0, 523.3, 659.3]), // Dm9
        ([98.0, 123.5, 146.8, 138.6], [349.2, 493.9, 659.3, 440.0]),  // G13
        ([130.8, 164.8, 196.0, 220.0], [329.6, 392.0, 493.9, 587.3]), // Cmaj9
        ([110.0, 138.6, 164.8, 155.6], [392.0, 554.4, 698.5, 466.2]), // A7b9
    ];
    let mut b = buffer(16. * beat + 0.01);
    let mut n = Noise(1234);
    for (bar, (bass, chord)) in bars.iter().enumerate() {
        let t0 = bar as f32 * 4. * beat;
        for (k, &f) in bass.iter().enumerate() {
            add(&mut b, t0 + k as f32 * beat, beat, |t| (sine(f, t) + 0.3 * sine(2. * f, t)) * env(t, 0.01, 0.3) * 0.35);
        }
        // piano: a long chord on beat 1, a short push on the swung "and" of 2
        for &f in chord {
            add(&mut b, t0, 4. * beat, |t| keys(f, t, 1.1) * 0.12);
            add(&mut b, t0 + beat + swing, 1.5 * beat, |t| keys(f, t, 0.25) * 0.08);
        }
        for k in 0..4 {
            let at = t0 + k as f32 * beat;
            // ride: on the beat and the swung "and"
            add(&mut b, at, 0.25, |t| bell(5200., t, 0.05) * 0.03);
            add(&mut b, at + swing, 0.25, |t| bell(5200., t, 0.04) * 0.02);
            // brushes on 2 and 4
            if k % 2 == 1 {
                let mut lp = 0.;
                add(&mut b, at, 0.2, |t| {
                    lp += (n.next() - lp) * 0.3;
                    lp * env(t, 0.01, 0.06) * 0.12
                });
            }
        }
    }
    normalize(&mut b, 0.8);
    b
}

/// How loud every recording is made: the RMS of its loudest 50 ms. Levelling by loudness, not by peak,
/// makes a short click and a long roar sound equally loud (`Sfx::mix` then sets each sound's real volume).
const LOUDNESS: f32 = 0.25;

/// Brings a recording to `LOUDNESS`. Spiky clips (clicks, card snaps) would clip on the way, so a soft limiter
/// rounds off only the tops of their peaks instead of turning the whole clip down.
fn level(b: &mut [f32]) {
    let win = (0.05 * SR) as usize;
    let loudest = b.chunks(win).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).fold(0., f32::max);
    if loudest <= 0. {
        return;
    }
    let (k, knee) = ((LOUDNESS / loudest).min(4.), 0.6); // at most 4x louder, so near-silent hiss isn't blown up
    for x in b.iter_mut() {
        let y = (*x * k).abs();
        let y = if y <= knee { y } else { knee + 0.35 * ((y - knee) / 0.35).tanh() }; // never past 0.95
        *x = y.copysign(*x);
    }
}

fn normalize(b: &mut [f32], peak: f32) {
    let m = b.iter().fold(0f32, |m, &s| m.max(s.abs()));
    if m > 0. {
        b.iter_mut().for_each(|s| *s *= peak / m);
    }
}

/// 16-bit mono PCM WAV.
fn wav(samples: &[f32]) -> Vec<u8> {
    let data = samples.len() as u32 * 2;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&(SR as u32).to_le_bytes());
    out.extend_from_slice(&(SR as u32 * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&((s.clamp(-1., 1.) * 32767.) as i16).to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_renders_clean_audio() {
        for &s in ALL {
            let b = synth(s);
            assert!(!b.is_empty() && b.iter().all(|x| x.is_finite() && x.abs() <= 1.), "{s:?}");
            assert!(b.iter().any(|x| x.abs() > 0.2), "{s:?} is audible");
        }
        let m = lounge();
        assert!(m.len() > SR as usize * 10 && m.iter().all(|x| x.is_finite() && x.abs() <= 1.));
        // the loop must end quietly so it doesn't click when it repeats
        assert!(m[m.len() - 200..].iter().all(|x| x.abs() < 0.2));
        assert_eq!(&wav(&[0.; 4])[..4], b"RIFF");
    }

    #[test]
    fn recordings_of_any_format_play_at_the_right_speed() {
        // one second of stereo 44.1 kHz 16-bit, like a typical download: it must come out as one second of mono
        let (rate, frames) = (44_100u32, 44_100usize);
        let mut w = b"RIFF\0\0\0\0WAVEfmt ".to_vec();
        w.extend(16u32.to_le_bytes());
        w.extend([1u16, 2].iter().flat_map(|v| v.to_le_bytes()));
        w.extend(rate.to_le_bytes());
        w.extend((rate * 4).to_le_bytes());
        w.extend([4u16, 16].iter().flat_map(|v| v.to_le_bytes()));
        w.extend(b"data");
        w.extend(((frames * 4) as u32).to_le_bytes());
        w.extend((0..frames * 2).flat_map(|_| 16_000i16.to_le_bytes()));
        let s = pcm(&w);
        assert_eq!(s.len(), SR as usize, "one second at {SR} Hz");
        assert!(s.iter().all(|&x| (x - LOUDNESS).abs() < 1e-3), "both channels mixed and brought to the standard loudness");
        assert_eq!(pcm(&wav(&[0.5; 1000])).len(), 1000, "the game's own 22 kHz mono keeps its length");
    }

    #[test]
    fn battle_music_loops_smoothly_and_doubles_cleanly() {
        assert_eq!((&BATTLE_MUSIC[..4], &BATTLE_MUSIC[36..40]), (&b"RIFF"[..], &b"data"[..]));
        assert_eq!((&BATTLE_MUSIC[22..24], &BATTLE_MUSIC[24..28]), (&1u16.to_le_bytes()[..], &22_050u32.to_le_bytes()[..]));
        let samples = |w: &[u8]| w[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as i32).collect::<Vec<_>>();
        let s = samples(BATTLE_MUSIC);
        let biggest = s.windows(2).map(|w| (w[1] - w[0]).abs()).max().unwrap();
        assert!((s[0] - s[s.len() - 1]).abs() <= biggest, "the loop point jumps");
        let doubled = samples(&full_rate(BATTLE_MUSIC));
        assert_eq!(doubled.len(), s.len() * 2);
        assert!(doubled.iter().step_by(2).eq(s.iter()));
    }

    #[test]
    fn blob_matches_the_synth() {
        let files = unpack(BLOB);
        assert_eq!(files.len(), ALL.len() + 1, "sounds.bin is stale: cargo test --release write_sounds -- --ignored");
        for (i, &s) in ALL.iter().enumerate() {
            assert!(files[i] == wav(&synth(s)), "{s:?} changed: cargo test --release write_sounds -- --ignored");
        }
    }

    #[test]
    #[ignore]
    fn write_sounds() {
        let files: Vec<Vec<u8>> = ALL.iter().map(|&s| wav(&synth(s))).chain([wav(&lounge())]).collect();
        std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/assets/sfx/sounds.bin"), pack(&files)).unwrap();
    }
}
