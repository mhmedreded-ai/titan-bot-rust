use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

const USER_AGENT: &str = "TitanRobot/5 (student project)";

#[derive(Debug, Error)]
pub enum NetError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("{0}")]
    Message(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct GeoPlace {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
}

#[derive(Debug, Deserialize)]
struct GeoResponse {
    results: Option<Vec<GeoPlaceRaw>>,
}

#[derive(Debug, Deserialize)]
struct GeoPlaceRaw {
    name: String,
    latitude: f64,
    longitude: f64,
}

#[derive(Debug, Deserialize)]
struct ForecastResponse {
    current: ForecastCurrent,
}

#[derive(Debug, Deserialize)]
struct ForecastCurrent {
    temperature_2m: f64,
    relative_humidity_2m: f64,
    wind_speed_10m: f64,
    #[serde(default)]
    weather_code: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct WikiResponse {
    query: Option<WikiQuery>,
}

#[derive(Debug, Deserialize)]
struct WikiQuery {
    pages: Option<std::collections::HashMap<String, WikiPage>>,
}

#[derive(Debug, Deserialize)]
struct WikiPage {
    index: i64,
    title: String,
    #[serde(default)]
    extract: String,
}

pub fn build_http_client() -> Result<reqwest::Client, NetError> {
    Ok(reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .timeout(Duration::from_secs(10))
        .build()?)
}

pub fn wiki_lang_for_topic(topic: &str) -> &'static str {
    if topic.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
        "ar"
    } else {
        "en"
    }
}

pub fn wmo_weather_description(code: u32) -> &'static str {
    match code {
        0 => "Clear sky",
        1 => "Mainly clear",
        2 => "Partly cloudy",
        3 => "Overcast",
        45 | 48 => "Fog",
        51 | 53 | 55 => "Drizzle",
        56 | 57 => "Freezing drizzle",
        61 | 63 | 65 => "Rain",
        66 | 67 => "Freezing rain",
        71 | 73 | 75 | 77 => "Snow",
        80..=82 => "Rain showers",
        85 | 86 => "Snow showers",
        95 => "Thunderstorm",
        96 | 99 => "Thunderstorm with hail",
        _ => "Unknown",
    }
}

pub fn parse_geocoding_json(raw: &str) -> Result<GeoPlace, NetError> {
    let parsed: GeoResponse = serde_json::from_str(raw)?;
    let place = parsed
        .results
        .and_then(|mut v| if v.is_empty() { None } else { Some(v.remove(0)) })
        .ok_or_else(|| NetError::Message("City not found.".into()))?;
    Ok(GeoPlace {
        name: place.name,
        latitude: place.latitude,
        longitude: place.longitude,
    })
}

pub fn parse_forecast_json(city_name: &str, raw: &str) -> Result<String, NetError> {
    let parsed: ForecastResponse = serde_json::from_str(raw)?;
    let cur = parsed.current;
    let cond_line = cur
        .weather_code
        .map(|c| format!("\nCondition: {}", wmo_weather_description(c)))
        .unwrap_or_default();
    Ok(format!(
        "{city_name}\nTemperature: {} °C\nHumidity: {}%\nWind: {} km/h{cond_line}\n\nSource: Open-Meteo",
        cur.temperature_2m, cur.relative_humidity_2m, cur.wind_speed_10m
    ))
}

pub fn parse_wikipedia_json(raw: &str) -> Result<String, NetError> {
    let parsed: WikiResponse = serde_json::from_str(raw)?;
    let mut pages: Vec<WikiPage> = parsed
        .query
        .and_then(|q| q.pages)
        .map(|m| m.into_values().collect())
        .unwrap_or_default();
    pages.sort_by_key(|p| p.index);

    if pages.is_empty() {
        return Ok("No result found. Try other words.".into());
    }

    let first = &pages[0];
    let extract: String = first.extract.chars().take(900).collect();
    let mut out = format!("{}\n\n{}", first.title, extract.trim());
    if pages.len() > 1 {
        let related: Vec<&str> = pages[1..].iter().map(|p| p.title.as_str()).collect();
        out.push_str("\n\nRelated: ");
        out.push_str(&related.join(" | "));
    }
    out.push_str("\n\nSource: Wikipedia");
    Ok(out)
}

pub async fn fetch_weather(city: &str) -> Result<String, NetError> {
    let trimmed = city.trim();
    if trimmed.is_empty() {
        return Err(NetError::Message("City name is empty.".into()));
    }
    let client = build_http_client()?;
    let geo_raw = client
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", trimmed), ("count", "1")])
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    let place = parse_geocoding_json(&geo_raw)?;

    let forecast_raw = client
        .get("https://api.open-meteo.com/v1/forecast")
        .query(&[
            ("latitude", place.latitude.to_string()),
            ("longitude", place.longitude.to_string()),
            (
                "current",
                "temperature_2m,relative_humidity_2m,wind_speed_10m,weather_code".to_string(),
            ),
        ])
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    parse_forecast_json(&place.name, &forecast_raw)
}

pub async fn fetch_wikipedia(topic: &str) -> Result<String, NetError> {
    let trimmed = topic.trim();
    if trimmed.is_empty() {
        return Err(NetError::Message("Search topic is empty.".into()));
    }
    let lang = wiki_lang_for_topic(trimmed);
    let url = format!("https://{lang}.wikipedia.org/w/api.php");
    let client = build_http_client()?;
    let raw = client
        .get(url)
        .query(&[
            ("action", "query"),
            ("format", "json"),
            ("generator", "search"),
            ("gsrsearch", trimmed),
            ("gsrlimit", "3"),
            ("prop", "extracts"),
            ("exintro", "1"),
            ("explaintext", "1"),
            ("exlimit", "3"),
        ])
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;

    parse_wikipedia_json(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_geocoding_and_forecast_offline() {
        let geo_json = r#"{"results":[{"name":"Cairo","latitude":30.0626,"longitude":31.2497}]}"#;
        let place = parse_geocoding_json(geo_json).expect("valid geo");
        assert_eq!(place.name, "Cairo");
        assert!((place.latitude - 30.0626).abs() < 1e-4);

        let empty_geo = r#"{"generationtime_ms":0.2}"#;
        assert!(parse_geocoding_json(empty_geo).is_err());

        let forecast_json = r#"{"current":{"temperature_2m":24.5,"relative_humidity_2m":48,"wind_speed_10m":12.3,"weather_code":2}}"#;
        let formatted = parse_forecast_json(&place.name, forecast_json).expect("valid forecast");
        assert!(formatted.contains("Cairo"));
        assert!(formatted.contains("24.5 °C"));
        assert!(formatted.contains("48%"));
        assert!(formatted.contains("12.3 km/h"));
        assert!(formatted.contains("Partly cloudy"));
        assert!(formatted.contains("Open-Meteo"));
    }

    #[test]
    fn test_parse_wikipedia_and_lang_offline() {
        assert_eq!(wiki_lang_for_topic("الذكاء الاصطناعي"), "ar");
        assert_eq!(wiki_lang_for_topic("Rust programming"), "en");

        let wiki_json = r#"{
            "query": {
                "pages": {
                    "2": {"index": 2, "title": "Cargo", "extract": "Package manager"},
                    "1": {"index": 1, "title": "Rust (programming language)", "extract": "Rust is a systems language."}
                }
            }
        }"#;
        let summary = parse_wikipedia_json(wiki_json).expect("valid wiki");
        assert!(summary.starts_with("Rust (programming language)"));
        assert!(summary.contains("Rust is a systems language."));
        assert!(summary.contains("Related: Cargo"));
        assert!(summary.contains("Source: Wikipedia"));

        let no_pages = r#"{"batchcomplete":""}"#;
        assert_eq!(
            parse_wikipedia_json(no_pages).unwrap(),
            "No result found. Try other words."
        );
    }
}
