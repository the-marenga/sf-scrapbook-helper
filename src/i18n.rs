use std::sync::LazyLock;

use i18n_embed::LanguageLoader;
use i18n_embed::fluent::{FluentLanguageLoader, fluent_language_loader};
use rust_embed::RustEmbed;
use unic_langid::LanguageIdentifier;

/// Embedded Fluent catalogs, one directory per language.
#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

/// Languages shipped with the app, as `(code, native name)`.
pub const SUPPORTED_LANGUAGES: [(&str, &str); 8] = [
    ("en", "English"),
    ("de", "Deutsch"),
    ("cs", "Čeština"),
    ("fr", "Français"),
    ("it", "Italiano"),
    ("es", "Español"),
    ("pl", "Polski"),
    ("hu", "Magyar"),
];

pub const DEFAULT_LANGUAGE: &str = "en";

/// Global loader used by the `t!` macro. Preloaded with the fallback
/// language so translations work even before [`init`] is called.
pub static LOADER: LazyLock<FluentLanguageLoader> = LazyLock::new(|| {
    let loader: FluentLanguageLoader = fluent_language_loader!();
    let fallback = loader.fallback_language().clone();
    if let Err(err) = loader.load_languages(&Localizations, &[fallback]) {
        log::error!("Failed to load fallback localization: {err}");
    }
    loader.set_use_isolating(false);
    loader
});

/// Select the UI language from a configured code or the system locale.
pub fn init(configured: Option<&str>) {
    let code = configured
        .filter(|code| is_supported(code))
        .map(str::to_string)
        .or_else(system_language)
        .unwrap_or_else(|| DEFAULT_LANGUAGE.to_string());
    set_language(&code);
}

/// Switch the UI language at runtime.
pub fn set_language(code: &str) {
    if !is_supported(code) {
        return;
    }
    let Ok(langid) = code.parse::<LanguageIdentifier>() else {
        log::warn!("Invalid language identifier: {code}");
        return;
    };
    match LOADER.load_languages(&Localizations, &[langid]) {
        Ok(()) => LOADER.set_use_isolating(false),
        Err(err) => {
            log::error!("Failed to load language {code}: {err}");
        }
    }
}

pub fn is_supported(code: &str) -> bool {
    SUPPORTED_LANGUAGES.iter().any(|(c, _)| *c == code)
}

pub fn system_language() -> Option<String> {
    let locale = sys_locale::get_locale()?;
    let lang = locale.split(['-', '_']).next()?.to_ascii_lowercase();
    is_supported(&lang).then_some(lang)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loader_for(code: &str) -> FluentLanguageLoader {
        let loader: FluentLanguageLoader = fluent_language_loader!();
        let langid: LanguageIdentifier = code.parse().unwrap();
        loader
            .load_languages(&Localizations, &[langid])
            .unwrap_or_else(|err| panic!("loading {code} failed: {err}"));
        loader.set_use_isolating(false);
        loader
    }

    #[test]
    fn every_language_loads_and_translates() {
        let expected = [
            ("en", "Done"),
            ("de", "Erledigt"),
            ("cs", "Hotovo"),
            ("fr", "Terminé"),
            ("it", "Fatto"),
            ("es", "Hecho"),
            ("pl", "Gotowe"),
            ("hu", "Kész"),
        ];
        for (code, done) in expected {
            let loader = loader_for(code);
            assert_eq!(loader.get("common-done"), done, "locale {code}");
            assert!(
                !loader
                    .get("scrapbook-stat-mushrooms")
                    .contains("No localization")
            );
        }
    }

    #[test]
    fn plural_categories_follow_each_language() {
        fn render(code: &str, id: &str, count: usize) -> String {
            let loader = loader_for(code);
            let mut args = std::collections::HashMap::new();
            args.insert("count", count);
            loader.get_args(id, args)
        }

        assert_eq!(
            render("en", "overview-selected-accounts", 1),
            "1 selected account"
        );
        assert_eq!(
            render("en", "overview-selected-accounts", 3),
            "3 selected accounts"
        );
        assert_eq!(
            render("de", "overview-selected-accounts", 1),
            "1 ausgewählter Account"
        );
        assert_eq!(
            render("de", "overview-selected-accounts", 3),
            "3 ausgewählte Accounts"
        );
        assert_eq!(
            render("cs", "overview-selected-accounts", 1),
            "1 vybraný účet"
        );
        assert_eq!(
            render("cs", "overview-selected-accounts", 3),
            "3 vybrané účty"
        );
        assert_eq!(
            render("cs", "overview-selected-accounts", 5),
            "5 vybraných účtů"
        );
        assert_eq!(
            render("fr", "overview-selected-accounts", 0),
            "0 compte sélectionné"
        );
        assert_eq!(
            render("fr", "overview-selected-accounts", 2),
            "2 comptes sélectionnés"
        );
        assert_eq!(
            render("it", "overview-selected-accounts", 1),
            "1 account selezionato"
        );
        assert_eq!(
            render("it", "overview-selected-accounts", 2),
            "2 account selezionati"
        );
        assert_eq!(
            render("es", "overview-selected-accounts", 1),
            "1 cuenta seleccionada"
        );
        assert_eq!(
            render("es", "overview-selected-accounts", 3),
            "3 cuentas seleccionadas"
        );
        assert_eq!(
            render("pl", "overview-selected-accounts", 1),
            "1 wybrane konto"
        );
        assert_eq!(
            render("pl", "overview-selected-accounts", 3),
            "3 wybrane konta"
        );
        assert_eq!(
            render("pl", "overview-selected-accounts", 5),
            "5 wybranych kont"
        );
        assert_eq!(
            render("hu", "overview-selected-accounts", 1),
            "1 kijelölt fiók"
        );
        assert_eq!(
            render("hu", "overview-selected-accounts", 5),
            "5 kijelölt fiók"
        );
    }

    #[test]
    fn catalogs_have_matching_keys() {
        fn keys(source: &str) -> Vec<String> {
            source
                .lines()
                .filter(|line| {
                    !line.starts_with([' ', '\t', '#', '\n'])
                        && !line.trim().is_empty()
                })
                .filter_map(|line| line.split('=').next())
                .map(|id| id.trim().to_string())
                .filter(|id| {
                    !id.is_empty()
                        && id
                            .chars()
                            .all(|c| c.is_ascii_lowercase() || c == '-')
                })
                .collect()
        }

        let base = keys(include_str!("../i18n/en/sf_scrapbook_helper.ftl"));
        assert!(!base.is_empty());
        for (code, _) in SUPPORTED_LANGUAGES {
            let path = format!("../i18n/{code}/sf_scrapbook_helper.ftl");
            let source = match code {
                "en" => include_str!("../i18n/en/sf_scrapbook_helper.ftl"),
                "de" => include_str!("../i18n/de/sf_scrapbook_helper.ftl"),
                "cs" => include_str!("../i18n/cs/sf_scrapbook_helper.ftl"),
                "fr" => include_str!("../i18n/fr/sf_scrapbook_helper.ftl"),
                "it" => include_str!("../i18n/it/sf_scrapbook_helper.ftl"),
                "es" => include_str!("../i18n/es/sf_scrapbook_helper.ftl"),
                "pl" => include_str!("../i18n/pl/sf_scrapbook_helper.ftl"),
                "hu" => include_str!("../i18n/hu/sf_scrapbook_helper.ftl"),
                other => panic!("no static include for {other}: {path}"),
            };
            let other_keys = keys(source);
            for key in &base {
                assert!(
                    other_keys.contains(key),
                    "{code} is missing key {key}"
                );
            }
            for key in &other_keys {
                assert!(base.contains(key), "{code} has extra key {key}");
            }
        }
    }
}
