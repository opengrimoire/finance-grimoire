//! Data of the user: settings and choices. It is never in the same database as the company data, because it
//! cannot be downloaded again.

use std::path::Path;

use fg_core::market::{Price, PriceOrigin, Quote};
use jiff::civil::Date;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::migrate::{MigrateError, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use thiserror::Error;

/// Every change of the shape of this database, in order. A published file never changes.
static MIGRATIONS: Migrator = sqlx::migrate!("migrations/user");

/// Why the data of the user cannot be read or written.
#[derive(Debug, Error)]
pub enum UserDataError {
    /// The folder of the database cannot be created.
    #[error("the folder of the user data cannot be created: {0}")]
    Folder(#[from] std::io::Error),
    /// The database refused a request.
    #[error("the user data cannot be used: {0}")]
    Database(#[from] sqlx::Error),
    /// The database is damaged, or a newer version of the app wrote it.
    #[error("the user data has a shape that this version does not know: {0}")]
    Shape(#[from] MigrateError),
}

/// Colors of the interface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// The theme of the operating system.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Language of the interface.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    /// English.
    En,
    /// Spanish.
    Es,
}

/// Size of the main window, without the pixel density of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowSize {
    /// Width of the content.
    pub width: u32,
    /// Height of the content.
    pub height: u32,
    /// The window fills the screen. The size is then the one that it goes back to.
    pub maximized: bool,
}

/// One choice of the user, as it is stored and as the interface sends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "name", content = "value", rename_all = "snake_case")]
pub enum Setting {
    /// Colors of the interface.
    Theme(Theme),
    /// Language of the interface.
    Language(Language),
    /// Part of the width that the source panel takes, in percent.
    PanelShare(u8),
    /// Whether the tables have their chart above them.
    ChartBand(bool),
    /// Size of the main window.
    Window(WindowSize),
}

/// All choices of the user. A choice that was never made has no value, or its default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Settings {
    /// Colors of the interface.
    pub theme: Theme,
    /// Language of the interface. Without one, the app follows the system.
    pub language: Option<Language>,
    /// Part of the width that the source panel takes, in percent.
    pub panel_share: Option<u8>,
    /// Whether the tables have their chart above them.
    pub chart_band: Option<bool>,
    /// Size of the main window.
    pub window: Option<WindowSize>,
}

impl Settings {
    fn apply(&mut self, setting: Setting) {
        match setting {
            Setting::Theme(theme) => self.theme = theme,
            Setting::Language(language) => self.language = Some(language),
            Setting::PanelShare(share) => self.panel_share = Some(share),
            Setting::ChartBand(is_open) => self.chart_band = Some(is_open),
            Setting::Window(size) => self.window = Some(size),
        }
    }
}

/// The database with the data of the user.
#[derive(Clone, Debug)]
pub struct UserData {
    pool: SqlitePool,
    kept: bool,
}

impl UserData {
    /// Opens the database, and creates or updates it when needed.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be opened, is damaged, or belongs to a newer version of the app.
    pub async fn open(path: &Path) -> Result<Self, UserDataError> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(true)
            .journal_mode(SqliteJournalMode::Wal);
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(options)
            .await?;
        MIGRATIONS.run(&pool).await?;
        Ok(Self { pool, kept: true })
    }

    /// Opens a database in memory. The app still works with it when the real one cannot be opened, but
    /// forgets everything at the end.
    ///
    /// # Errors
    ///
    /// Fails only if there is no memory.
    pub async fn temporary() -> Result<Self, UserDataError> {
        // Each connection would have its own database, so there is only one, and it never closes.
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .idle_timeout(None)
            .max_lifetime(None)
            .connect_with(SqliteConnectOptions::new().in_memory(true))
            .await?;
        MIGRATIONS.run(&pool).await?;
        Ok(Self { pool, kept: false })
    }

    /// Tells whether the data still exists after the app closes.
    #[must_use]
    pub fn is_kept(&self) -> bool {
        self.kept
    }

    /// Reads all settings. A setting that this version does not understand is left out.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn settings(&self) -> Result<Settings, UserDataError> {
        let rows: Vec<(String, String)> = sqlx::query_as("SELECT name, value FROM settings")
            .fetch_all(&self.pool)
            .await?;
        let mut settings = Settings::default();
        for (name, value) in rows {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&value) else {
                continue;
            };
            let stored = serde_json::json!({ "name": name, "value": value });
            if let Ok(setting) = serde_json::from_value(stored) {
                settings.apply(setting);
            }
        }
        Ok(settings)
    }

    /// Stores one setting.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save(&self, setting: Setting) -> Result<(), UserDataError> {
        let (name, value) = match setting {
            Setting::Theme(theme) => ("theme", serde_json::json!(theme)),
            Setting::Language(language) => ("language", serde_json::json!(language)),
            Setting::PanelShare(share) => ("panel_share", serde_json::json!(share)),
            Setting::ChartBand(is_open) => ("chart_band", serde_json::json!(is_open)),
            Setting::Window(size) => ("window", serde_json::json!(size)),
        };
        sqlx::query(
            "INSERT INTO settings (name, value) VALUES (?1, ?2) \
             ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        )
        .bind(name)
        .bind(value.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Names the companies that the user opened, with the last one first.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn recent_companies(&self) -> Result<Vec<String>, UserDataError> {
        let companies = sqlx::query_scalar("SELECT id FROM recent_companies ORDER BY opened DESC")
            .fetch_all(&self.pool)
            .await?;
        Ok(companies)
    }

    /// Remembers that the user opened a company now.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn company_opened(&self, company: &str) -> Result<(), UserDataError> {
        // A counter, because the clock of a device can go back.
        sqlx::query(
            "INSERT INTO recent_companies (id, opened) \
             VALUES (?1, (SELECT COALESCE(MAX(opened), 0) + 1 FROM recent_companies)) \
             ON CONFLICT (id) DO UPDATE SET opened = excluded.opened",
        )
        .bind(company)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Returns the prices that the user typed for a company. Rows that this version does not understand do not
    /// count.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be read.
    pub async fn typed_quote(&self, company: &str) -> Result<Option<Quote>, UserDataError> {
        let rows: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT ticker, day, value, currency FROM typed_prices WHERE company = ?1 ORDER BY ticker",
        )
        .bind(company)
        .fetch_all(&self.pool)
        .await?;
        let read = |(ticker, day, value, currency): (String, String, String, String)| {
            Some(Price {
                ticker,
                day: day.parse::<Date>().ok()?,
                value: Decimal::from_str_exact(&value).ok()?,
                currency,
                origin: PriceOrigin::Typed,
            })
        };
        let prices: Option<Vec<Price>> = rows.into_iter().map(read).collect();
        if prices.is_none() {
            eprintln!("the typed prices of {company} have a shape that this version does not know");
        }
        Ok(prices.and_then(Quote::new))
    }

    /// Replaces the prices that the user typed for a company. Without a quote, they are gone.
    ///
    /// # Errors
    ///
    /// Fails if the database cannot be written.
    pub async fn save_quote(
        &self,
        company: &str,
        quote: Option<&Quote>,
    ) -> Result<(), UserDataError> {
        let mut transaction = self.pool.begin_with("BEGIN IMMEDIATE").await?;
        sqlx::query("DELETE FROM typed_prices WHERE company = ?1")
            .bind(company)
            .execute(&mut *transaction)
            .await?;
        for price in quote.map(Quote::prices).unwrap_or_default() {
            sqlx::query(
                "INSERT INTO typed_prices (company, ticker, day, value, currency) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(company)
            .bind(&price.ticker)
            .bind(price.day.to_string())
            .bind(price.value.to_string())
            .bind(&price.currency)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Closes the database, so that everything is in one file.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use jiff::civil::date;

    use super::*;

    /// A new folder that disappears with the test.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let folder =
                std::env::temp_dir().join(format!("fg-user-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).expect("a folder");
            Self(folder)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            // A folder that stays does not change the result of a test.
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const SIZE: WindowSize = WindowSize {
        width: 1200,
        height: 700,
        maximized: true,
    };

    #[tokio::test]
    async fn settings_are_kept_after_the_app_closes() {
        let folder = Folder::new("kept");
        let path = folder.0.join("new/user.sqlite");
        let data = UserData::open(&path).await.expect("a new database");
        assert!(data.is_kept());
        assert_eq!(
            data.settings().await.expect("settings"),
            Settings::default()
        );
        for setting in [
            Setting::Theme(Theme::Light),
            Setting::Theme(Theme::Dark),
            Setting::Language(Language::Es),
            Setting::PanelShare(45),
            Setting::ChartBand(false),
            Setting::Window(SIZE),
        ] {
            data.save(setting).await.expect("saved");
        }
        data.close().await;

        let data = UserData::open(&path).await.expect("the same database");
        let expected = Settings {
            theme: Theme::Dark,
            language: Some(Language::Es),
            panel_share: Some(45),
            chart_band: Some(false),
            window: Some(SIZE),
        };
        assert_eq!(data.settings().await.expect("settings"), expected);
    }

    #[tokio::test]
    async fn the_last_opened_company_is_the_first() {
        let data = UserData::temporary().await.expect("a database");
        assert!(data.recent_companies().await.expect("none").is_empty());
        for company in ["aapl", "ko", "msft", "aapl", "aapl"] {
            data.company_opened(company).await.expect("remembered");
        }
        let recent = data.recent_companies().await.expect("companies");
        assert_eq!(recent, ["aapl", "msft", "ko"]);
    }

    #[tokio::test]
    async fn typed_prices_are_exact_and_belong_to_one_company() {
        let quote = |currency: &str, prices: &[(&str, &str)]| {
            let prices = prices.iter().map(|(ticker, value)| Price {
                ticker: (*ticker).to_owned(),
                day: date(2026, 12, 23),
                value: value.parse().expect("a number"),
                currency: currency.to_owned(),
                origin: PriceOrigin::Typed,
            });
            Quote::new(prices.collect()).expect("prices of one day")
        };
        let data = UserData::temporary().await.expect("a database");
        let two = quote("USD", &[("GOOG", "312.10000001"), ("GOOGL", "311.5")]);
        // A price keeps its currency.
        let one = quote("MXN", &[("GOOG", "313")]);
        for (company, quote) in [("googl", &two), ("aapl", &one)] {
            data.save_quote(company, Some(quote)).await.expect("saved");
        }
        let typed = async |company| data.typed_quote(company).await.expect("no error");
        assert_eq!(typed("googl").await.as_ref(), Some(&two));
        // New prices replace all old ones, also the one of a share that is not typed again.
        data.save_quote("googl", Some(&one)).await.expect("saved");
        assert_eq!(typed("googl").await.as_ref(), Some(&one));
        data.save_quote("googl", None).await.expect("gone");
        assert_eq!(typed("googl").await, None);
        assert_eq!(typed("aapl").await.as_ref(), Some(&one));

        sqlx::query("UPDATE typed_prices SET day = 'soon'")
            .execute(&data.pool)
            .await
            .expect("a changed row");
        assert_eq!(typed("aapl").await, None);
    }

    #[tokio::test]
    async fn a_price_that_an_earlier_version_of_the_app_saved_is_in_dollars() {
        let folder = Folder::new("earlier-prices");
        let path = folder.0.join("user.sqlite");
        let data = UserData::open(&path).await.expect("a database");
        // The database as the version before the currency of typed prices left it.
        for step in [
            "ALTER TABLE typed_prices DROP COLUMN currency",
            "DELETE FROM _sqlx_migrations WHERE version = 4",
            "INSERT INTO typed_prices (company, ticker, day, value) VALUES ('aapl', 'AAPL', '2026-12-23', '250.5')",
        ] {
            sqlx::query(step)
                .execute(&data.pool)
                .await
                .expect("an earlier shape");
        }
        data.close().await;

        let data = UserData::open(&path)
            .await
            .expect("the database of an earlier version");
        let quote = data
            .typed_quote("aapl")
            .await
            .expect("no error")
            .expect("the earlier price");
        let found: Vec<_> = quote
            .prices()
            .iter()
            .map(|price| {
                (
                    price.ticker.as_str(),
                    price.value.to_string(),
                    price.currency.as_str(),
                )
            })
            .collect();
        assert_eq!(found, [("AAPL", "250.5".to_owned(), "USD")]);
        data.close().await;
    }
    #[tokio::test]
    async fn a_setting_of_another_version_does_not_hide_the_others() {
        let data = UserData::temporary().await.expect("a database");
        assert!(!data.is_kept());
        data.save(Setting::PanelShare(30)).await.expect("saved");
        for (name, value) in [("theme", "\"sepia\""), ("future", "{\"a\":1}")] {
            sqlx::query("INSERT INTO settings VALUES (?1, ?2)")
                .bind(name)
                .bind(value)
                .execute(&data.pool)
                .await
                .expect("a row");
        }
        let settings = data.settings().await.expect("settings");
        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.panel_share, Some(30));
    }

    #[tokio::test]
    async fn a_newer_or_damaged_database_is_refused_and_not_changed() {
        let folder = Folder::new("refused");
        let newer = folder.0.join("newer.sqlite");
        let data = UserData::open(&newer).await.expect("a database");
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) \
             VALUES (9999, 'future', TRUE, x'00', 0)",
        )
        .execute(&data.pool)
        .await
        .expect("a row");
        data.close().await;
        let error = UserData::open(&newer).await.expect_err("a newer shape");
        assert!(matches!(error, UserDataError::Shape(_)), "{error}");

        let damaged = folder.0.join("damaged.sqlite");
        std::fs::write(&damaged, "not a database, but long enough to look at").expect("a file");
        UserData::open(&damaged).await.expect_err("damaged");
        let content = std::fs::read(&damaged).expect("the file");
        assert_eq!(content, b"not a database, but long enough to look at");
    }

    #[tokio::test]
    async fn the_included_library_has_the_known_fixes_and_the_safe_options() {
        let data = UserData::temporary().await.expect("a database");
        let (version,): (String,) = sqlx::query_as("SELECT sqlite_version()")
            .fetch_one(&data.pool)
            .await
            .expect("a version");
        let parts: Vec<u32> = version
            .split('.')
            .filter_map(|part| part.parse().ok())
            .collect();
        assert!(parts >= vec![3, 54, 0], "{version}");
        let (trusted,): (i64,) = sqlx::query_as("PRAGMA trusted_schema")
            .fetch_one(&data.pool)
            .await
            .expect("an option");
        assert_eq!(trusted, 0, "the options of .cargo/config.toml are not used");
    }
}
