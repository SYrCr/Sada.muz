//! Всё, чем десктоп отличается от телефона, — в одном месте.
//!
//! `cfg(desktop)` / `cfg(mobile)` выставляет `tauri_build::build()` в build.rs.

use std::path::PathBuf;
use std::sync::OnceLock;

/// Как получать треки YouTube и SoundCloud (через yt-dlp + ffmpeg).
///
/// На телефоне запускать внешние .exe нельзя, поэтому сейчас там выбран
/// вариант (а) — провайдеры отключены. Чтобы поменять решение, достаточно
/// изменить [`YTDLP_BACKEND`] (и, для варианта (б), добавить сюда `Remote`
/// с адресом сервера и реализовать его в providers/youtube.rs и soundcloud.rs).
// На каждой платформе используется только один вариант.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YtdlpBackend {
    /// yt-dlp и ffmpeg запускаются локально (sidecar рядом с .exe, PATH, C:\bin).
    Local,
    /// YouTube и SoundCloud недоступны: скрыты в интерфейсе, команды отвечают ошибкой.
    Disabled,
}

#[cfg(desktop)]
pub const YTDLP_BACKEND: YtdlpBackend = YtdlpBackend::Local;

/// Вариант (а): на телефоне YouTube и SoundCloud выключены.
#[cfg(mobile)]
pub const YTDLP_BACKEND: YtdlpBackend = YtdlpBackend::Disabled;

pub const IS_MOBILE: bool = cfg!(mobile);

/// Предел кэша скачанных треков: на телефоне место дороже.
pub const CACHE_LIMIT_BYTES: u64 = if IS_MOBILE {
    512 * 1024 * 1024
} else {
    2 * 1024 * 1024 * 1024
};

pub fn ytdlp_available() -> bool {
    YTDLP_BACKEND != YtdlpBackend::Disabled
}

/// Ошибка для команд YouTube/SoundCloud, когда yt-dlp недоступен.
pub fn ensure_ytdlp() -> Result<(), String> {
    if ytdlp_available() {
        Ok(())
    } else {
        Err("YouTube и SoundCloud недоступны в мобильной версии".to_string())
    }
}

static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

/// Запоминает каталог данных приложения. Вызывается один раз в `setup`,
/// до загрузки настроек.
///
/// На десктопе путь остаётся прежним (`%APPDATA%\sadamuz`), чтобы не потерять
/// уже сохранённые настройки и плейлисты. На телефоне `dirs::config_dir()`
/// не работает, поэтому берём песочницу приложения из Tauri.
pub fn init_data_dir(app: &tauri::App) {
    #[cfg(mobile)]
    let dir = {
        use tauri::Manager;
        app.path()
            .app_data_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
    };

    #[cfg(desktop)]
    let dir = {
        let _ = app;
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("sadamuz")
    };

    let _ = DATA_DIR.set(dir);
}

/// Каталог настроек и плейлистов.
pub fn data_dir() -> PathBuf {
    DATA_DIR.get().cloned().unwrap_or_else(|| {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("sadamuz")
    })
}

/// Медиатека по умолчанию: «Музыка» на десктопе, папка внутри песочницы на телефоне.
pub fn default_media_dir() -> PathBuf {
    if IS_MOBILE {
        return data_dir().join("music");
    }
    dirs::audio_dir().unwrap_or_else(|| PathBuf::from("."))
}

#[derive(serde::Serialize)]
pub struct Providers {
    pub yandex: bool,
    pub audius: bool,
    pub soundcloud: bool,
    pub youtube: bool,
}

#[derive(serde::Serialize)]
pub struct PlatformInfo {
    /// "desktop" или "mobile".
    pub kind: &'static str,
    pub os: &'static str,
    pub providers: Providers,
    /// Можно ли вписать путь к папке вручную (на телефоне — нет, нужен системный диалог).
    pub manual_paths: bool,
    /// Шифруются ли токены в settings.json (пока только DPAPI на Windows).
    pub secure_tokens: bool,
}

pub fn info() -> PlatformInfo {
    PlatformInfo {
        kind: if IS_MOBILE { "mobile" } else { "desktop" },
        os: std::env::consts::OS,
        providers: Providers {
            yandex: true,
            audius: true,
            soundcloud: ytdlp_available(),
            youtube: ytdlp_available(),
        },
        manual_paths: !IS_MOBILE,
        secure_tokens: cfg!(windows),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_keeps_ytdlp_providers() {
        // Тесты гоняются на десктопе: там YouTube/SoundCloud должны оставаться.
        assert_eq!(YTDLP_BACKEND, YtdlpBackend::Local);
        assert!(ensure_ytdlp().is_ok());
        assert!(info().providers.youtube);
        assert_eq!(info().kind, "desktop");
    }
}
