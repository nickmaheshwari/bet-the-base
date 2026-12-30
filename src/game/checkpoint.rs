//! Run saves use the same append-only map and tower indices as the game
//! Rebuild the seeded terrain and discard transient input and drawing effects
use super::*;
use serde::{Deserializer, Serializer};

pub(super) mod unit_kind {
    use super::*;

    pub fn serialize<S: Serializer>(kind: &Kind, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(kind.name)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<&'static Kind, D::Error> {
        let name = String::deserialize(d)?;
        let name = if name == "Biplane" { "Jet Fighter".to_owned() } else { name }; // renamed after saves held it
        KINDS.iter().flatten().chain([&THIEF, &SABOTEUR, &LEGEND, &BOMB_LEGEND, &TROLL, &TROLL_BOSS, &BAT_RIDER, &WARCHIEF, &BATTERING_RAM, &HORDE_RIDER])
            .find(|k| k.name == name).ok_or_else(|| serde::de::Error::custom("unknown unit"))
    }
}

// Legends can be added to the middle of the roster as new eras get more choices
pub(super) mod legends {
    use super::*;

    pub fn serialize<S: Serializer>(counts: &[u8; HEROES.len()], s: S) -> Result<S::Ok, S::Error> {
        s.collect_map(HEROES.iter().zip(counts).filter(|(_, n)| **n > 0))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; HEROES.len()], D::Error> {
        // by name, so a saved run holding a legend that has since been retired still loads (without it)
        let counts = std::collections::HashMap::<String, u8>::deserialize(d)?;
        Ok(HEROES.map(|hero| {
            let old = match hero {
                HeroKind::Oppenheimer => "Curie",
                HeroKind::Florence => "Earhart",
                _ => "",
            };
            counts.get(&format!("{hero:?}")).copied().unwrap_or(0).saturating_add(counts.get(old).copied().unwrap_or(0))
        }))
    }
}

impl Game {
    pub(super) fn checkpoint_defaults() -> Self {
        // Fields added in later builds inherit a fresh run's defaults
        Game { map: MAPS.len(), ..Game::new(0, &Save::default()) }
    }

    pub fn description(&self) -> String {
        format!("{}  ·  Wave {}  ·  {}", MAPS[self.map].name, self.wave, AGES[self.age])
    }

    pub fn resume(save: &Save) -> Option<Box<Self>> {
        let mut g: Box<Game> = serde_json::from_str(save.run.as_deref()?).ok()?;
        let map = MAPS.get(g.map)?;
        if g.age > LAST_AGE || g.hp <= 0. || ![1, 2, 3, 5, 10].contains(&g.speed)
            || g.queue.iter().any(|&(i, _)| (3..THIEF_K).contains(&i) || i > RAM_K)
            || g.training.iter().any(|&(era, i, _)| era > LAST_AGE || i >= KINDS[era].len())
            || g.horde_queue.iter().any(|&(era, delay)| era > LAST_AGE || !delay.is_finite() || delay < 0.)
            || g.meteors.iter().any(|m| !m.at.is_finite() || !m.t.is_finite() || m.t < 0. || !m.dmg.is_finite() || m.dmg < 0.)
            || g.towers.iter().any(|t| t.def >= TOWERS.len() || t.mode >= MODES.len() || t.tiers.iter().any(|&v| v > 3))
            || !g.casino.valid_checkpoint()
        {
            return None;
        }
        g.track = Track::new(map, g.map as u64 + 1);
        g.best_before = save.best[g.map];
        (g.unlocked, g.life) = (save.unlocked.clone(), save.life);
        for u in g.units.iter_mut().filter(|u| u.legend == Some(HeroKind::Oppenheimer)) {
            u.kind = &BOMB_LEGEND;
        }
        g.sort_legends();
        if g.casino.completed_natural_win() {
            g.feats.feat(Feat::Natural);
        }
        g.casino.reopen();
        Some(g)
    }

    pub fn checkpoint(&mut self, save: &mut Save) -> bool {
        self.save_timer = 2.;
        if self.over.is_some() || self.hp <= 0. {
            return false;
        }
        let Ok(run) = serde_json::to_string(self) else {
            save.failed = true;
            return false;
        };
        save.run = Some(run);
        save.store()
    }

    pub fn start(map: usize, save: &mut Save) -> Box<Self> {
        let mut game = Box::new(Game::new(map, save));
        crate::sfx::play(crate::sfx::Sfx::WaveStart); // a new game opens with the wave-start sound
        if !save.tutorial_done {
            game.tutorial = Some(0); // the first game opens with the tour
            game.tour_guided = save.runs == 0; // a true first-timer is walked through their first troop and tower
        }
        game.checkpoint(save);
        game
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meteor_hits_on_contact_once_and_survives_reload() {
        let mut save = Save::default();
        let mut g = Game::new(0, &save);
        g.prizes = vec![Prize::Meteor, Prize::Meteor];
        g.aiming = true;
        g.spawn_troop(0, 1);
        let allied_hp = g.units[0].hp;
        for x in [300., 320., g.track.len() - 100.] {
            g.spawn_enemy(0, false);
            let e = g.enemies.last_mut().unwrap();
            e.x = x;
            e.hp = 5000.;
            e.max_hp = e.hp;
        }
        g.meteor(g.track.pos(310.));
        assert_eq!(g.prizes, vec![Prize::Meteor]);
        assert!(!g.aiming);
        g.update_meteors(0.3);
        assert!(g.enemies.iter().all(|e| e.hp == 5000.));
        assert!(!g.meteors[0].hit);
        let dmg = g.meteors[0].dmg;
        save.run = Some(serde_json::to_string(&g).unwrap());
        let mut loaded = Game::resume(&save).unwrap();
        loaded.update_meteors(METEOR_FLIGHT - 0.3 + 0.01);
        assert!(loaded.meteors[0].hit);
        assert_eq!(loaded.enemies[0].hp, 5000. - dmg);
        assert_eq!(loaded.enemies[1].hp, 5000. - dmg);
        assert_eq!(loaded.enemies[2].hp, 5000.);
        assert_eq!(loaded.units[0].hp, allied_hp);
        save.run = Some(serde_json::to_string(&loaded).unwrap());
        let mut loaded = Game::resume(&save).unwrap();
        loaded.update_meteors(0.3);
        assert_eq!(loaded.enemies[0].hp, 5000. - dmg);
        loaded.update_meteors(METEOR_FLIGHT + METEOR_IMPACT);
        assert!(loaded.meteors.is_empty());
        let mut old = serde_json::to_value(&g).unwrap();
        old.as_object_mut().unwrap().remove("meteors");
        save.run = Some(old.to_string());
        assert!(Game::resume(&save).unwrap().meteors.is_empty());
    }

    #[test]
    fn replacement_vips_keep_old_unlocks_units_prizes_and_owned_counts() {
        let mut save = Save::from_text("unlock=vip:Curie\nunlock=vip:Earhart\nlife3=25\n");
        assert!(save.unlocked.contains("vip:Oppenheimer"));
        assert!(save.unlocked.contains("vip:Florence"));
        let mut g = Game::new(0, &save);
        g.age = 4;
        for hero in [HeroKind::Oppenheimer, HeroKind::Florence] {
            let i = HEROES.iter().position(|&h| h == hero).unwrap();
            g.legends[i] = 2;
            g.send_legend(i);
        }
        let data = serde_json::to_string(&g).unwrap().replace("\"Oppenheimer\"", "\"Curie\"").replace("\"Florence\"", "\"Earhart\"").replace("\"Bomb Legend\"", "\"Legend\"");
        save.run = Some(data);
        let loaded = Game::resume(&save).unwrap();
        assert!(loaded.has(Item::Vip(HeroKind::Oppenheimer)));
        assert!(loaded.has(Item::Vip(HeroKind::Florence)));
        assert_eq!(loaded.units[0].legend, Some(HeroKind::Oppenheimer));
        assert!(std::ptr::eq(loaded.units[0].kind, &BOMB_LEGEND));
        assert_eq!(loaded.units[1].legend, Some(HeroKind::Florence));
        assert!(loaded.prizes.contains(&Prize::Power(HeroKind::Oppenheimer)));
        assert!(loaded.prizes.contains(&Prize::Power(HeroKind::Florence)));
        for hero in [HeroKind::Oppenheimer, HeroKind::Florence] {
            let i = HEROES.iter().position(|&h| h == hero).unwrap();
            assert_eq!(loaded.legends[i], 1);
        }
        save.run = Some(serde_json::to_string(&loaded).unwrap());
        assert!(Game::resume(&save).is_some());
    }

    #[test]
    fn horde_riders_and_pending_entrances_survive_reload() {
        let mut save = Save::default();
        let mut g = Game::new(0, &save);
        g.age = 2;
        g.legend_power(HeroKind::Genghis, g.track.start());
        assert_eq!(g.horde_queue.len(), 4);
        g.update_horde(0.01);
        assert_eq!((g.units.len(), g.horde_queue.len()), (1, 3));
        assert!(std::ptr::eq(g.units[0].kind, &HORDE_RIDER));
        assert_eq!(g.units[0].charge_t, 1.2);
        save.run = Some(serde_json::to_string(&g).unwrap());
        let mut loaded = Game::resume(&save).unwrap();
        assert_eq!(loaded.horde_queue, g.horde_queue);
        assert_eq!(loaded.next_id, g.next_id);
        assert_eq!(loaded.units[0].hp, g.units[0].hp);
        assert_eq!(loaded.units[0].dmg, g.units[0].dmg);
        assert_eq!(loaded.units[0].charge_t, g.units[0].charge_t);
        assert!(std::ptr::eq(loaded.units[0].kind, &HORDE_RIDER));
        loaded.update_horde(1.4);
        assert!(loaded.horde_queue.is_empty());
        assert_eq!(loaded.units.len(), 4);
        assert!(loaded.units.iter().all(|u| std::ptr::eq(u.kind, &HORDE_RIDER)));
        assert_eq!(horde_rider_scale(2), (1., 1.));
        let (hp, dmg) = horde_rider_scale(LAST_AGE);
        assert!(hp >= 1. && dmg >= 1.);
        let mut future = Game::new(0, &save);
        future.age = LAST_AGE;
        future.legend_power(HeroKind::Genghis, future.track.start());
        assert_eq!(future.horde_queue.len(), 6);
    }

    #[test]
    fn horde_fields_default_in_old_saves_and_bad_entrances_are_rejected() {
        let mut save = Save::default();
        let mut g = Game::new(0, &save);
        g.spawn_troop(0, 0);
        let mut data = serde_json::to_value(&g).unwrap();
        data.as_object_mut().unwrap().remove("horde_queue");
        data["units"][0].as_object_mut().unwrap().remove("charge_t");
        save.run = Some(data.to_string());
        let loaded = Game::resume(&save).unwrap();
        assert!(loaded.horde_queue.is_empty());
        assert_eq!(loaded.units[0].charge_t, 0.);
        assert!(std::ptr::eq(loaded.units[0].kind, &KINDS[0][0]));
        data["horde_queue"] = serde_json::json!([[LAST_AGE + 1, 0.2]]);
        save.run = Some(data.to_string());
        assert!(Game::resume(&save).is_none());
    }

    #[test]
    fn live_wave_and_upgrades_survive_a_reload() {
        let mut save = Save::default();
        save.perks[1] = 3;
        let mut g = Game::new(MAPS.len() - 1, &save);
        g.xp = EVOLVE_XP[0];
        g.evolve();
        g.towers.push(Tower::new(vec2(232., 210.), 1, 450));
        g.towers[0].tiers = [3, 2];
        g.towers[0].mode = 2;
        g.gold = 1200;
        g.buy_troop(0);
        g.spawn_troop(0, 2);
        g.legends[0] = 2;
        g.send_legend(0);
        g.start_wave();
        for i in 0..15 {
            g.spawn_enemy([0, 1, 2, THIEF_K, SABOTEUR_K][i % 5], i == 2);
        }
        g.casino.heat = 0.75;
        save.run = Some(serde_json::to_string(&g).unwrap());
        let text = save.to_text();
        assert!(text.len() > 4096);
        let mut save = Save::from_text(&text);
        save.perks[1] += 1; // purchases in the menu only affect new runs
        let mut loaded = Game::resume(&save).unwrap();
        assert_eq!(loaded.track.len(), g.track.len());
        assert_eq!((loaded.age, loaded.hp, loaded.max_hp()), (1, g.hp, g.max_hp()));
        assert_eq!((loaded.gold, loaded.xp, loaded.wave), (g.gold, g.xp, g.wave));
        assert!(loaded.wave_live);
        assert_eq!(loaded.queue, g.queue);
        assert_eq!(loaded.training, g.training);
        assert_eq!(loaded.prizes, g.prizes);
        assert_eq!(loaded.legends, g.legends);
        assert_eq!(loaded.towers[0].tiers, [3, 2]);
        assert_eq!(loaded.towers[0].mode, 2);
        assert_eq!(loaded.casino.heat, 0.75);
        assert_eq!(loaded.enemies.len(), g.enemies.len());
        assert!(std::ptr::eq(loaded.enemies[4].kind, &SABOTEUR));
        assert!(std::ptr::eq(loaded.units[0].kind, &KINDS[0][2]));
        loaded.update(0.02);
    }

    #[test]
    fn speed_cycles_through_ten_and_wraps_after_reload() {
        let mut save = Save::default();
        let mut g = Game::new(0, &save);
        assert_eq!(g.battle_speed(), 1.);
        for speed in [2., 3., 5., 10.] {
            g.cycle_speed();
            assert_eq!(g.battle_speed(), speed);
        }
        save.run = Some(serde_json::to_string(&g).unwrap());
        let mut loaded = Game::resume(&save).unwrap();
        assert_eq!(loaded.battle_speed(), 10.);
        loaded.cycle_speed();
        assert_eq!(loaded.battle_speed(), 1.);
    }

    #[test]
    fn new_fields_default_and_bad_runs_leave_permanent_progress_intact() {
        let mut save = Save::from_text("chips=130\nperk1=2\nbest0=16\nruns=3\n");
        assert!(Game::resume(&save).is_none());
        let mut data = serde_json::to_value(Game::new(0, &save)).unwrap();
        data.as_object_mut().unwrap().remove("auto_start");
        data.as_object_mut().unwrap().remove("fast_forward");
        data["extra"] = true.into();
        save.run = Some(data.to_string());
        let loaded = Game::resume(&save).unwrap();
        assert!(!loaded.auto_start);
        assert_eq!(loaded.battle_speed(), 1.);
        for bad in ["{", "{}", r#"{"map":999}"#, r#"{"map":0,"age":99}"#, r#"{"map":0,"training":[[0,99,10]]}"#] {
            save.run = Some(bad.into());
            let s = Save::from_text(&save.to_text());
            assert!(Game::resume(&s).is_none());
            assert_eq!((s.chips, s.perks[1], s.best[0], s.runs), (130, 2, 16, 3));
        }
    }
}
