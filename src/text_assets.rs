use super::*;

use anyhow::bail;
use bevy::asset::{AssetLoader, LoadContext, io::Reader};
use regex::{Captures, Regex};
use std::sync::{LazyLock, RwLock};

#[derive(Clone, Copy, Debug)]
pub struct TextAssetsPlugin;

impl Plugin for TextAssetsPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<TranslationText>()
            .register_asset_loader(TextLoader)
            .add_systems(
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
    AsRefStr
)]
pub enum Lang {
    #[default]
    #[strum(serialize = "en")]
    English,
    #[strum(serialize = "ja")]
    Japanese,
}

impl Lang {
    pub fn name(&self) -> &'static str {
        match self {
            Lang::English => "English",
            Lang::Japanese => "日本語",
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

static CURRENT_TRANSLATION: LazyLock<RwLock<TranslationText>> =
    LazyLock::new(|| RwLock::new(TranslationText::default()));

#[derive(Clone, Debug, Default, Asset, TypePath)]
pub struct TranslationText {
    text: HashMap<String, String>,
    random_names: Vec<String>,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct Translations(HashMap<Lang, TranslationText>);

impl Translations {
    pub fn text(&self, lang: Lang, key: &str) -> Option<&str> {
        self.0.get(&lang)?.text.get(key).map(String::as_str)
    }
}

#[derive(Debug, Resource)]
pub struct TranslationTexts {
    pub(crate) en: Vec<UntypedHandle>,
    pub(crate) ja: Vec<UntypedHandle>,
}

pub fn set_text_global(
    mut commands: Commands,
    translation_texts: Res<TranslationTexts>,
    assets: Res<Assets<TranslationText>>,
    text_config: Res<TextConfig>,
) {
    let mut translations = HashMap::default();
    let mut random_name_list_map = HashMap::default();

    let langs = &[
        (Lang::English, &translation_texts.en),
        (Lang::Japanese, &translation_texts.ja),
    ];

    for (lang, handles) in langs {
        let mut text = TranslationText::default();
        for handle in handles.iter() {
            if let Ok(handle) = handle.clone().try_typed::<TranslationText>() {
                let loaded = assets.get(&handle).unwrap();
                text.text
                    .extend(loaded.text.iter().map(|(k, v)| (k.clone(), v.clone())));
                text.random_names.extend(loaded.random_names.iter().cloned());
            }
        }
        random_name_list_map.insert(*lang, RandomNameList(text.random_names.clone()));
        translations.insert(*lang, text);
    }

    *CURRENT_TRANSLATION.write().unwrap() =
        translations.get(&text_config.lang).cloned().unwrap_or_default();

    commands.insert_resource(Translations(translations));
    commands.insert_resource(RandomNameListMap(random_name_list_map));
}

fn sync_text_language(text_config: Res<TextConfig>, If(translations): If<Res<Translations>>) {
    if !text_config.is_changed() {
        return;
    }
    if let Some(text) = translations.0.get(&text_config.lang) {
        *CURRENT_TRANSLATION.write().unwrap() = text.clone();
    }
}

pub fn get_text<S: AsRef<str>>(s: S, map: HashMap<String, String>) -> String {
    let s = s.as_ref();
    if let Some(text) = CURRENT_TRANSLATION.read().unwrap().text.get(s) {
        if map.is_empty() {
            return text.into();
        } else {
            return replace(text, map);
        }
    }
    s.into()
}

pub fn replace(s: &str, map: HashMap<String, String>) -> String {
    static RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"\{\$([a-zA-Z][a-zA-Z0-9_-]*)\}").unwrap());

    RE.replace_all(s, |caps: &Captures| {
        let name = caps.get(1).unwrap().as_str();
        map.get(name)
            .map(|s| s.as_str())
            .unwrap_or_else(|| "{}")
            .to_owned()
    })
    .into_owned()
}

#[derive(TypePath)]
struct TextLoader;

impl AssetLoader for TextLoader {
    type Asset = TranslationText;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;

        let mut dest_map = HashMap::default();
        let mut map: toml::Table = toml::from_str(std::str::from_utf8(&bytes)?)?;
        let random_names = match map.remove("random-names") {
            Some(value) => parse_random_names(value)?,
            None => Vec::new(),
        };
        process_map(&map, &mut dest_map, &mut Vec::new())?;

        Ok(TranslationText {
            text: dest_map,
            random_names,
        })
    }

    fn extensions(&self) -> &[&str] {
        &["toml"]
    }
}

fn parse_random_names(value: toml::Value) -> anyhow::Result<Vec<String>> {
    match value {
        toml::Value::Array(values) => values
            .into_iter()
            .map(|value| match value {
                toml::Value::String(name) => Ok(name),
                value => bail!("cannot use \"{}\" for random name", value),
            })
            .collect(),
        value => bail!("cannot use \"{}\" for random-names", value),
    }
}

fn process_map(
    map: &toml::Table,
    dest_map: &mut HashMap<String, String>,
    stack: &mut Vec<String>,
) -> anyhow::Result<()> {
    for (k, v) in map {
        match v {
            toml::Value::String(s) => {
                let mut a = stack.iter().fold(String::new(), |mut a, b| {
                    if !a.is_empty() {
                        a.push('/');
                    }
                    a.push_str(b);
                    a
                });
                if !a.is_empty() {
                    a.push('/');
                }
                a.push_str(k);
                dest_map.insert(a, s.clone());
            }
            toml::Value::Table(map) => {
                stack.push(k.clone());
                process_map(map, dest_map, stack)?;
                stack.pop();
            }
            value => bail!("cannot use \"{}\" for text", value),
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Default)]
pub struct RandomNameList(pub Vec<String>);

#[derive(Clone, Debug, Default, Resource)]
pub struct RandomNameListMap(pub HashMap<Lang, RandomNameList>);
