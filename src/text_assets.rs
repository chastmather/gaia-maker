use super::*;

use bevy::asset::LoadedFolder;
use bevy_fluent::{BundleAsset, FluentPlugin, exts::fluent::BundleExt};
use fluent::{FluentArgs, FluentValue};
use std::sync::{LazyLock, RwLock};
use unic_langid::LanguageIdentifier;

#[derive(Clone, Copy, Debug)]
pub struct TextAssetsPlugin;

impl Plugin for TextAssetsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(FluentPlugin).add_systems(
            PreUpdate,
            sync_text_language.run_if(resource_exists::<Translations>),
        );
    }
}

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize, Resource)]
pub(super) struct TextConfig {
    pub lang: Lang,
}

impl Default for TextConfig {
    fn default() -> Self {
        Self {
            lang: Lang::English,
        }
    }
}

#[derive(
    Default,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Hash,
    Debug,
    Serialize,
    Deserialize,
    EnumIter,
    AsRefStr,
    derive_more::Display
)]
pub enum Lang {
    #[default]
    #[strum(serialize = "en")]
    #[display("English")]
    English,
    #[strum(serialize = "ja")]
    #[display("日本語")]
    Japanese,
}

impl Lang {
    fn from_locale(locale: &LanguageIdentifier) -> Option<Self> {
        match locale.to_string().as_str() {
            "en" => Some(Self::English),
            "ja" => Some(Self::Japanese),
            _ => None,
        }
    }
}

macro_rules! t {
    ($s:expr) => {
        $crate::text_assets::get_text(&$s, bevy::platform::collections::HashMap::default())
    };
    ($s:expr; $($name:ident = $value:expr),*) => {{
        let mut map = bevy::platform::collections::HashMap::default();

        $(
            map.insert(stringify!($name).into(), $value.to_string());
        )*

        $crate::text_assets::get_text(&$s, map)
    }};
    ($prefix:expr, $s:expr) => {{
        let s: &str = $s.as_ref();
        let s = compact_str::format_compact!("{}/{}", $prefix, s);
        $crate::text_assets::get_text(&s, bevy::platform::collections::HashMap::default())
    }};
    ($prefix:expr, $s:expr; $($name:ident = $value:expr),*) => {{
        let s: &str = $s.as_ref();
        let s = compact_str::format_compact!("{}/{}", $prefix, s);
        let mut map = bevy::platform::collections::HashMap::default();

        $(
            map.insert(stringify!($name).into(), $value.to_string());
        )*

        $crate::text_assets::get_text(&s, map)
    }};
}

#[derive(Clone, Default, Resource)]
pub struct Translations(HashMap<Lang, BundleAsset>);

impl Translations {
    pub fn text(&self, lang: Lang, key: &str) -> Option<String> {
        format_bundle(self.0.get(&lang)?, key, HashMap::default())
    }
}

#[derive(Debug, Resource)]
pub struct TranslationTexts {
    pub(crate) locales: Handle<LoadedFolder>,
}

static CURRENT_BUNDLE: LazyLock<RwLock<Option<BundleAsset>>> = LazyLock::new(|| RwLock::new(None));

pub fn set_text_global(
    mut commands: Commands,
    translation_texts: Res<TranslationTexts>,
    folders: Res<Assets<LoadedFolder>>,
    bundles: Res<Assets<BundleAsset>>,
    text_config: Res<TextConfig>,
) -> Result {
    let folder = folders
        .get(&translation_texts.locales)
        .ok_or_else(|| BevyError::warning("locales folder is not loaded"))?;

    let mut translations = HashMap::default();
    for handle in &folder.handles {
        let Ok(handle) = handle.clone().try_typed::<BundleAsset>() else {
            continue;
        };
        let Some(bundle) = bundles.get(&handle) else {
            return Err(BevyError::warning("failed to get fluent bundle"));
        };
        let Some(lang) = Lang::from_locale(bundle.locale()) else {
            continue;
        };
        translations.insert(lang, bundle.clone());
    }

    *CURRENT_BUNDLE.write().unwrap() = translations.get(&text_config.lang).cloned();

    commands.insert_resource(Translations(translations));
    commands.insert_resource(RandomNameListMap::default());
    Ok(())
}

fn sync_text_language(text_config: Res<TextConfig>, If(translations): If<Res<Translations>>) {
    if !text_config.is_changed() {
        return;
    }
    *CURRENT_BUNDLE.write().unwrap() = translations.0.get(&text_config.lang).cloned();
}

fn format_bundle(bundle: &BundleAsset, key: &str, map: HashMap<String, String>) -> Option<String> {
    let key = key.replace('/', "-");
    let message = bundle.get_message(&key)?;
    let pattern = message.value()?;

    let mut args = FluentArgs::new();
    let has_args = !map.is_empty();
    for (name, value) in &map {
        args.set(name.as_str(), FluentValue::from(value.as_str()));
    }

    let mut errors = Vec::new();
    let formatted = bundle.format_pattern(pattern, has_args.then_some(&args), &mut errors);
    for error in errors {
        log::warn!("fluent formatting error for {key}: {error}");
    }

    let mut formatted = formatted.into_owned();
    formatted.retain(|c| c != '\u{2068}' && c != '\u{2069}');
    Some(formatted)
}

pub fn get_text<S: AsRef<str>>(s: S, map: HashMap<String, String>) -> String {
    let s = s.as_ref();
    let bundle = CURRENT_BUNDLE.read().unwrap();
    bundle
        .as_ref()
        .and_then(|bundle| format_bundle(bundle, s, map))
        .unwrap_or_else(|| s.into())
}

#[derive(Clone, Debug, Default)]
pub struct RandomNameList(pub Vec<String>);

#[derive(Clone, Debug, Default, Resource)]
pub struct RandomNameListMap(pub HashMap<Lang, RandomNameList>);
