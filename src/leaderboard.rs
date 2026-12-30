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

/// Which runs a board counts. Days and weeks start at midnight UTC (weeks on Monday), so every player's board
/// starts over at the same moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Period { Today, Week, AllTime }

impl Period {
    pub const ALL: [Period; 3] = [Period::Today, Period::Week, Period::AllTime];

    pub fn name(self) -> &'static str {
        match self {
            Period::Today => "Today",
            Period::Week => "This week",
            Period::AllTime => "All time",
        }
    }

    /// The first and last day (the last one not included) of the board running at `now`, in days since 1970.
    fn days(self, now: f64) -> Option<(i64, i64)> {
        let today = (now / DAY).floor() as i64;
        match self {
            Period::Today => Some((today, today + 1)),
            Period::Week => {
                let monday = today - (today + 3).rem_euclid(7); // 1 January 1970 was a Thursday
                Some((monday, monday + 7))
            }
            Period::AllTime => None,
        }
    }

    /// The date this board started ("2026-12-28"), or None if it counts every run.
    pub fn since(self, now: f64) -> Option<String> {
        self.days(now).map(|(first, _)| date(first))
    }

    /// How long until the board starts over: "5h 12m", "3d 5h".
    pub fn resets_in(self, now: f64) -> Option<String> {
        let mins = ((self.days(now)?.1 as f64 * DAY - now) / 60.).ceil() as i64;
        let (d, h, m) = (mins / 1440, mins / 60 % 24, mins % 60);
        Some(if d > 0 { format!("{d}d {h}h") } else if h > 0 { format!("{h}h {m}m") } else { format!("{m}m") })
    }
}

const DAY: f64 = 86_400.; // seconds

/// Days since 1970 as a calendar date, "YYYY-MM-DD" (Howard Hinnant's civil_from_days).
fn date(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + (m <= 2) as i64)
}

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

/// Asks for a map's best runs since a date (`Period::since`; None = ever). It asks for more than `TOP`, since
/// `best_per_player` keeps one per player.
pub fn fetch(map: usize, since: Option<&str>) -> Pending {
    send("GET", &query(map, since), &[], None)
}

fn query(map: usize, since: Option<&str>) -> String {
    let from = since.map(|d| format!("&created_at=gte.{d}T00:00:00Z")).unwrap_or_default();
    format!("{URL}?select=player,name,wave,kills&map=eq.{map}{from}&order=wave.desc,kills.desc,created_at.asc&limit=500")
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
    fn days_and_weeks_start_over_at_midnight_utc() {
        let wed = 1_798_623_000.; // Wednesday 30 December 2026, 09:30 UTC
        assert_eq!(Period::Today.since(wed).unwrap(), "2026-12-30");
        assert_eq!(Period::Week.since(wed).unwrap(), "2026-12-28", "the Monday before");
        assert_eq!(Period::AllTime.since(wed), None);
        assert_eq!(Period::Today.resets_in(wed).unwrap(), "14h 30m");
        assert_eq!(Period::Week.resets_in(wed).unwrap(), "4d 14h");
        // a week that runs over New Year, up to its last second
        let sunday = wed + 4. * DAY + 14.5 * 3600. - 1.;
        assert_eq!(Period::Week.since(sunday).unwrap(), "2026-12-28");
        assert_eq!((Period::Today.since(sunday).unwrap(), Period::Today.resets_in(sunday).unwrap()), ("2027-01-03".into(), "1m".into()));
        assert_eq!(Period::Week.since(sunday + 1.).unwrap(), "2027-01-04");
        assert_eq!((date(0), date(11_016)), ("1970-01-01".into(), "2000-02-29".into()));
        assert!(query(4, Some("2026-12-30")).contains("map=eq.4&created_at=gte.2026-12-30T00:00:00Z&order"));
        assert!(!query(4, None).contains("created_at="));
    }

    #[test]
    fn names_are_cleaned_and_capped() {
        assert_eq!(clean_name("  Mark's <b>Casino</b> Royale!!  "), "Marks bCasinob R");
        assert_eq!(default_name("ab12cd34"), "Player AB12");
    }
}
