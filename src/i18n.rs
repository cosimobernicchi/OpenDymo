//! UI language preference, independent of documents and format preferences.
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU8, Ordering},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    Italian,
    English,
}
impl Language {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim() {
            "it" => Ok(Self::Italian),
            "en" => Ok(Self::English),
            _ => Err("Lingua non valida / Invalid language (it, en)".into()),
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Self::Italian => "it",
            Self::English => "en",
        }
    }
}
static LANGUAGE: AtomicU8 = AtomicU8::new(0);
pub fn set(language: Language) {
    LANGUAGE.store(u8::from(language == Language::English), Ordering::Relaxed);
}
#[cfg(test)]
thread_local! { static TEST_LANGUAGE: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) }; }
#[cfg(test)]
pub fn with_language<T>(language: Language, run: impl FnOnce() -> T) -> T {
    struct Reset(Option<bool>);
    impl Drop for Reset {
        fn drop(&mut self) {
            TEST_LANGUAGE.with(|v| v.set(self.0));
        }
    }
    let _reset = Reset(TEST_LANGUAGE.with(|v| v.replace(Some(language == Language::English))));
    run()
}
pub fn is_english() -> bool {
    #[cfg(test)]
    if let Some(value) = TEST_LANGUAGE.with(|v| v.get()) {
        return value;
    }
    LANGUAGE.load(Ordering::Relaxed) == 1
}
pub fn text(key: &str) -> &str {
    if is_english() {
        crate::translations::english(key)
    } else {
        key
    }
}
pub fn directory() -> Result<PathBuf, String> {
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".config")))
        .ok_or("Configuration directory unavailable / Directory configurazione non disponibile")?;
    Ok(root.join("opendymo"))
}
pub fn load(directory: &Path) -> Result<(Language, bool), String> {
    let language = match std::fs::read_to_string(directory.join("language")) {
        Ok(value) => Language::parse(&value)?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Language::Italian,
        Err(e) => return Err(format!("Language / Lingua: {e}")),
    };
    Ok((language, directory.join("language-confirmed").is_file()))
}
pub fn save(directory: &Path, language: Language) -> Result<(), String> {
    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    crate::document::atomic_write(
        &directory.join("language"),
        format!("{}\n", language.code()).as_bytes(),
    )?;
    crate::document::atomic_write(&directory.join("language-confirmed"), b"1\n")
}

/// Both format strings are literals, so Rust verifies placeholders in both languages.
#[macro_export]
macro_rules! localized_format {
    ($it:literal, $en:literal $($args:tt)*) => {
        if $crate::i18n::is_english() { format!($en $($args)*) } else { format!($it $($args)*) }
    };
}

#[macro_export]
macro_rules! localized_println {
    ($it:literal, $en:literal $($args:tt)*) => { println!("{}", $crate::localized_format!($it, $en $($args)*)) };
}
#[macro_export]
macro_rules! localized_eprintln {
    ($it:literal, $en:literal $($args:tt)*) => { eprintln!("{}", $crate::localized_format!($it, $en $($args)*)) };
}
