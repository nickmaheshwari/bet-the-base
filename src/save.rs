//! Permanent progress and one versioned run checkpoint in the same save slot
use crate::maps::MAP_COUNT;
use crate::unlocks::LIVES;
use std::collections::BTreeSet;
#[cfg(not(target_arch = "wasm32"))]
use std::path::PathBuf;

pub struct Perk { pub name: &'static str, pub max: u8, pub base: f64, pub per: &'static str }

// Perks never touch casino-game odds, so the house always keeps its edge.
#[rustfmt::skip]
pub static PERKS: [Perk; 8] = [
    Perk { name: "Bankroll", max: 10, base: 8., per: "+60 starting gold" },
    Perk { name: "Reinforced Walls", max: 10, base: 10., per: "+12% casino health" },
    Perk { name: "House Discount", max: 10, base: 12., per: "-3% unit & tower prices" },
    Perk { name: "Compound Interest", max: 5, base: 20., per: "+1% interest on gold each wave" },
    Perk { name: "Lucky Machines", max: 10, base: 14., per: "+15% Slot Machine tower payouts" },
    Perk { name: "Fast Learner", max: 10, base: 10., per: "+10% XP" },
    Perk { name: "Veteran Troops", max: 10, base: 12., per: "+8% troop health & damage" },
    Perk { name: "Sharp Towers", max: 10, base: 12., per: "+5% tower damage" },
];

/// Perk effects for one run.
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
pub struct Boosts { pub start_gold: i32, pub hp_mul: f32, pub discount: f32, pub interest: f32, pub farm_mul: f32, pub xp_mul: f32, pub troop_mul: f32, pub tower_mul: f32 }

#[derive(Debug, PartialEq)]
pub struct Save {
    pub chips: i64,
    pub perks: [u8; 8],
    pub best: [u32; MAP_COUNT],
    pub runs: u32,
    pub run: Option<String>,
    pub failed: bool, // last write failed, keep the in-memory progress for another attempt
    pub volume: [u8; 4], // music, sound effects, battle sounds, master, in percent
    pub tutorial_done: bool, // the first-run tutorial has been seen (Settings can replay it)
    pub player: String, // random leaderboard id (`leaderboard::new_player_id`), set on first launch
    pub name: String,   // leaderboard display name
    pub unlocked: BTreeSet<String>, // permanent unlocks earned (`unlocks::Item::id`)
    pub life: [u64; LIVES], // lifetime counts the unlock goals use (`unlocks::Life`)
}

/// Starting volumes (music, sound effects, battle): the music is meant to sit quietly underneath.
/// Index 3 is the master volume, which scales the other three (older saves have no volume3, so they get 100).
pub const DEFAULT_VOLUME: [u8; 4] = [25, 80, 70, 100];

impl Default for Save {
    fn default() -> Self {
        Save { chips: 0, perks: [0; 8], best: [0; MAP_COUNT], runs: 0, run: None, failed: false, volume: DEFAULT_VOLUME, tutorial_done: false, player: String::new(), name: String::new(), unlocked: BTreeSet::new(), life: [0; LIVES] }
    }
}

/// Chips for reaching `wave`; grows faster than linearly so deep runs feel worth it.
pub fn chips_for(wave: u32, mul: f32) -> i64 {
    let c = wave.saturating_sub(1) as f32;
    ((c.powf(1.35) + c) * mul).round() as i64
}

#[cfg(not(target_arch = "wasm32"))]
fn path() -> PathBuf {
    if let Some(p) = std::env::var_os("BTB_SAVE") {
        return PathBuf::from(p); // benchmarks and tests keep away from the player's save
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("BetTheBase")).unwrap_or_else(|| PathBuf::from(".")).join("save.txt")
}

// Web build: localStorage via the tiny plugin in web/index.html.
#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn btb_store(ptr: *const u8, len: u32) -> u32;
    fn btb_load(ptr: *mut u8, cap: u32) -> u32;
}

impl Save {
    /// Everything unlocked (the balance bot plays with the full roster).
    #[cfg(test)]
    pub fn everything() -> Self {
        Save { unlocked: crate::unlocks::UNLOCKS.iter().map(|u| u.item.id()).collect(), ..Save::default() }
    }

    pub fn cost(&self, i: usize) -> i64 {
        (PERKS[i].base * 1.6f64.powi(self.perks[i] as i32)).round() as i64
    }

    pub fn buy(&mut self, i: usize) -> bool {
        let c = self.cost(i);
        if self.perks[i] < PERKS[i].max && self.chips >= c {
            self.chips -= c;
            self.perks[i] += 1;
            self.store();
            return true;
        }
        false
    }

    pub fn boosts(&self) -> Boosts {
        let l = |i: usize| self.perks[i] as f32;
        Boosts {
            start_gold: 250 + 60 * self.perks[0] as i32,
            hp_mul: 1. + 0.12 * l(1),
            discount: 1. - 0.03 * l(2),
            interest: 0.01 * l(3),
            farm_mul: 1. + 0.15 * l(4),
            xp_mul: 1. + 0.1 * l(5),
            troop_mul: 1. + 0.08 * l(6),
            tower_mul: 1. + 0.05 * l(7),
        }
    }

    pub fn to_text(&self) -> String {
        let mut s = format!("chips={}\nruns={}\n", self.chips, self.runs);
        if self.tutorial_done {
            s += "tutorial=1\n";
        }
        if !self.player.is_empty() {
            s += &format!("player={}\nname={}\n", self.player, self.name);
        }
        for (i, v) in self.volume.iter().enumerate() {
            s += &format!("volume{i}={v}\n");
        }
        for (i, p) in self.perks.iter().enumerate() {
            s += &format!("perk{i}={p}\n");
        }
        for (i, b) in self.best.iter().enumerate() {
            s += &format!("best{i}={b}\n");
        }
        for u in &self.unlocked {
            s += &format!("unlock={u}\n");
        }
        for (i, n) in self.life.iter().enumerate() {
            s += &format!("life{i}={n}\n");
        }
        if let Some(run) = &self.run {
            s.push_str("run_v1=");
            s.push_str(run);
            s.push('\n');
        }
        s
    }

    pub fn from_text(text: &str) -> Self {
        let mut s = Save::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let idx = |p: &str| k.strip_prefix(p).and_then(|n| n.parse::<usize>().ok());
            match k {
                "chips" => s.chips = v.parse().unwrap_or(0),
                "runs" => s.runs = v.parse().unwrap_or(0),
                "tutorial" => s.tutorial_done = v == "1",
                "player" => s.player = v.to_owned(),
                "name" => s.name = crate::leaderboard::clean_name(v),
                "run_v1" => s.run = Some(v.to_owned()),
                "unlock" => _ = s.unlocked.insert(match v {
                    "vip:Curie" => "vip:Oppenheimer",
                    "vip:Earhart" => "vip:Florence",
                    _ => v,
                }.to_owned()),
                _ => {
                    if let Some(i) = idx("volume").filter(|&i| i < s.volume.len()) {
                        s.volume[i] = v.parse::<u8>().unwrap_or(DEFAULT_VOLUME[i]).min(100);
                    } else if let Some(i) = idx("perk").filter(|&i| i < s.perks.len()) {
                        s.perks[i] = v.parse::<u8>().unwrap_or(0).min(PERKS[i].max);
                    } else if let Some(i) = idx("life").filter(|&i| i < LIVES) {
                        s.life[i] = v.parse().unwrap_or(0);
                    } else if let Some(i) = idx("best").filter(|&i| i < s.best.len()) {
                        s.best[i] = v.parse().unwrap_or(0);
                    }
                }
            }
        }
        s
    }

    #[cfg(target_arch = "wasm32")]
    pub fn load() -> Self {
        // SAFETY: a zero capacity only queries the byte count, then JS checks capacity before copying
        let len = unsafe { btb_load(std::ptr::null_mut(), 0) };
        let mut buf = vec![0u8; len as usize];
        let n = unsafe { btb_load(buf.as_mut_ptr(), buf.len() as u32) } as usize;
        Self::from_text(std::str::from_utf8(&buf[..n.min(buf.len())]).unwrap_or(""))
    }

    pub fn store(&mut self) -> bool {
        self.failed = !self.write();
        !self.failed
    }

    #[cfg(target_arch = "wasm32")]
    fn write(&self) -> bool {
        let t = self.to_text();
        // SAFETY: the JS side only reads `len` bytes from our string.
        unsafe { btb_store(t.as_ptr(), t.len() as u32) != 0 }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load() -> Self {
        std::fs::read_to_string(path()).map(|t| Self::from_text(&t)).unwrap_or_default()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn write(&self) -> bool {
        let p = path();
        let tmp = p.with_extension("tmp");
        let result = std::fs::create_dir_all(p.parent().unwrap())
            .and_then(|_| std::fs::write(&tmp, self.to_text()))
            .and_then(|_| std::fs::rename(&tmp, &p));
        if let Err(e) = result {
            eprintln!("could not save progress to {}: {e}", p.display());
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_roundtrip_and_garbage() {
        let mut s = Save { chips: 1234, perks: [1, 2, 3, 4, 5, 6, 7, 8], runs: 9, ..Save::default() };
        let old = Save::from_text("best0=10\nbest1=20\nbest2=30\n");
        assert_eq!(&old.best[..3], &[10, 20, 30]);
        assert_eq!(old.volume, DEFAULT_VOLUME, "older saves get the default volumes");
        s.volume = [5, 60, 100, 40];
        assert!(!old.tutorial_done, "older saves haven't seen the tutorial");
        s.tutorial_done = true;
        assert!(old.best[3..].iter().all(|&b| b == 0));
        s.best = std::array::from_fn(|i| i as u32 + 1);
        s.unlocked = ["role2".to_owned(), "tower:Cold Deck".to_owned()].into();
        s.life = [5, 4, 3, 2, 1];
        assert_eq!(Save::from_text(&s.to_text()), s);
        let g = Save::from_text("chips=abc\nperk3=99\nbest999=5\nnonsense\n");
        assert_eq!(g.chips, 0);
        assert_eq!(g.perks[3], PERKS[3].max);
    }

    #[test]
    fn chips_grow_with_waves() {
        assert_eq!(chips_for(1, 1.), 0);
        assert!(chips_for(30, 1.) > 3 * chips_for(10, 1.));
    }
}
