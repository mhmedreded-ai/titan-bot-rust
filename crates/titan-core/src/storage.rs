use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::tasks::TaskItem;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("could not determine storage directory")]
    NoStorageDir,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StorageMode {
    Portable(PathBuf),
    System(PathBuf),
}

impl StorageMode {
    pub fn dir(&self) -> &Path {
        match self {
            Self::Portable(p) | Self::System(p) => p,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AccentTheme {
    #[default]
    Cyan,
    Purple,
    Red,
    Green,
    Gold,
}

impl AccentTheme {
    pub const ALL: [AccentTheme; 5] = [
        Self::Cyan,
        Self::Purple,
        Self::Red,
        Self::Green,
        Self::Gold,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cyan => "Cyan",
            Self::Purple => "Purple",
            Self::Red => "Red",
            Self::Green => "Green",
            Self::Gold => "Gold",
        }
    }

    pub fn hue_shift_deg(self) -> f32 {
        match self {
            Self::Cyan => 0.0,
            Self::Purple => 85.0,
            Self::Red => 165.0,
            Self::Green => -65.0,
            Self::Gold => -145.0,
        }
    }

    pub fn accent_rgb8(self) -> (u8, u8, u8) {
        match self {
            Self::Cyan => (0x00, 0xD8, 0xFF),
            Self::Purple => (0xB2, 0x6B, 0xFF),
            Self::Red => (0xFF, 0x4D, 0x6D),
            Self::Green => (0x3D, 0xF5, 0x8C),
            Self::Gold => (0xFF, 0xC8, 0x3D),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserSettings {
    pub follow_mouse: bool,
    pub pranks_on: bool,
    pub sound_on: bool,
    pub steps_on: bool,
    pub voice_on: bool,
    pub read_select: bool,
    #[serde(default)]
    pub accent_theme: AccentTheme,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            follow_mouse: true,
            pranks_on: true,
            sound_on: true,
            steps_on: true,
            voice_on: true,
            read_select: true,
            accent_theme: AccentTheme::Cyan,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProfile {
    pub name: String,
}

#[derive(Debug, Clone)]
pub struct Storage {
    mode: StorageMode,
}

impl Storage {
    /// Resolves storage directory:
    /// 1. If `portable.txt` or `data/` exists next to the executable, uses `<exe_dir>/data/`.
    /// 2. Otherwise falls back to OS-standard `directories::ProjectDirs` (XDG / AppData).
    pub fn resolve_default() -> Result<Self, StorageError> {
        if let Ok(exe) = std::env::current_exe() {
            if let Some(exe_dir) = exe.parent() {
                if let Some(mode) = detect_portable_in(exe_dir) {
                    return Ok(Self { mode });
                }
            }
        }
        let proj = ProjectDirs::from("com", "aititans", "titan-bot")
            .ok_or(StorageError::NoStorageDir)?;
        Ok(Self {
            mode: StorageMode::System(proj.data_local_dir().to_path_buf()),
        })
    }

    pub fn with_dir(dir: PathBuf) -> Self {
        Self {
            mode: StorageMode::Portable(dir),
        }
    }

    pub fn mode(&self) -> &StorageMode {
        &self.mode
    }

    pub fn dir(&self) -> &Path {
        self.mode.dir()
    }

    fn ensure_dir(&self) -> Result<(), StorageError> {
        fs::create_dir_all(self.dir())?;
        Ok(())
    }

    fn tasks_path(&self) -> PathBuf {
        self.dir().join("tasks.json")
    }

    fn settings_path(&self) -> PathBuf {
        self.dir().join("settings.json")
    }

    fn user_path(&self) -> PathBuf {
        self.dir().join("user.json")
    }

    pub fn load_tasks(&self) -> Vec<TaskItem> {
        let Ok(raw) = fs::read_to_string(self.tasks_path()) else {
            return Vec::new();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_tasks(&self, tasks: &[TaskItem]) -> Result<(), StorageError> {
        self.ensure_dir()?;
        let json = serde_json::to_string_pretty(tasks)?;
        fs::write(self.tasks_path(), json)?;
        Ok(())
    }

    pub fn load_settings(&self) -> UserSettings {
        let Ok(raw) = fs::read_to_string(self.settings_path()) else {
            return UserSettings::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &UserSettings) -> Result<(), StorageError> {
        self.ensure_dir()?;
        let json = serde_json::to_string_pretty(settings)?;
        fs::write(self.settings_path(), json)?;
        Ok(())
    }

    pub fn load_user_name(&self) -> String {
        let Ok(raw) = fs::read_to_string(self.user_path()) else {
            return String::new();
        };
        serde_json::from_str::<UserProfile>(&raw)
            .map(|u| u.name.chars().take(20).collect())
            .unwrap_or_default()
    }

    pub fn save_user_name(&self, name: &str) -> Result<(), StorageError> {
        self.ensure_dir()?;
        let clean: String = name.trim().chars().take(20).collect();
        let json = serde_json::to_string_pretty(&UserProfile { name: clean })?;
        fs::write(self.user_path(), json)?;
        Ok(())
    }
}

pub fn detect_portable_in(exe_dir: &Path) -> Option<StorageMode> {
    let data_dir = exe_dir.join("data");
    if exe_dir.join("portable.txt").exists() || data_dir.is_dir() {
        Some(StorageMode::Portable(data_dir))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    #[test]
    fn test_portable_detection_and_roundtrip() {
        let base = std::env::temp_dir().join(format!(
            "titan_storage_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();

        assert!(detect_portable_in(&base).is_none());

        fs::write(base.join("portable.txt"), b"").unwrap();
        let mode = detect_portable_in(&base).expect("portable detected via portable.txt");
        assert_eq!(mode, StorageMode::Portable(base.join("data")));

        let storage = Storage::with_dir(mode.dir().to_path_buf());
        storage.save_user_name("Omar").unwrap();
        assert_eq!(storage.load_user_name(), "Omar");

        let mut settings = UserSettings::default();
        settings.read_select = false;
        storage.save_settings(&settings).unwrap();
        assert!(!storage.load_settings().read_select);

        let due = NaiveDate::from_ymd_opt(2026, 12, 20)
            .unwrap()
            .and_hms_opt(9, 0, 0)
            .unwrap();
        storage
            .save_tasks(&[TaskItem {
                title: "Test".into(),
                due,
            }])
            .unwrap();
        assert_eq!(storage.load_tasks().len(), 1);

        let _ = fs::remove_dir_all(&base);
    }
}
