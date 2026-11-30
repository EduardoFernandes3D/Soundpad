//! "Explorar": search Myinstants, preview a sound and add it to the library.
//!
//! Myinstants has no public API, so this reads its search pages like a browser
//! would. Each result on the page looks like:
//!
//! ```html
//! <div class="instant">
//!   <button class="small-button" onclick="play('/media/sounds/bruh.mp3', 'loader-123', 'bruh-123')" ...>
//!   <a href="/en/instant/bruh-123/" class="instant-link link-secondary">Bruh</a>
//! </div>
//! ```
//!
//! If the site changes its layout the parser returns nothing and the screen says so.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;

const SITE: &str = "https://www.myinstants.com";
const MAX_BYTES: u64 = 15 * 1024 * 1024;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) SoundPad/0.1";

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebSound {
    pub title: String,
    /// Absolute https URL of the mp3.
    pub audio_url: String,
    /// The sound's page on Myinstants, if found.
    pub page_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPage {
    pub sounds: Vec<WebSound>,
    /// Whether a next page link was on the page.
    pub has_more: bool,
}

/// Empty query = what's popular in Brazil right now.
pub fn search_url(query: &str, page: u32) -> String {
    let q = query.trim();
    let page = page.max(1);
    if q.is_empty() {
        format!("{SITE}/en/index/br/?page={page}")
    } else {
        format!("{SITE}/en/search/?name={}&page={page}", encode(q))
    }
}

pub fn search(query: &str, page: u32) -> Result<SearchPage, String> {
    let url = search_url(query, page);
    let html = match agent().get(&url).call() {
        Ok(r) => r
            .into_string()
            .map_err(|e| format!("resposta inválida do Myinstants ({e})"))?,
        // Past the last page the site answers 404: that just means no more results.
        Err(ureq::Error::Status(404, _)) => {
            return Ok(SearchPage {
                sounds: Vec::new(),
                has_more: false,
            })
        }
        Err(e) => return Err(format!("não deu para abrir o Myinstants ({e})")),
    };
    Ok(SearchPage {
        has_more: html.contains(&format!("page={}", page.max(1) + 1)),
        sounds: parse(&html),
    })
}

/// Only files from Myinstants' own sound folder are downloaded.
pub fn checked_audio_url(url: &str) -> Result<String, String> {
    let absolute = if url.starts_with('/') {
        format!("{SITE}{url}")
    } else {
        url.to_string()
    };
    let ok = absolute.starts_with(&format!("{SITE}/media/sounds/"))
        && !absolute.contains("..")
        && absolute.len() < 400;
    if ok {
        Ok(absolute)
    } else {
        Err("endereço de som inválido".into())
    }
}

/// Downloads a sound into `cache_dir` (once) and returns the local file.
pub fn fetch(url: &str, cache_dir: &Path) -> Result<PathBuf, String> {
    let url = checked_audio_url(url)?;
    let file_name = url.rsplit('/').next().unwrap_or("som.mp3");
    let file_name = safe_file_name(file_name);
    let path = cache_dir.join(&file_name);
    if path.exists() {
        return Ok(path);
    }
    fs::create_dir_all(cache_dir).map_err(|e| e.to_string())?;
    let response = agent()
        .get(&url)
        .call()
        .map_err(|e| format!("não deu para baixar o som ({e})"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("download interrompido ({e})"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("som grande demais (mais de 15 MB)".into());
    }
    let tmp = path.with_extension("part");
    fs::write(&tmp, &bytes).map_err(|e| e.to_string())?;
    fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(15))
        .user_agent(USER_AGENT)
        .build()
}

/// Pulls every sound out of a Myinstants listing page.
pub fn parse(html: &str) -> Vec<WebSound> {
    let mut sounds: Vec<WebSound> = Vec::new();
    let mut rest = html;
    while let Some(at) = rest.find("play('") {
        rest = &rest[at + "play('".len()..];
        let Some(end) = rest.find('\'') else { break };
        let path = &rest[..end];
        if !path.contains("/media/sounds/") {
            continue;
        }
        let Ok(audio_url) = checked_audio_url(&decode_entities(path)) else {
            continue;
        };
        if sounds.iter().any(|s| s.audio_url == audio_url) {
            continue;
        }
        // The title is the next instant link, before the next play button.
        let block_end = rest.find("play('").unwrap_or(rest.len());
        let block = &rest[..block_end];
        let (title, page_url) =
            instant_link(block).unwrap_or_else(|| (title_from_file(path), None));
        sounds.push(WebSound {
            title,
            audio_url,
            page_url,
        });
    }
    sounds
}

/// `<a href="/en/instant/x-1/" class="instant-link ...">Title</a>` → (Title, url).
fn instant_link(block: &str) -> Option<(String, Option<String>)> {
    let class_at = block.find("instant-link")?;
    let tag_start = block[..class_at].rfind("<a")?;
    let tag_end = class_at + block[class_at..].find('>')?;
    let tag = &block[tag_start..tag_end];
    let href = tag
        .find("href=\"")
        .map(|i| &tag[i + 6..])
        .and_then(|s| s.find('"').map(|j| &s[..j]))
        .map(|h| {
            if h.starts_with('/') {
                format!("{SITE}{h}")
            } else {
                h.to_string()
            }
        });
    let text_end = tag_end + 1 + block[tag_end + 1..].find("</a>")?;
    let title = strip_tags(&block[tag_end + 1..text_end]);
    let title = decode_entities(title.trim());
    if title.is_empty() {
        return None;
    }
    Some((title, href))
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn title_from_file(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    let name = name.rsplit_once('.').map(|(n, _)| n).unwrap_or(name);
    name.replace(['_', '-'], " ").trim().to_string()
}

fn decode_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let Some(semi) = rest[..rest.len().min(10)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..semi];
        let decoded = match entity {
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" | "#39" | "#x27" => Some('\''),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "nbsp" => Some(' '),
            e if e.starts_with("#x") => u32::from_str_radix(&e[2..], 16)
                .ok()
                .and_then(char::from_u32),
            e if e.starts_with('#') => e[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[semi + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Percent-encodes a search query.
fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// A file name that is safe on Windows.
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        "som.mp3".into()
    } else {
        cleaned.chars().take(80).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
<div class="instants result-page">
  <div class="instant">
    <div class="circle small-button-background" style="background-color:#FF0000"></div>
    <button class="small-button" onclick="play('/media/sounds/movie_1.mp3', 'loader-26614', 'bruh-sound-effect-26614')" title="Play BRUH sound" type="button"></button>
    <div class="loader" id="loader-26614"></div>
    <a href="/en/instant/bruh-sound-effect-26614/" class="instant-link link-secondary">BRUH</a>
    <div class="result-page-instant-sharebox"><button class="instant-action-button" title="Add BRUH to my favorites list"></button></div>
  </div>
  <div class="instant">
    <button class="small-button" onclick="play('/media/sounds/vine-boom.mp3', 'loader-49984', 'vine-boom-sound-49984')" type="button"></button>
    <a href="/en/instant/vine-boom-sound-49984/" class="instant-link link-secondary">Vine Boom &amp; Bass &#39;Sound&#39;</a>
  </div>
  <div class="instant">
    <button class="small-button" onclick="play('/media/sounds/vine-boom.mp3', 'loader-1', 'dup-1')"></button>
    <a href="/en/instant/dup-1/" class="instant-link">Duplicate</a>
  </div>
  <div class="instant">
    <button class="small-button" onclick="play('/media/sounds/faustao_errou.mp3', 'loader-2', 'x-2')"></button>
  </div>
</div>
<a href="?name=bruh&page=2">Next</a>
"#;

    #[test]
    fn parses_results() {
        let sounds = parse(PAGE);
        assert_eq!(sounds.len(), 3, "{sounds:#?}");
        assert_eq!(sounds[0].title, "BRUH");
        assert_eq!(
            sounds[0].audio_url,
            "https://www.myinstants.com/media/sounds/movie_1.mp3"
        );
        assert_eq!(
            sounds[0].page_url.as_deref(),
            Some("https://www.myinstants.com/en/instant/bruh-sound-effect-26614/")
        );
        assert_eq!(sounds[1].title, "Vine Boom & Bass 'Sound'");
        // No link: the title comes from the file name.
        assert_eq!(sounds[2].title, "faustao errou");
    }

    #[test]
    fn only_myinstants_sound_files_are_fetched() {
        assert!(checked_audio_url("/media/sounds/a.mp3").is_ok());
        assert!(checked_audio_url("https://evil.example/media/sounds/a.mp3").is_err());
        assert!(checked_audio_url("/media/sounds/../../etc/passwd").is_err());
        assert!(checked_audio_url("/static/a.mp3").is_err());
    }

    #[test]
    fn builds_search_urls() {
        assert_eq!(
            search_url("ai que delícia", 2),
            "https://www.myinstants.com/en/search/?name=ai+que+del%C3%ADcia&page=2"
        );
        assert_eq!(
            search_url("  ", 0),
            "https://www.myinstants.com/en/index/br/?page=1"
        );
    }

    #[test]
    fn file_names_are_safe() {
        assert_eq!(safe_file_name("../a:b?.mp3"), "_a_b_.mp3");
        assert_eq!(safe_file_name(""), "som.mp3");
    }
}
