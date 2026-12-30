//! Permanent unlocks (user design, kept in `unit_unlocks.txt`). A new player starts with the ranged and melee
//! troops, the Card Dealer and Dice Cannon, and two VIPs per era. Everything else is earned once, mostly by casino
//! feats, and stays unlocked on every map in every later run. Unlocked towers ignore eras.
use crate::heroes::HeroKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Item {
    Role(usize),  // a troop role in every era (`units::KINDS[era][role]`)
    Tower(usize), // a `towers::TOWERS` index
    Vip(HeroKind),
}

impl Item {
    /// The save key. Kept apart from the feat names so those can be renamed freely.
    pub fn id(self) -> String {
        match self {
            Item::Role(r) => format!("role{r}"),
            Item::Tower(t) => format!("tower:{}", crate::towers::TOWERS[t].name),
            Item::Vip(k) => format!("vip:{k:?}"),
        }
    }
}

/// Lifetime counters, kept in the save (`Save::life`).
#[derive(Clone, Copy)]
pub enum Life { Kills, Thieves, Bats, Summons, Bets }
pub const LIVES: usize = 5;

/// Counts within one run (`Run::stat`).
#[derive(Clone, Copy)]
pub enum Stat { Wave, TroopsBought, Smashes, HandsWon, Staked, Bets, CasinoWon, Gold, Games, Lines, WinStreak, HandLosses, WheelStreak }

/// One-off moments, set in `Run::feats` when they happen.
#[derive(Clone, Copy)]
pub enum Feat { EnFuego, Bulletproof, Natural, BigSpender, HouseRules, CalledIt, FoolsGold, MakingWaves, HighNoon, CleanSweep, Stars, BossBeaten, SpecialRound, PirateQueen, Undefeated, Moonshot }

pub enum Goal {
    Life(Life, u64),
    Run(Stat, u64),
    Feat(Feat),
    Towers(usize), // this many towers unlocked beyond the starting two
}

pub struct Unlock { pub item: Item, pub name: &'static str, pub goal: &'static str, pub how: Goal }

const fn u(item: Item, name: &'static str, goal: &'static str, how: Goal) -> Unlock {
    Unlock { item, name, goal, how }
}

use Goal::*;
use Item::*;
use crate::towers::*;
#[rustfmt::skip]
pub static UNLOCKS: [Unlock; 37] = [
    // troop roles (0 ranged and 1 melee are the starting kit)
    u(Role(2), "Saddle Up", "Reach wave 10 on any map", Run(Stat::Wave, 10)),
    u(Role(3), "En Fuego", "Fill the heat bar (go ON FIRE)", Feat(Feat::EnFuego)),
    u(Role(4), "World Tour", "Win a bet in all three casino games in one run", Run(Stat::Games, 3)),
    u(Role(5), "Bulletproof", "Lose 5 bets in a row, then win the next one", Feat(Feat::Bulletproof)),
    // towers (Card Dealer and Dice Cannon are the starting kit)
    u(Tower(2), "Every Line", "Win on all five slot paylines in one run (enlarged machine)", Run(Stat::Lines, 5)),
    u(Tower(CARD_SHARK), "Natural Born Shark", "Get a natural blackjack", Feat(Feat::Natural)),
    u(Tower(LADY_LUCK), "Lucky Streak", "Win 5 bets in a row", Run(Stat::WinStreak, 5)),
    u(Tower(3), "Ice Cold", "Lose 3 blackjack hands in a row", Run(Stat::HandLosses, 3)),
    u(Tower(5), "Wheel of Fortune", "Win 3 roulette spins in a row", Run(Stat::WheelStreak, 3)),
    u(Tower(4), "Big Spender", "Win a single bet of 1,000+ gold", Feat(Feat::BigSpender)),
    u(Tower(PIT_BOSS), "House Rules", "Finish a run having won more from the casino than you lost", Feat(Feat::HouseRules)),
    u(Tower(ORACLE), "Called It", "Win a straight-up number on roulette", Feat(Feat::CalledIt)),
    u(Tower(CROUPIER), "Big Night Out", "Bet 10,000 gold in total in one run", Run(Stat::Staked, 10_000)),
    u(Tower(JESTER), "Fool's Gold", "Go all in with 5,000+ gold and lose", Feat(Feat::FoolsGold)),
    u(Tower(WHALE), "Making Waves", "Go all in with 5,000+ gold and win", Feat(Feat::MakingWaves)),
    u(Tower(GUNSLINGER), "High Noon", "Go all in on blackjack and win a hand you stood on 12", Feat(Feat::HighNoon)),
    u(Tower(MOBSTER), "Clean Sweep", "Win all three hands at a three-hand blackjack table", Feat(Feat::CleanSweep)),
    u(Tower(SHOWGIRL), "Star of the Show", "Hit three stars on the slots", Feat(Feat::Stars)),
    u(Tower(ROBO_DEALER), "Machine Learning", "Play 100 bets in one run", Run(Stat::Bets, 100)),
    // VIPs: the first two of each era are the starting kit; the rest get harder by era and by order
    u(Vip(HeroKind::Kubaba), "Open for Business", "Kill 100 goblins", Life(Life::Kills, 100)),
    u(Vip(HeroKind::Yu), "Taming the Flood", "Unlock 2 towers with casino feats", Towers(2)),
    u(Vip(HeroKind::Cleopatra), "Royal Court", "Summon 3 VIPs", Life(Life::Summons, 3)),
    u(Vip(HeroKind::Hammurabi), "Law of the Land", "Beat a boss wave", Feat(Feat::BossBeaten)),
    u(Vip(HeroKind::SunTzu), "The Art of War", "Survive a special round", Feat(Feat::SpecialRound)),
    u(Vip(HeroKind::Amanirenas), "Warrior Queen", "Buy 50 troops in one run", Run(Stat::TroopsBought, 50)),
    u(Vip(HeroKind::MansaMusa), "Richest Man Alive", "Hold 5,000 gold at once", Run(Stat::Gold, 5_000)),
    u(Vip(HeroKind::RobinHood), "Steal from the Thieves", "Kill 50 Thieves", Life(Life::Thieves, 50)),
    u(Vip(HeroKind::Genghis), "Conqueror", "Smash the goblin camp 10 times in one run", Run(Stat::Smashes, 10)),
    u(Vip(HeroKind::DocHolliday), "Card Sharp", "Win 25 blackjack hands in one run", Run(Stat::HandsWon, 25)),
    u(Vip(HeroKind::ChingShih), "Pirate Queen", "Reach wave 30 on a Hard or Expert map", Feat(Feat::PirateQueen)),
    u(Vip(HeroKind::Musashi), "Undefeated", "Clear waves 1-20 without a goblin reaching the casino", Feat(Feat::Undefeated)),
    u(Vip(HeroKind::Bonnie), "The Big Score", "Win 10,000 gold from the casino in one run", Run(Stat::CasinoWon, 10_000)),
    u(Vip(HeroKind::Florence), "Lady with the Lamp", "Summon 25 VIPs", Life(Life::Summons, 25)),
    u(Vip(HeroKind::Oppenheimer), "Breakthrough", "Unlock every tower", Towers(15)),
    u(Vip(HeroKind::Dealer9), "Million Hands", "Play 1,000 bets", Life(Life::Bets, 1_000)),
    u(Vip(HeroKind::Luna), "Moonshot", "Win a single bet of 50,000+ gold", Feat(Feat::Moonshot)),
    u(Vip(HeroKind::Raman), "Endgame", "Reach wave 75 on any map", Run(Stat::Wave, 75)),
];

/// The unlock that opens `item`, if it isn't part of the starting kit.
pub fn unlock_for(item: Item) -> Option<&'static Unlock> {
    UNLOCKS.iter().find(|u| u.item == item)
}

/// What one settled bet did (`casino::Casino::settled`): the game turns these into feat progress.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Bet {
    pub game: usize, // 0 slots, 1 blackjack, 2 roulette
    pub stake: i32,
    pub ret: i32, // total paid back (stake included)
    pub bank: i32, // gold before the stake
    pub hands: Vec<(bool, bool, bool, i32)>, // blackjack: (won, lost, natural win, value stood on)
    pub lines: u8,  // slot paylines that paid (bit per `casino::big::LINES` row)
    pub stars: bool,
    pub straight: bool, // a straight-up roulette number won
    pub fire: bool,     // it filled the heat bar
}

/// This run's progress towards the feats (saved with the run).
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub wave: u64,
    pub troops: u64,
    pub smashes: u64,
    pub hands_won: u64,
    pub staked: u64,
    pub bets: u64,
    pub casino_won: u64,
    pub gold: u64, // most held at once
    pub games: u8, // bit per game won in
    pub lines: u8,
    pub win_streak: u64,
    pub loss_streak: u64,
    pub hand_losses: u64,
    pub wheel_streak: u64,
    pub net: i64, // casino winnings minus losses
    pub leaked: bool, // a goblin has reached the casino
    pub feats: u32, // bit per `Feat` that happened
    #[serde(skip)]
    pub life: [u64; LIVES], // lifetime counts not yet added to the save
}

impl Run {
    pub fn stat(&self, s: Stat) -> u64 {
        match s {
            Stat::Wave => self.wave,
            Stat::TroopsBought => self.troops,
            Stat::Smashes => self.smashes,
            Stat::HandsWon => self.hands_won,
            Stat::Staked => self.staked,
            Stat::Bets => self.bets,
            Stat::CasinoWon => self.casino_won,
            Stat::Gold => self.gold,
            Stat::Games => self.games.count_ones() as u64,
            Stat::Lines => self.lines.count_ones() as u64,
            Stat::WinStreak => self.win_streak,
            Stat::HandLosses => self.hand_losses,
            Stat::WheelStreak => self.wheel_streak,
        }
    }

    pub fn feat(&mut self, f: Feat) {
        self.feats |= 1 << f as u32;
    }

    pub fn add(&mut self, l: Life, n: u64) {
        self.life[l as usize] += n;
    }

    /// Totals, game wins, heat and a winning natural blackjack count every bet
    /// Other feats require at least 20% of the bank so tiny bets cannot farm streaks
    pub fn bet(&mut self, b: &Bet) {
        self.staked += b.stake as u64;
        self.bets += 1;
        self.add(Life::Bets, 1);
        let (won, lost) = (b.ret > b.stake, b.ret < b.stake);
        if won {
            self.casino_won += (b.ret - b.stake) as u64;
            self.games |= 1 << b.game;
        }
        self.net += (b.ret - b.stake) as i64;
        if b.fire {
            self.feat(Feat::EnFuego);
        }
        if b.game == 1 && b.hands.iter().any(|&(won, _, natural, _)| won && natural) {
            self.feat(Feat::Natural);
        }
        if b.stake * 5 < b.bank {
            return;
        }
        let all_in = b.stake >= b.bank;
        if won {
            self.win_streak += 1;
            if self.loss_streak >= 5 {
                self.feat(Feat::Bulletproof);
            }
            self.loss_streak = 0;
            if b.stake >= 1_000 {
                self.feat(Feat::BigSpender);
            }
            if b.stake >= 50_000 {
                self.feat(Feat::Moonshot);
            }
        } else if lost {
            self.win_streak = 0;
            self.loss_streak += 1;
        }
        if all_in && b.bank >= 5_000 {
            self.feat(if won { Feat::MakingWaves } else { Feat::FoolsGold });
        }
        self.lines |= b.lines;
        if b.stars {
            self.feat(Feat::Stars);
        }
        if b.game == 2 {
            self.wheel_streak = if won { self.wheel_streak + 1 } else { 0 };
            if b.straight {
                self.feat(Feat::CalledIt);
            }
        }
        for &(won, lost, _, value) in &b.hands {
            if won {
                self.hands_won += 1;
                self.hand_losses = 0;
            } else if lost {
                self.hand_losses += 1;
            }
            if won && value == 12 && all_in {
                self.feat(Feat::HighNoon);
            }
        }
        if b.hands.len() >= 3 && b.hands.iter().all(|h| h.0) {
            self.feat(Feat::CleanSweep);
        }
    }
}

/// Unlocks earned and lifetime counts: what a goal is checked against.
pub struct Progress<'a> { pub unlocked: &'a std::collections::BTreeSet<String>, pub life: &'a [u64; LIVES], pub run: &'a Run }

impl Unlock {
    /// (progress, target) for the tooltip; one-off feats are 0 or 1 of 1.
    pub fn progress(&self, p: &Progress) -> (u64, u64) {
        match self.how {
            Life(l, n) => (p.life[l as usize] + p.run.life[l as usize], n),
            Run(s, n) => (p.run.stat(s), n),
            Feat(f) => ((p.run.feats >> f as u32 & 1) as u64, 1),
            Towers(n) => (UNLOCKS.iter().filter(|u| matches!(u.item, Item::Tower(_)) && p.unlocked.contains(&u.item.id())).count() as u64, n as u64),
        }
    }

    pub fn done(&self, p: &Progress) -> bool {
        let (have, need) = self.progress(p);
        have >= need
    }

    /// "Lose 3 blackjack hands in a row (1/3)": the goal, with progress when it's a count.
    pub fn goal_text(&self, p: &Progress) -> String {
        let (have, need) = self.progress(p);
        if need > 1 { format!("{} ({}/{})", self.goal, have.min(need), need) } else { self.goal.to_string() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_vips_use_permanent_progress_at_their_goal_boundaries() {
        let unlocked = std::collections::BTreeSet::new();
        let mut life = [0; LIVES];
        let run = Run::default();
        let florence = unlock_for(Item::Vip(HeroKind::Florence)).unwrap();
        life[Life::Summons as usize] = 24;
        assert!(!florence.done(&Progress { unlocked: &unlocked, life: &life, run: &run }));
        life[Life::Summons as usize] = 25;
        assert!(florence.done(&Progress { unlocked: &unlocked, life: &life, run: &run }));
        let oppenheimer = unlock_for(Item::Vip(HeroKind::Oppenheimer)).unwrap();
        let mut towers: std::collections::BTreeSet<_> = UNLOCKS.iter().filter(|u| matches!(u.item, Item::Tower(_))).map(|u| u.item.id()).collect();
        assert!(oppenheimer.done(&Progress { unlocked: &towers, life: &life, run: &run }));
        towers.pop_first();
        assert!(!oppenheimer.done(&Progress { unlocked: &towers, life: &life, run: &run }));
    }

    #[test]
    fn every_item_unlocks_once_and_the_kit_is_free() {
        let towers: Vec<usize> = UNLOCKS.iter().filter_map(|u| if let Item::Tower(t) = u.item { Some(t) } else { None }).collect();
        assert_eq!(towers.len(), crate::towers::TOWERS.len() - 2, "every tower but the starting two");
        assert!(!towers.contains(&0) && !towers.contains(&1), "Card Dealer and Dice Cannon are free");
        let ids: std::collections::BTreeSet<String> = UNLOCKS.iter().map(|u| u.item.id()).collect();
        assert_eq!(ids.len(), UNLOCKS.len(), "no item has two unlocks");
        for era in 0..6 {
            let locked = crate::heroes::HEROES.iter().filter(|h| h.about().age == era && unlock_for(Item::Vip(**h)).is_some()).count();
            assert_eq!(locked, 3, "three VIPs per era to unlock (era {era})");
        }
    }

    #[test]
    fn small_bets_dont_count_but_totals_do() {
        let mut r = Run::default();
        let tiny = Bet { game: 2, stake: 10, ret: 20, bank: 1000, ..Bet::default() };
        r.bet(&tiny);
        assert_eq!((r.win_streak, r.games, r.bets, r.staked), (0, 0b100, 1, 10));
        let big = Bet { stake: 300, ret: 600, bank: 1000, ..tiny };
        for _ in 0..3 {
            r.bet(&big);
        }
        assert_eq!((r.win_streak, r.wheel_streak, r.games), (3, 3, 0b100));
    }

    #[test]
    fn natural_blackjack_unlocks_the_shark_at_the_minimum_bet() {
        let mut run = Run::default();
        run.bet(&Bet { game: 1, stake: 1851, ret: 4627, bank: 18510, hands: vec![(true, false, true, 21)], ..Bet::default() });
        let unlocked = std::collections::BTreeSet::new();
        let life = [0; LIVES];
        let shark = unlock_for(Item::Tower(CARD_SHARK)).unwrap();
        assert!(shark.done(&Progress { unlocked: &unlocked, life: &life, run: &run }));
        assert_eq!((run.win_streak, run.hands_won), (0, 0), "other counters still require qualifying stakes");
        for hand in [(true, false, false, 21), (false, false, false, 21)] {
            let mut run = Run::default();
            run.bet(&Bet { game: 1, stake: 100, ret: 200, bank: 1000, hands: vec![hand], ..Bet::default() });
            assert!(!shark.done(&Progress { unlocked: &unlocked, life: &life, run: &run }));
        }
    }

    #[test]
    fn world_tour_counts_minimum_bet_wins_in_each_game_and_keeps_reload_progress() {
        let mut run = Run::default();
        let bet = Bet { stake: 100, ret: 200, bank: 1000, ..Bet::default() };
        run.bet(&Bet { game: 0, ..bet.clone() });
        run.bet(&Bet { game: 1, ..bet.clone() });
        run = serde_json::from_str(&serde_json::to_string(&run).unwrap()).unwrap();
        let unlocked = std::collections::BTreeSet::new();
        let life = [0; LIVES];
        let flyers = unlock_for(Item::Role(4)).unwrap();
        assert!(!flyers.done(&Progress { unlocked: &unlocked, life: &life, run: &run }));
        run.bet(&Bet { game: 2, ret: 0, ..bet.clone() });
        run.bet(&Bet { game: 2, ret: 100, ..bet.clone() });
        assert!(!flyers.done(&Progress { unlocked: &unlocked, life: &life, run: &run }));
        run.bet(&Bet { game: 2, ..bet });
        assert!(flyers.done(&Progress { unlocked: &unlocked, life: &life, run: &run }));
        assert_eq!(run.games, 0b111);
        assert_eq!(run.win_streak, 0);
    }

    #[test]
    fn streak_feats() {
        let mut r = Run::default();
        let lose = Bet { stake: 500, ret: 0, bank: 1000, ..Bet::default() };
        for _ in 0..5 {
            r.bet(&lose);
        }
        r.bet(&Bet { ret: 1000, ..lose.clone() });
        assert!(r.feats >> Feat::Bulletproof as u32 & 1 == 1);
        r.bet(&Bet { game: 1, stake: 6000, ret: 12000, bank: 6000, hands: vec![(true, false, false, 12)], ..Bet::default() });
        assert!(r.feats >> Feat::HighNoon as u32 & 1 == 1 && r.feats >> Feat::MakingWaves as u32 & 1 == 1 && r.feats >> Feat::BigSpender as u32 & 1 == 1);
    }
}
