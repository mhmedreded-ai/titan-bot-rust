use std::fmt;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TtsLanguage {
    Arabic,
    English,
}

impl TtsLanguage {
    pub fn default_edge_voice(self) -> &'static str {
        match self {
            Self::Arabic => "ar-EG-ShakirNeural",
            Self::English => "en-US-GuyNeural",
        }
    }
}

pub fn detect_language(text: &str) -> TtsLanguage {
    let arabic = text
        .chars()
        .filter(|&c| ('\u{0600}'..='\u{06FF}').contains(&c))
        .count();
    let latin = text
        .chars()
        .filter(|c| c.is_ascii() && c.is_alphabetic())
        .count();
    if arabic > latin {
        TtsLanguage::Arabic
    } else {
        TtsLanguage::English
    }
}

/// Groups consecutive lines sharing the same detected language (matching AI_TITANS_BOT.py).
pub fn split_by_language(text: &str) -> Vec<(TtsLanguage, String)> {
    let mut groups: Vec<(TtsLanguage, String)> = Vec::new();
    for line in text.lines() {
        if !line.chars().any(|c| c.is_alphanumeric()) {
            continue;
        }
        let lang = detect_language(line);
        if let Some((last_lang, last_buf)) = groups.last_mut() {
            if *last_lang == lang {
                last_buf.push_str(". ");
                last_buf.push_str(line.trim());
                continue;
            }
        }
        groups.push((lang, line.trim().to_string()));
    }
    groups
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtsAudio {
    Mp3Bytes(Vec<u8>),
    /// Handled directly by an OS native speech engine (e.g., WinRT/SAPI, speech-dispatcher, AVSpeech).
    NativeHandled,
}

#[derive(Debug, Clone)]
pub struct TtsError {
    pub message: String,
}

impl fmt::Display for TtsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TTS error: {}", self.message)
    }
}

impl std::error::Error for TtsError {}

pub trait TtsProvider: Send + Sync {
    fn name(&self) -> &'static str;
    fn synthesize(&self, text: &str) -> Result<TtsAudio, TtsError>;
}

#[derive(Debug, Default)]
pub struct EdgeTtsProvider;

impl TtsProvider for EdgeTtsProvider {
    fn name(&self) -> &'static str {
        "msedge-tts"
    }

    fn synthesize(&self, text: &str) -> Result<TtsAudio, TtsError> {
        let groups = split_by_language(text);
        if groups.is_empty() {
            return Err(TtsError {
                message: "no speakable text".into(),
            });
        }
        let mut combined_mp3 = Vec::new();
        for (lang, part) in groups {
            let mut client = msedge_tts::tts::client::connect().map_err(|e| TtsError {
                message: format!("Edge TTS connect failed: {e}"),
            })?;
            let config = msedge_tts::tts::SpeechConfig {
                voice_name: lang.default_edge_voice().to_string(),
                audio_format: "audio-24khz-48kbitrate-mono-mp3".to_string(),
                pitch: 0,
                rate: 0,
                volume: 0,
            };
            let audio = client.synthesize(&part, &config).map_err(|e| TtsError {
                message: format!("Edge TTS synthesize failed: {e}"),
            })?;
            combined_mp3.extend_from_slice(&audio.audio_bytes);
        }
        if combined_mp3.is_empty() {
            return Err(TtsError {
                message: "Edge TTS returned empty audio".into(),
            });
        }
        Ok(TtsAudio::Mp3Bytes(combined_mp3))
    }
}

#[derive(Debug, Default)]
pub struct OfflineTtsProvider;

impl TtsProvider for OfflineTtsProvider {
    fn name(&self) -> &'static str {
        "offline-tts"
    }

    fn synthesize(&self, text: &str) -> Result<TtsAudio, TtsError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(TtsError {
                message: "empty text".into(),
            });
        }

        #[cfg(any(not(target_os = "linux"), feature = "linux-speechd"))]
        {
            let mut engine = tts::Tts::default().map_err(|e| TtsError {
                message: format!("offline tts init failed: {e}"),
            })?;
            engine.speak(trimmed, true).map_err(|e| TtsError {
                message: format!("offline tts speak failed: {e}"),
            })?;
            return Ok(TtsAudio::NativeHandled);
        }

        #[cfg(all(target_os = "linux", not(feature = "linux-speechd")))]
        {
            for bin in ["spd-say", "espeak-ng", "espeak"] {
                if let Ok(mut child) = std::process::Command::new(bin).arg(trimmed).spawn() {
                    let _ = child.wait();
                    return Ok(TtsAudio::NativeHandled);
                }
            }
            Err(TtsError {
                message: "no offline Linux speech engine found (spd-say / espeak-ng / espeak)".into(),
            })
        }
    }
}

pub struct FallbackTts {
    primary: Arc<dyn TtsProvider>,
    fallback: Arc<dyn TtsProvider>,
}

impl Default for FallbackTts {
    fn default() -> Self {
        Self::new(
            Arc::new(EdgeTtsProvider),
            Arc::new(OfflineTtsProvider),
        )
    }
}

impl FallbackTts {
    pub fn new(primary: Arc<dyn TtsProvider>, fallback: Arc<dyn TtsProvider>) -> Self {
        Self { primary, fallback }
    }
}

impl TtsProvider for FallbackTts {
    fn name(&self) -> &'static str {
        "fallback-tts"
    }

    fn synthesize(&self, text: &str) -> Result<TtsAudio, TtsError> {
        match self.primary.synthesize(text) {
            Ok(audio) => Ok(audio),
            Err(primary_err) => {
                eprintln!(
                    "Primary TTS ({}) unavailable: {}; trying fallback ({})",
                    self.primary.name(),
                    primary_err,
                    self.fallback.name()
                );
                self.fallback.synthesize(text)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FailingProvider;
    impl TtsProvider for FailingProvider {
        fn name(&self) -> &'static str {
            "failing"
        }
        fn synthesize(&self, _text: &str) -> Result<TtsAudio, TtsError> {
            Err(TtsError {
                message: "network down".into(),
            })
        }
    }

    struct MockOfflineProvider;
    impl TtsProvider for MockOfflineProvider {
        fn name(&self) -> &'static str {
            "mock-offline"
        }
        fn synthesize(&self, _text: &str) -> Result<TtsAudio, TtsError> {
            Ok(TtsAudio::NativeHandled)
        }
    }

    #[test]
    fn test_detect_language_and_split() {
        assert_eq!(detect_language("أهلاً يا صاحبي"), TtsLanguage::Arabic);
        assert_eq!(detect_language("Hello my friend"), TtsLanguage::English);
        assert_eq!(
            detect_language("إيدك فوق يا صاحبي! Focus"),
            TtsLanguage::Arabic
        );

        let groups = split_by_language("Cairo\n24°C\nأهلاً بك\nيا صديقي\n...");
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].0, TtsLanguage::English);
        assert_eq!(groups[0].1, "Cairo. 24°C");
        assert_eq!(groups[1].0, TtsLanguage::Arabic);
        assert_eq!(groups[1].1, "أهلاً بك. يا صديقي");
    }

    #[test]
    fn test_fallback_tts_uses_offline_when_primary_fails() {
        let tts = FallbackTts::new(Arc::new(FailingProvider), Arc::new(MockOfflineProvider));
        let res = tts.synthesize("Hello").expect("fallback succeeds");
        assert_eq!(res, TtsAudio::NativeHandled);
    }
}
