//! The weather over a town the player typed in, for the village on Home, from
//! Open-Meteo (free for non-commercial use, data CC BY 4.0).
//!
//! **What it is sent, and nothing more:** the words typed, once, to find the
//! town; then the town's place rounded to a tenth of a degree (about 10 km).
//! No Banada header goes with either, and nothing of it goes to Banada's own
//! site or into a log: errors here carry no address.

use std::{io::Read, time::Duration};

use serde::{Deserialize, Serialize};

const FIND_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const REPORT_URL: &str = "https://api.open-meteo.com/v1/forecast";
const MAX_BYTES: u64 = 64 * 1024;
/// How long either side of sunrise and sunset counts as dawn and dusk.
const TWILIGHT: i64 = 45 * 60;
/// Wind from which snow is blown sideways, km/h.
const WINDY: f32 = 30.0;

/// A town as kept in the settings: its name as shown, and where, rounded.
#[derive(Clone, Default, PartialEq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Town {
    pub name: String,
    pub latitude: f32,
    pub longitude: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Sky {
    Clear,
    Cloudy,
    Rain,
    Snow,
    Blizzard,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hour {
    Night,
    Dawn,
    Day,
    Dusk,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Report {
    pub sky: Sky,
    /// Seconds since 1970, today's at the town.
    pub sunrise: i64,
    pub sunset: i64,
}

impl Report {
    /// The hour at the town when it is `now`, seconds since 1970. A report
    /// kept over midnight goes by the same times a day later.
    pub fn hour(&self, now: i64) -> Hour {
        const DAY: i64 = 86_400;
        let since = (now - self.sunrise + TWILIGHT).rem_euclid(DAY) - TWILIGHT;
        let length = self.sunset - self.sunrise;
        match since {
            s if s <= TWILIGHT => Hour::Dawn,
            s if s < length - TWILIGHT => Hour::Day,
            s if s <= length + TWILIGHT => Hour::Dusk,
            _ => Hour::Night,
        }
    }
}

/// The WMO code and the wind, as the village shows them.
fn sky(code: u16, wind: f32) -> Sky {
    match code {
        0 | 1 => Sky::Clear,
        71..=77 | 85 | 86 => {
            if wind >= WINDY {
                Sky::Blizzard
            } else {
                Sky::Snow
            }
        }
        51..=67 | 80..=82 | 95..=99 => Sky::Rain,
        _ => Sky::Cloudy,
    }
}

fn get(url: &str, query: &[(&str, &str)]) -> Result<Vec<u8>, String> {
    let lost = |_| "Couldn't reach the weather service.".to_owned();
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .user_agent("Banada")
        .build()
        .map_err(lost)?;
    let reply = client.get(url).query(query).send().and_then(|r| r.error_for_status()).map_err(lost)?;
    let mut bytes = Vec::new();
    reply.take(MAX_BYTES).read_to_end(&mut bytes).map_err(|_| "Couldn't reach the weather service.".to_owned())?;
    Ok(bytes)
}

/// The town that `words` name. `Ok(None)`: there is none of that name.
pub fn find_town(words: &str) -> Result<Option<Town>, String> {
    let words = words.trim();
    if words.chars().count() < 2 {
        return Ok(None);
    }
    read_town(&get(FIND_URL, &[("name", words), ("count", "1"), ("language", "en"), ("format", "json")])?)
}

fn read_town(bytes: &[u8]) -> Result<Option<Town>, String> {
    #[derive(Deserialize)]
    struct Found {
        name: String,
        latitude: f32,
        longitude: f32,
        admin1: Option<String>,
        country: Option<String>,
    }
    #[derive(Deserialize)]
    struct Reply {
        #[serde(default)]
        results: Vec<Found>,
    }
    let reply: Reply = serde_json::from_slice(bytes).map_err(|_| "The weather service's answer made no sense.".to_owned())?;
    Ok(reply.results.into_iter().next().map(|f| {
        let parts = [Some(f.name), f.admin1, f.country].into_iter().flatten();
        let mut names: Vec<String> = parts.map(|p| p.chars().filter(|c| !c.is_control()).take(40).collect()).collect();
        names.dedup();
        let round = |v: f32| (v * 10.0).round() / 10.0;
        Town { name: names.join(", "), latitude: round(f.latitude), longitude: round(f.longitude) }
    }))
}

/// The weather over `town` now.
pub fn report(town: &Town) -> Result<Report, String> {
    let (latitude, longitude) = (format!("{:.1}", town.latitude), format!("{:.1}", town.longitude));
    read_report(&get(
        REPORT_URL,
        &[
            ("latitude", &latitude),
            ("longitude", &longitude),
            ("current", "weather_code,wind_speed_10m"),
            ("daily", "sunrise,sunset"),
            ("timeformat", "unixtime"),
            ("timezone", "auto"),
            ("forecast_days", "1"),
        ],
    )?)
}

fn read_report(bytes: &[u8]) -> Result<Report, String> {
    #[derive(Deserialize)]
    struct Now {
        weather_code: u16,
        wind_speed_10m: f32,
    }
    #[derive(Deserialize)]
    struct Days {
        sunrise: Vec<i64>,
        sunset: Vec<i64>,
    }
    #[derive(Deserialize)]
    struct Reply {
        current: Now,
        daily: Days,
    }
    let nonsense = || "The weather service's answer made no sense.".to_owned();
    let reply: Reply = serde_json::from_slice(bytes).map_err(|_| nonsense())?;
    let (Some(&sunrise), Some(&sunset)) = (reply.daily.sunrise.first(), reply.daily.sunset.first()) else { return Err(nonsense()) };
    Ok(Report { sky: sky(reply.current.weather_code, reply.current.wind_speed_10m), sunrise, sunset })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_town_is_kept_rounded() {
        let reply = br#"{"results":[{"name":"Halifax","latitude":44.64601,"longitude":-63.57365,"admin1":"Nova Scotia","country":"Canada"}]}"#;
        let town = read_town(reply).unwrap().unwrap();
        assert_eq!(town.name, "Halifax, Nova Scotia, Canada");
        assert_eq!((town.latitude, town.longitude), (44.6, -63.6));
        assert_eq!(read_town(br#"{"generationtime_ms":0.1}"#).unwrap(), None);
        assert!(read_town(b"<html>").is_err());
    }

    #[test]
    fn a_report_reads_and_tells_the_hour() {
        let reply = br#"{"current":{"weather_code":73,"wind_speed_10m":35.0},"daily":{"sunrise":[100000],"sunset":[130000]}}"#;
        let report = read_report(reply).unwrap();
        assert_eq!(report.sky, Sky::Blizzard);
        assert_eq!(report.hour(100_000), Hour::Dawn);
        assert_eq!(report.hour(115_000), Hour::Day);
        assert_eq!(report.hour(130_000), Hour::Dusk);
        assert_eq!(report.hour(150_000), Hour::Night);
        assert_eq!(report.hour(98_000), Hour::Dawn, "just before the sun");
        assert_eq!(report.hour(115_000 + 86_400), Hour::Day, "the next day");
        assert_eq!((sky(0, 0.0), sky(3, 0.0), sky(61, 50.0), sky(71, 5.0)), (Sky::Clear, Sky::Cloudy, Sky::Rain, Sky::Snow));
    }
}
