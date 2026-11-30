//! The sound library: `sounds.json` plus a `sounds/` folder of copied files, both in
//! the app's data folder, and the decoded audio kept in memory for instant playback.

use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use soundpad_audio::sounds::EXTENSIONS;
use soundpad_audio::{decode_file, DecodedSound, PlayOptions, Route};

/// What a second press does while the sound is still playing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RepeatMode {
    #[default]
    Restart,
    Stop,
    Overlap,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SoundEntry {
    pub id: String,
    pub name: String,
    /// File name inside the `sounds/` folder.
    pub file: String,
    /// The name of the file the user imported, shown in the editor.
    pub original_file: String,
    pub volume: f32,
    pub start_ms: u32,
    pub end_ms: Option<u32>,
    pub on_repeat: RepeatMode,
    /// Icon name and colour for the tile (see `guess_look`).
    pub icon: String,
    pub color: String,
    /// Global shortcut, from phase 3 on.
    pub hotkey: Option<String>,
    /// Starred in Biblioteca.
    pub favorite: bool,
}

impl Default for SoundEntry {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            file: String::new(),
            original_file: String::new(),
            volume: 0.8,
            start_ms: 0,
            end_ms: None,
            on_repeat: RepeatMode::Restart,
            icon: "music".into(),
            color: "blurple".into(),
            favorite: false,
            hotkey: None,
        }
    }
}

impl SoundEntry {
    pub fn play_options(&self, route: Route) -> PlayOptions {
        PlayOptions {
            volume: self.volume,
            start_ms: self.start_ms,
            end_ms: self.end_ms,
            route,
        }
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct LibraryFile {
    version: u32,
    sounds: Vec<SoundEntry>,
}

/// A sound as the UI sees it: the saved entry plus facts from decoding.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SoundView {
    #[serde(flatten)]
    pub entry: SoundEntry,
    /// Matches `PlayingSound::sound_key` in status events.
    pub key: u64,
    pub duration_ms: u32,
    pub sample_rate: u32,
    pub peak_db: f32,
    pub suggested_volume: f32,
    /// `Some` when the file is missing or unreadable.
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportFailure {
    pub file: String,
    pub error: String,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub added: Vec<SoundView>,
    pub failed: Vec<ImportFailure>,
}

pub struct Library {
    data_dir: PathBuf,
    entries: Vec<SoundEntry>,
    decoded: HashMap<String, Result<Arc<DecodedSound>, String>>,
    keys: HashMap<String, u64>,
    next_key: u64,
}

impl Library {
    /// Loads `sounds.json` and decodes every sound into memory.
    pub fn load(data_dir: PathBuf) -> Self {
        let file: LibraryFile = fs::read_to_string(data_dir.join("sounds.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let mut lib = Self {
            data_dir,
            entries: Vec::new(),
            decoded: HashMap::new(),
            keys: HashMap::new(),
            next_key: 1,
        };
        for entry in file.sounds {
            lib.decode(&entry);
            lib.key_for(&entry.id);
            lib.entries.push(entry);
        }
        lib
    }

    fn sounds_dir(&self) -> PathBuf {
        self.data_dir.join("sounds")
    }

    fn save(&self) -> io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        let path = self.data_dir.join("sounds.json");
        let tmp = path.with_extension("json.tmp");
        let file = LibraryFile {
            version: 1,
            sounds: self.entries.clone(),
        };
        fs::write(&tmp, serde_json::to_vec_pretty(&file)?)?;
        fs::rename(tmp, path)
    }

    fn key_for(&mut self, id: &str) -> u64 {
        if let Some(k) = self.keys.get(id) {
            return *k;
        }
        let k = self.next_key;
        self.next_key += 1;
        self.keys.insert(id.to_string(), k);
        k
    }

    fn decode(&mut self, entry: &SoundEntry) {
        let path = self.sounds_dir().join(&entry.file);
        let result = decode_file(&path).map(Arc::new).map_err(|e| e.to_string());
        if let Err(err) = &result {
            log::warn!("could not load {}: {err}", path.display());
        }
        self.decoded.insert(entry.id.clone(), result);
    }

    fn view(&self, entry: &SoundEntry) -> SoundView {
        let key = self.keys.get(&entry.id).copied().unwrap_or(0);
        match self.decoded.get(&entry.id) {
            Some(Ok(sound)) => SoundView {
                entry: entry.clone(),
                key,
                duration_ms: sound.analysis.duration_ms,
                sample_rate: sound.analysis.sample_rate,
                peak_db: sound.analysis.peak_db,
                suggested_volume: sound.analysis.suggested_volume,
                error: None,
            },
            other => SoundView {
                entry: entry.clone(),
                key,
                duration_ms: 0,
                sample_rate: 0,
                peak_db: -96.0,
                suggested_volume: 1.0,
                error: Some(match other {
                    Some(Err(e)) => e.clone(),
                    _ => "arquivo não carregado".into(),
                }),
            },
        }
    }

    pub fn list(&self) -> Vec<SoundView> {
        self.entries.iter().map(|e| self.view(e)).collect()
    }

    pub fn get(&self, id: &str) -> Option<(&SoundEntry, Arc<DecodedSound>, u64)> {
        let entry = self.entries.iter().find(|e| e.id == id)?;
        let sound = self.decoded.get(id)?.as_ref().ok()?.clone();
        Some((entry, sound, *self.keys.get(id)?))
    }

    pub fn waveform(&self, id: &str) -> Option<Vec<f32>> {
        match self.decoded.get(id)? {
            Ok(s) => Some(s.analysis.waveform.clone()),
            Err(_) => None,
        }
    }

    /// Copies files into the library. Each file is decoded first, so broken files are
    /// reported instead of added.
    pub fn import(&mut self, paths: &[PathBuf]) -> ImportResult {
        let mut result = ImportResult::default();
        let dir = self.sounds_dir();
        if let Err(e) = fs::create_dir_all(&dir) {
            for p in paths {
                result.failed.push(ImportFailure {
                    file: display_name(p),
                    error: e.to_string(),
                });
            }
            return result;
        }

        for path in paths {
            let file_name = display_name(path);
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_lowercase)
                .unwrap_or_default();
            if !EXTENSIONS.contains(&ext.as_str()) {
                result.failed.push(ImportFailure {
                    file: file_name,
                    error: "formato não suportado (use mp3, wav, ogg, flac ou m4a)".into(),
                });
                continue;
            }
            let decoded = match decode_file(path) {
                Ok(d) => d,
                Err(e) => {
                    result.failed.push(ImportFailure {
                        file: file_name,
                        error: e.to_string(),
                    });
                    continue;
                }
            };
            let id = new_id();
            let stored = format!("{id}.{ext}");
            if let Err(e) = fs::copy(path, dir.join(&stored)) {
                result.failed.push(ImportFailure {
                    file: file_name,
                    error: e.to_string(),
                });
                continue;
            }
            let name = pretty_name(path);
            let (icon, color) = guess_look(&name, self.entries.len());
            let entry = SoundEntry {
                id: id.clone(),
                name,
                file: stored,
                original_file: file_name,
                // Round to 5% so the slider shows a tidy number.
                volume: (decoded.analysis.suggested_volume * 20.0).round() / 20.0,
                icon: icon.into(),
                color: color.into(),
                ..Default::default()
            };
            self.decoded.insert(id.clone(), Ok(Arc::new(decoded)));
            self.key_for(&id);
            self.entries.push(entry.clone());
            result.added.push(self.view(&entry));
        }
        if let Err(e) = self.save() {
            log::error!("could not save sounds.json: {e}");
        }
        result
    }

    /// Saves edits from the editor. The id and stored file cannot change.
    pub fn update(&mut self, mut edited: SoundEntry) -> Option<SoundView> {
        let entry = self.entries.iter_mut().find(|e| e.id == edited.id)?;
        edited.file = entry.file.clone();
        edited.original_file = entry.original_file.clone();
        edited.volume = edited.volume.clamp(0.0, 2.0);
        if let Some(end) = edited.end_ms {
            if end <= edited.start_ms {
                edited.end_ms = None;
            }
        }
        edited.name = edited.name.trim().to_string();
        if edited.name.is_empty() {
            edited.name = entry.name.clone();
        }
        edited.hotkey = edited.hotkey.filter(|h| !h.trim().is_empty());
        *entry = edited.clone();
        // A shortcut belongs to one sound: giving it to this one takes it from any other.
        if let Some(id) = edited.hotkey.as_deref().and_then(hotkey_id) {
            for other in self.entries.iter_mut().filter(|e| e.id != edited.id) {
                if other.hotkey.as_deref().and_then(hotkey_id) == Some(id) {
                    other.hotkey = None;
                }
            }
        }
        if let Err(e) = self.save() {
            log::error!("could not save sounds.json: {e}");
        }
        Some(self.view(&edited))
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let Some(index) = self.entries.iter().position(|e| e.id == id) else {
            return false;
        };
        let entry = self.entries.remove(index);
        let _ = fs::remove_file(self.sounds_dir().join(&entry.file));
        self.decoded.remove(id);
        if let Err(e) = self.save() {
            log::error!("could not save sounds.json: {e}");
        }
        true
    }

    /// Moves a sound to a new position in the grid.
    pub fn reorder(&mut self, ids: &[String]) {
        let mut by_id: HashMap<String, SoundEntry> =
            self.entries.drain(..).map(|e| (e.id.clone(), e)).collect();
        let mut ordered: Vec<SoundEntry> = ids.iter().filter_map(|id| by_id.remove(id)).collect();
        // Anything the UI didn't mention keeps its place at the end.
        let mut rest: Vec<SoundEntry> = by_id.into_values().collect();
        rest.sort_by(|a, b| a.id.cmp(&b.id));
        ordered.extend(rest);
        self.entries = ordered;
        let _ = self.save();
    }
}

fn hotkey_id(accelerator: &str) -> Option<u32> {
    crate::hotkeys::parse(accelerator).ok().map(|s| s.id())
}

/// (id, name, hotkey) of every sound, in grid order, for registering shortcuts.
impl Library {
    pub fn hotkeys(&self) -> Vec<(String, String, Option<String>)> {
        self.entries
            .iter()
            .map(|e| (e.id.clone(), e.name.clone(), e.hotkey.clone()))
            .collect()
    }
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// Time-based id, unique within this process and sortable by import time.
fn new_id() -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    format!(
        "s{millis:x}{:04x}",
        COUNTER.fetch_add(1, Ordering::Relaxed) & 0xffff
    )
}

/// "air_horn-loud.mp3" -> "Air horn loud".
pub fn pretty_name(path: &Path) -> String {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let spaced: String = stem
        .chars()
        .map(|c| {
            if c == '_' || c == '-' || c == '.' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let words: Vec<&str> = spaced.split_whitespace().collect();
    let joined = words.join(" ");
    let mut chars = joined.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => "Som".into(),
    }
}

/// Picks a tile icon and colour from words in the name, like the design's examples.
pub fn guess_look(name: &str, index: usize) -> (&'static str, &'static str) {
    let n = name.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| n.contains(w));
    if has(&["aplaus", "applause", "clap", "palma"]) {
        ("hand", "yellow")
    } else if has(&["risada", "laugh", "haha", "kkk", "rindo"]) {
        ("laugh", "green")
    } else if has(&["horn", "buzina", "sirene", "siren", "alarm", "alarme"]) {
        ("megaphone", "red")
    } else if has(&["suspense", "drama", "dramatic", "tens"]) {
        ("clapperboard", "blue")
    } else if has(&["vitoria", "vitória", "win", "victory", "ganh", "tada"]) {
        ("trophy", "yellow")
    } else if has(&["erro", "error", "fail", "wrong", "errado", "buzzer"]) {
        ("x", "red")
    } else if has(&["bruh", "meh", "sad", "triste"]) {
        ("meh", "blurple")
    } else if has(&["drum", "tss", "bateria", "rimshot", "ba dum"]) {
        ("drum", "green")
    } else if has(&["grilo", "cricket", "silencio", "silêncio"]) {
        ("moon", "blue")
    } else if has(&["moeda", "coin", "dinheiro", "money", "cash"]) {
        ("coins", "yellow")
    } else {
        const COLORS: [&str; 5] = ["blurple", "green", "yellow", "blue", "red"];
        ("music", COLORS[index % COLORS.len()])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn write_wav(path: &Path, seconds: f32) {
        let rate = 22_050u32;
        let n = (rate as f32 * seconds) as usize;
        let data_len = (n * 2) as u32;
        let mut f = fs::File::create(path).unwrap();
        for chunk in [
            &b"RIFF"[..],
            &(36 + data_len).to_le_bytes(),
            b"WAVEfmt ",
            &16u32.to_le_bytes(),
            &1u16.to_le_bytes(),
            &1u16.to_le_bytes(),
            &rate.to_le_bytes(),
            &(rate * 2).to_le_bytes(),
            &2u16.to_le_bytes(),
            &16u16.to_le_bytes(),
            b"data",
            &data_len.to_le_bytes(),
        ] {
            f.write_all(chunk).unwrap();
        }
        for i in 0..n {
            let s = (0.5 * (i as f32 * 0.1).sin() * 32767.0) as i16;
            f.write_all(&s.to_le_bytes()).unwrap();
        }
    }

    #[test]
    fn import_edit_reload_remove() {
        let src = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let wav = src.path().join("air_horn.wav");
        write_wav(&wav, 0.4);
        let junk = src.path().join("notes.txt");
        fs::write(&junk, "hi").unwrap();

        let mut lib = Library::load(data.path().to_path_buf());
        let result = lib.import(&[wav, junk]);
        assert_eq!(result.added.len(), 1);
        assert_eq!(result.failed.len(), 1);
        let added = &result.added[0];
        assert_eq!(added.entry.name, "Air horn");
        assert_eq!(added.entry.icon, "megaphone");
        assert_eq!(added.duration_ms, 400);
        assert!(added.key > 0);
        // The library owns a copy, so deleting the original is fine.
        assert!(data.path().join("sounds").join(&added.entry.file).exists());

        let mut edited = added.entry.clone();
        edited.name = "Buzina".into();
        edited.volume = 0.45;
        edited.on_repeat = RepeatMode::Overlap;
        edited.start_ms = 100;
        edited.end_ms = Some(50); // invalid: before start, so it becomes "to the end"
        lib.update(edited).unwrap();

        let reloaded = Library::load(data.path().to_path_buf());
        let list = reloaded.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].entry.name, "Buzina");
        assert_eq!(list[0].entry.volume, 0.45);
        assert_eq!(list[0].entry.on_repeat, RepeatMode::Overlap);
        assert_eq!(list[0].entry.end_ms, None);
        assert!(list[0].error.is_none());
        assert_eq!(reloaded.waveform(&list[0].entry.id).unwrap().len(), 160);

        let mut lib = reloaded;
        let id = list[0].entry.id.clone();
        assert!(lib.remove(&id));
        assert!(lib.list().is_empty());
        assert!(!data
            .path()
            .join("sounds")
            .join(&list[0].entry.file)
            .exists());
    }

    #[test]
    fn missing_file_shows_an_error_instead_of_vanishing() {
        let data = tempfile::tempdir().unwrap();
        let file = LibraryFile {
            version: 1,
            sounds: vec![SoundEntry {
                id: "s1".into(),
                name: "Sumiu".into(),
                file: "s1.mp3".into(),
                ..Default::default()
            }],
        };
        fs::write(
            data.path().join("sounds.json"),
            serde_json::to_string(&file).unwrap(),
        )
        .unwrap();
        let lib = Library::load(data.path().to_path_buf());
        let list = lib.list();
        assert_eq!(list.len(), 1);
        assert!(list[0].error.is_some());
        assert!(lib.get("s1").is_none());
    }

    #[test]
    fn names_and_looks() {
        assert_eq!(
            pretty_name(Path::new("/x/risada-do-chaves.mp3")),
            "Risada do chaves"
        );
        assert_eq!(pretty_name(Path::new("/x/.mp3")), "Mp3");
        assert_eq!(guess_look("Aplauso", 0), ("hand", "yellow"));
        assert_eq!(guess_look("Ba dum tss", 0), ("drum", "green"));
        assert_eq!(guess_look("Qualquer", 1), ("music", "green"));
    }

    #[test]
    fn a_hotkey_moves_to_the_sound_that_takes_it() {
        let data = tempfile::tempdir().unwrap();
        let mut lib = Library::load(data.path().to_path_buf());
        for (id, key) in [("a", Some("F13")), ("b", None)] {
            lib.entries.push(SoundEntry {
                id: id.into(),
                name: id.into(),
                hotkey: key.map(Into::into),
                ..Default::default()
            });
        }
        let mut b = lib.entries[1].clone();
        b.hotkey = Some("f13".into());
        lib.update(b);
        assert_eq!(lib.entries[0].hotkey, None);
        assert_eq!(lib.entries[1].hotkey.as_deref(), Some("f13"));
    }

    #[test]
    fn reorder_keeps_unknown_sounds() {
        let data = tempfile::tempdir().unwrap();
        let mut lib = Library::load(data.path().to_path_buf());
        for id in ["a", "b", "c"] {
            lib.entries.push(SoundEntry {
                id: id.into(),
                ..Default::default()
            });
        }
        lib.reorder(&["c".into(), "a".into()]);
        let ids: Vec<_> = lib.entries.iter().map(|e| e.id.as_str()).collect();
        assert_eq!(ids, ["c", "a", "b"]);
    }
}
