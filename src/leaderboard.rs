//! The online leaderboard: every finished run posts its wave to the `scores` table in Supabase
//! (supabase/leaderboard.sql), and the Leaderboard page shows each map's best. There are no accounts yet:
//! a player is a random id kept in the save (so their scores can be claimed once logins exist) plus a
//! display name they can change.
use crate::net::{self, Pending};
use crate::save::Save;

const URL: &str = "https://wnrjnqawsypwdquyqciv.supabase.co/rest/v1/scores";
/// The project's publishable ("anon") key. It's meant to ship in the client: row-level security only lets it
/// read scores and add new ones. Empty = the leaderboard is switched off.
const KEY: &str = "sb_publishable_s32cedB_2NSfpG6fkZnQhQ_7IRBLOEp";

/// How many rows a board shows.
pub const TOP: usize = 10;
pub const NAME_MAX: usize = 16;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry { pub player: String, pub name: String, pub wave: u32, pub kills: u32 }

/// Off without a key, and on the test build at betthebase.com/dev (its runs aren't real scores).
pub fn enabled() -> bool {
    !KEY.is_empty() && !crate::gfx::dev()
}

/// A new publishable key (sb_publishable_...) goes in `apikey` only; a legacy anon key is a JWT ("eyJ...")
/// and goes in `Authorization` too.
fn headers() -> Vec<(&'static str, String)> {
    let mut h = vec![("apikey", KEY.to_owned())];
    if KEY.starts_with("eyJ") {
        h.push(("Authorization", format!("Bearer {KEY}")));
    }
    h
}

fn send(method: &str, url: &str, extra: &[(&str, &str)], body: Option<String>) -> Pending {
    let h = headers();
    let mut all: Vec<(&str, &str)> = h.iter().map(|(k, v)| (*k, v.as_str())).collect();
    all.extend_from_slice(extra);
    net::request(method, url, &all, body)
}

/// Posts a finished run. Fire and forget: the request carries on if the result is dropped.
pub fn submit(save: &Save, map: usize, wave: u32, kills: u32) -> Option<Pending> {
    if !enabled() || wave == 0 || save.player.is_empty() {
        return None;
    }
    let body = serde_json::json!({ "player": save.player, "name": save.name, "map": map, "wave": wave, "kills": kills });
    Some(send("POST", URL, &[("Prefer", "return=minimal")], Some(body.to_string())))
}

/// Asks for a map's best runs (more than `TOP`, since `best_per_player` keeps one per player).
pub fn fetch(map: usize) -> Pending {
    send("GET", &format!("{URL}?select=player,name,wave,kills&map=eq.{map}&order=wave.desc,kills.desc,created_at.asc&limit=100"), &[], None)
}

/// Reads a `fetch` reply: each player's best run, best first, at most `TOP`.
pub fn best_per_player(json: &str) -> Result<Vec<Entry>, String> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let mut out: Vec<Entry> = vec![];
    for r in rows {
        let e = Entry {
            player: r["player"].as_str().unwrap_or("").to_owned(),
            name: r["name"].as_str().unwrap_or("?").to_owned(),
            wave: r["wave"].as_u64().unwrap_or(0) as u32,
            kills: r["kills"].as_u64().unwrap_or(0) as u32,
        };
        // rows arrive best first, so a player's first row is their best
        if !out.iter().any(|o| o.player == e.player) {
            out.push(e);
        }
        if out.len() == TOP {
            break;
        }
    }
    Ok(out)
}

/// A new random player id (hex), for a save that hasn't got one.
pub fn new_player_id() -> String {
    // main seeds the generator from the clock at startup
    (0..4).map(|_| format!("{:08x}", macroquad::rand::rand())).collect()
}

/// The name a new player starts with: "Player" and four characters of their id.
pub fn default_name(player: &str) -> String {
    format!("Player {}", player.get(..4).unwrap_or("0000").to_uppercase())
}

/// Keeps only characters a name may have (letters, digits, spaces, - and _), at most `NAME_MAX`.
pub fn clean_name(name: &str) -> String {
    name.trim().chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_')).take(NAME_MAX).collect::<String>().trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_board_keeps_each_players_best_run() {
        let json = r#"[{"player":"a","name":"Ann","wave":30,"kills":900},{"player":"b","name":"Bo","wave":25,"kills":700},{"player":"a","name":"Ann","wave":20,"kills":500}]"#;
        let board = best_per_player(json).unwrap();
        assert_eq!(board.iter().map(|e| (e.name.as_str(), e.wave)).collect::<Vec<_>>(), [("Ann", 30), ("Bo", 25)]);
        assert!(best_per_player("not json").is_err());
    }

    #[test]
    fn names_are_cleaned_and_capped() {
        assert_eq!(clean_name("  Mark's <b>Casino</b> Royale!!  "), "Marks bCasinob R");
        assert_eq!(default_name("ab12cd34"), "Player AB12");
    }
}
