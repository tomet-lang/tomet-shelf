//! Configuration data types and cotomet parser for `shelf.ctmt`.

use anyhow::{Context, Result};
use repo_dirs::{ConfigLocator, RepoDirs};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub mod spec;
pub use spec::{blueprint_spec, render_blueprint};

pub mod lang {
    /// Returns true if the given language code represents English (e.g. "en", "en-US").
    pub fn is_english(lang: &str) -> bool {
        lang.trim().to_ascii_lowercase().starts_with("en")
    }
}
pub use lang::is_english;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct BookConfig {
    #[serde(default)]
    pub book: BookMeta,
    #[serde(default)]
    pub ui: UiConfig,
    #[serde(default)]
    pub build: BuildConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookMeta {
    #[serde(default = "default_title")]
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default = "default_lang")]
    pub lang: String,
    /// Where the built site goes, relative to the vault.
    #[serde(default = "default_dest")]
    pub dest: PathBuf,
}

fn default_title() -> String {
    "Tomet Book".to_string()
}
fn default_lang() -> String {
    "ja".to_string()
}
fn default_dest() -> PathBuf {
    PathBuf::from("dist")
}

impl Default for BookMeta {
    fn default() -> Self {
        Self {
            title: default_title(),
            description: None,
            lang: default_lang(),
            dest: default_dest(),
        }
    }
}

impl BookMeta {
    pub fn is_english(&self) -> bool {
        is_english(&self.lang)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    #[serde(default)]
    pub rail_title: Option<String>,
    #[serde(default = "default_view")]
    pub default_view: String,
    #[serde(default)]
    pub custom_css: Vec<String>,
    #[serde(default)]
    pub hero_chips: Vec<HeroChipConfig>,
    #[serde(default)]
    pub infobox: InfoboxConfig,
    /// Every piece of text the interface shows, keyed by name.
    ///
    /// Defaults are chosen based on `book.lang` (`"ja"` or `"en"`);
    /// `ui.strings` in `shelf.ctmt` overrides any subset of them, and
    /// anything left out keeps its default.
    #[serde(default)]
    pub strings: HashMap<String, String>,
    #[serde(default)]
    pub markers: MarkersConfig,
    #[serde(default)]
    pub links: LinksConfig,
}

impl UiConfig {
    /// Restore any string or label the user's config did not mention.
    pub fn fill_defaults(
        &mut self,
        default_strings: impl IntoIterator<Item = (String, String)>,
        default_labels: impl IntoIterator<Item = (String, String)>,
        default_chips: impl IntoIterator<Item = HeroChipConfig>,
    ) {
        for (key, value) in default_strings {
            self.strings.entry(key).or_insert(value);
        }
        for (key, value) in default_labels {
            self.infobox.labels.entry(key).or_insert(value);
        }
        if self.hero_chips.is_empty() {
            self.hero_chips.extend(default_chips);
        }
    }
}

fn default_view() -> String {
    "book".to_string()
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            rail_title: None,
            default_view: default_view(),
            custom_css: Vec::new(),
            hero_chips: Vec::new(),
            infobox: InfoboxConfig::default(),
            strings: HashMap::new(),
            markers: MarkersConfig::default(),
            links: LinksConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MarkersConfig {
    #[serde(default)]
    pub enable: bool,
    #[serde(default = "default_true")]
    pub strikethrough: bool,
    #[serde(default)]
    pub custom: HashMap<String, MarkerEntryConfig>,
}

impl Default for MarkersConfig {
    fn default() -> Self {
        Self {
            enable: false,
            strikethrough: default_true(),
            custom: HashMap::new(),
        }
    }
}

/// Custom list marker definition in `ui.markers.custom`.
///
/// Supports `icon(...)` / `shelf.icon(...)` calls, `text(...)` / `shelf.text(...)`
/// calls, and plain text scalars:
/// - `fire: icon(flame)` / `shelf.icon(flame, color: "#f97316", pkg: lucide)`
/// - `hot: "💫"` / `wip: "WIP"`
/// - `warn: text("!", color: "#ef4444")` / `shelf.text("!")`
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerEntryConfig {
    /// Renders an icon from an icon package (defaults to `"lucide"`).
    Icon {
        icon: String,
        color: Option<String>,
        pkg: Option<String>,
    },
    /// Renders a plain or colored text/emoji marker.
    Text { text: String, color: Option<String> },
}

impl MarkerEntryConfig {
    /// Returns the optional CSS color configured for this marker.
    pub fn color(&self) -> Option<&str> {
        match self {
            Self::Icon { color, .. } | Self::Text { color, .. } => color.as_deref(),
        }
    }
}

impl Serialize for MarkerEntryConfig {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        use serde::ser::SerializeStructVariant;

        match self {
            Self::Icon { icon, color, pkg } => {
                let len = 1 + usize::from(color.is_some()) + usize::from(pkg.is_some());
                let mut state =
                    serializer.serialize_struct_variant("MarkerEntryConfig", 0, "icon", len)?;
                state.serialize_field("icon", icon)?;
                if let Some(color) = color {
                    state.serialize_field("color", color)?;
                }
                if let Some(pkg) = pkg {
                    state.serialize_field("pkg", pkg)?;
                }
                state.end()
            }
            Self::Text { text, color: None } => serializer.serialize_str(text),
            Self::Text {
                text,
                color: Some(color),
            } => {
                let mut state =
                    serializer.serialize_struct_variant("MarkerEntryConfig", 1, "text", 2)?;
                state.serialize_field("text", text)?;
                state.serialize_field("color", color)?;
                state.end()
            }
        }
    }
}

impl<'de> Deserialize<'de> for MarkerEntryConfig {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        use serde::de::{self, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor};

        fn is_unit_variant_error(err: &impl std::fmt::Display) -> bool {
            err.to_string().contains("unit variant")
        }

        fn validate_non_empty<'a, E: de::Error>(
            value: &'a str,
            field: &str,
        ) -> std::result::Result<&'a str, E> {
            if value.trim().is_empty() {
                return Err(de::Error::custom(format!("marker {field} cannot be empty")));
            }
            Ok(value)
        }

        struct MarkerFieldsVisitor {
            primary_field: &'static str,
            allow_pkg: bool,
        }

        impl<'de> Visitor<'de> for MarkerFieldsVisitor {
            type Value = (String, Option<String>, Option<String>);

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "arguments for `{}(...)`", self.primary_field)
            }

            fn visit_map<A: MapAccess<'de>>(
                self,
                mut map: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let mut primary: Option<String> = None;
                let mut color: Option<Option<String>> = None;
                let mut pkg: Option<Option<String>> = None;
                let expected: &[&str] = if self.allow_pkg {
                    &["icon", "color", "pkg"]
                } else {
                    &["text", "color"]
                };

                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        k if k == self.primary_field => {
                            if primary.is_some() {
                                return Err(de::Error::duplicate_field(self.primary_field));
                            }
                            primary = Some(map.next_value()?);
                        }
                        "color" => {
                            if color.is_some() {
                                return Err(de::Error::duplicate_field("color"));
                            }
                            color = Some(map.next_value()?);
                        }
                        "pkg" if self.allow_pkg => {
                            if pkg.is_some() {
                                return Err(de::Error::duplicate_field("pkg"));
                            }
                            pkg = Some(map.next_value()?);
                        }
                        other => return Err(de::Error::unknown_field(other, expected)),
                    }
                }

                let primary =
                    primary.ok_or_else(|| de::Error::missing_field(self.primary_field))?;
                validate_non_empty(&primary, self.primary_field)?;
                let color = color.flatten();
                if let Some(ref c) = color {
                    validate_non_empty(c, "color")?;
                }
                let pkg = pkg.flatten();
                if let Some(ref p) = pkg {
                    validate_non_empty(p, "pkg")?;
                }
                Ok((primary, color, pkg))
            }
        }

        struct RejectCallVisitor;

        impl<'de> Visitor<'de> for RejectCallVisitor {
            type Value = ();

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a plain marker string")
            }

            fn visit_seq<A: SeqAccess<'de>>(
                self,
                _seq: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                Err(de::Error::custom("unexpected call syntax"))
            }
        }

        struct MarkerEntryVisitor;

        impl<'de> Visitor<'de> for MarkerEntryVisitor {
            type Value = MarkerEntryConfig;

            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(
                    "`icon(...)`, `shelf.icon(...)`, `text(...)`, `shelf.text(...)`, or a plain marker string",
                )
            }

            fn visit_enum<A: EnumAccess<'de>>(
                self,
                data: A,
            ) -> std::result::Result<Self::Value, A::Error> {
                let (variant_name, variant) = data.variant::<String>()?;
                match variant_name.as_str() {
                    "icon" | "shelf.icon" => match variant.struct_variant(
                        &["icon", "color", "pkg"],
                        MarkerFieldsVisitor {
                            primary_field: "icon",
                            allow_pkg: true,
                        },
                    ) {
                        Ok((icon, color, pkg)) => Ok(MarkerEntryConfig::Icon { icon, color, pkg }),
                        Err(err) if is_unit_variant_error(&err) => Ok(MarkerEntryConfig::Text {
                            text: variant_name,
                            color: None,
                        }),
                        Err(err) => Err(err),
                    },
                    "text" | "shelf.text" => match variant.struct_variant(
                        &["text", "color"],
                        MarkerFieldsVisitor {
                            primary_field: "text",
                            allow_pkg: false,
                        },
                    ) {
                        Ok((text, color, _)) => Ok(MarkerEntryConfig::Text { text, color }),
                        Err(err) if is_unit_variant_error(&err) => Ok(MarkerEntryConfig::Text {
                            text: variant_name,
                            color: None,
                        }),
                        Err(err) => Err(err),
                    },
                    _ => match variant.tuple_variant(0, RejectCallVisitor) {
                        Ok(()) => unreachable!("RejectCallVisitor always errors"),
                        Err(err) if is_unit_variant_error(&err) => {
                            validate_non_empty(&variant_name, "text")?;
                            Ok(MarkerEntryConfig::Text {
                                text: variant_name,
                                color: None,
                            })
                        }
                        Err(_) => Err(de::Error::custom(format!(
                            "unknown marker call `{variant_name}(...)`, expected `icon(...)`, `shelf.icon(...)`, `text(...)`, `shelf.text(...)`, or a plain string"
                        ))),
                    },
                }
            }
        }

        deserializer.deserialize_enum("MarkerEntryConfig", &["icon", "text"], MarkerEntryVisitor)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct LinksConfig {
    #[serde(default = "default_true")]
    pub external_icons: bool,
    #[serde(default = "default_true", alias = "internal_icons")]
    pub note_icons: bool,
    #[serde(default)]
    pub favicon_service: FaviconService,
}

impl Default for LinksConfig {
    fn default() -> Self {
        Self {
            external_icons: default_true(),
            note_icons: default_true(),
            favicon_service: FaviconService::default(),
        }
    }
}

/// Deserializes a unit-like enum that has a `None` variant, accepting both the
/// bare cotomet `none` keyword (`visit_unit`) and quoted `"none"` (`visit_str`).
fn deserialize_enum_with_none<'de, T, D>(
    deserializer: D,
    expected: &'static str,
    none_variant: T,
    variants: &'static [(&'static str, T)],
) -> std::result::Result<T, D::Error>
where
    T: Copy + 'static,
    D: serde::Deserializer<'de>,
{
    struct EnumVisitor<T: Copy + 'static> {
        expected: &'static str,
        none_variant: T,
        variants: &'static [(&'static str, T)],
    }

    impl<'de, T: Copy + 'static> serde::de::Visitor<'de> for EnumVisitor<T> {
        type Value = T;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(self.expected)
        }

        fn visit_unit<E: serde::de::Error>(self) -> std::result::Result<T, E> {
            Ok(self.none_variant)
        }

        fn visit_str<E: serde::de::Error>(self, value: &str) -> std::result::Result<T, E> {
            if value == "none" {
                return Ok(self.none_variant);
            }
            for &(name, variant) in self.variants {
                if value == name {
                    return Ok(variant);
                }
            }
            Err(E::custom(format!(
                "unknown variant `{value}`, expected {}",
                self.expected
            )))
        }
    }

    deserializer.deserialize_any(EnumVisitor {
        expected,
        none_variant,
        variants,
    })
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum FaviconService {
    #[default]
    Google,
    DuckDuckGo,
    None,
}

impl<'de> Deserialize<'de> for FaviconService {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        deserialize_enum_with_none(
            deserializer,
            "one of `google`, `duckduckgo`, `none`",
            Self::None,
            &[("google", Self::Google), ("duckduckgo", Self::DuckDuckGo)],
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct HeroChipConfig {
    pub key: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub format: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InfoboxConfig {
    #[serde(default = "default_true")]
    pub enable: bool,
    #[serde(default = "default_exclude_keys")]
    pub exclude_keys: Vec<String>,
    #[serde(default)]
    pub labels: HashMap<String, String>,
}

fn default_true() -> bool {
    true
}

fn default_exclude_keys() -> Vec<String> {
    vec![
        "id".to_string(),
        "banner".to_string(),
        "banner-y".to_string(),
        "images".to_string(),
        "icon".to_string(),
    ]
}

impl Default for InfoboxConfig {
    fn default() -> Self {
        Self {
            enable: true,
            exclude_keys: default_exclude_keys(),
            labels: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum RoutingStrategy {
    #[default]
    Hierarchical,
    Flat,
    Id,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "kebab-case")]
pub enum CollisionStrategy {
    #[default]
    Error,
    Disambiguate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum SearchEngine {
    #[default]
    Native,
    Pagefind,
    None,
}

impl<'de> Deserialize<'de> for SearchEngine {
    fn deserialize<D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> std::result::Result<Self, D::Error> {
        deserialize_enum_with_none(
            deserializer,
            "one of `native`, `pagefind`, `none`",
            Self::None,
            &[("native", Self::Native), ("pagefind", Self::Pagefind)],
        )
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuildConfig {
    #[serde(default = "default_exclude")]
    pub exclude: Vec<String>,
    /// Which `@kind`s reach the site, as an ordered list where the last
    /// matching rule wins: `"*"` takes everything, `"!config"` puts one back.
    #[serde(default = "default_kinds")]
    pub kinds: Vec<String>,
    #[serde(default)]
    pub search: SearchEngine,
    #[serde(default, alias = "base")]
    pub base_path: Option<String>,
    #[serde(default = "default_url_prefix")]
    pub url_prefix: String,
    #[serde(default = "default_asset_prefix")]
    pub asset_prefix: String,
    #[serde(default)]
    pub routing: RoutingStrategy,
    #[serde(default)]
    pub on_collision: CollisionStrategy,
    #[serde(default)]
    pub config_path: Option<PathBuf>,
}

fn default_exclude() -> Vec<String> {
    vec![
        "00-09 System/01 Apps".to_string(),
        ".git".to_string(),
        ".tomet".to_string(),
        ".web".to_string(),
        "node_modules".to_string(),
        "dist".to_string(),
        "target".to_string(),
    ]
}

fn default_kinds() -> Vec<String> {
    vec![
        "*".to_string(),
        "!config".to_string(),
        "!index".to_string(),
        "!blueprint".to_string(),
        "!vocabulary".to_string(),
    ]
}

fn default_url_prefix() -> String {
    "/wiki".to_string()
}

fn default_asset_prefix() -> String {
    "/vault".to_string()
}

impl BuildConfig {
    pub fn clean_base_path(&self) -> &str {
        match self.base_path.as_deref() {
            Some(base) => {
                let trimmed = base.trim_matches('/');
                if trimmed.is_empty() {
                    ""
                } else {
                    let s = base.trim_end_matches('/');
                    if s.starts_with('/') { s } else { base }
                }
            }
            None => "",
        }
    }

    pub fn full_url_prefix(&self) -> String {
        let base = self.clean_base_path();
        let prefix = self.clean_url_prefix();
        if base.is_empty() {
            prefix.to_string()
        } else if prefix.is_empty() {
            base.to_string()
        } else {
            format!("{base}{prefix}")
        }
    }

    pub fn full_asset_prefix(&self) -> String {
        let base = self.clean_base_path();
        let prefix = self.clean_asset_prefix();
        if base.is_empty() {
            prefix.to_string()
        } else if prefix.is_empty() {
            base.to_string()
        } else {
            format!("{base}{prefix}")
        }
    }

    pub fn clean_url_prefix(&self) -> &str {
        self.url_prefix.trim_end_matches('/')
    }

    pub fn clean_asset_prefix(&self) -> &str {
        self.asset_prefix.trim_end_matches('/')
    }

    pub fn wiki_out_rel(&self) -> &str {
        self.url_prefix.trim_matches('/')
    }

    pub fn asset_out_rel(&self) -> &str {
        self.asset_prefix.trim_matches('/')
    }
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self {
            exclude: default_exclude(),
            kinds: default_kinds(),
            search: SearchEngine::default(),
            base_path: None,
            url_prefix: default_url_prefix(),
            asset_prefix: default_asset_prefix(),
            routing: RoutingStrategy::default(),
            on_collision: CollisionStrategy::default(),
            config_path: None,
        }
    }
}

impl BookConfig {
    pub fn load_from_str(content: &str) -> Result<Self> {
        cotomet::from_str(content).context("Failed to parse cotomet configuration (shelf.ctmt)")
    }

    fn locator_for_dir(dir: &Path) -> Result<ConfigLocator> {
        let abs_dir = std::path::absolute(dir)
            .with_context(|| format!("Failed to resolve path {}", dir.display()))?;
        let locator = match RepoDirs::discover(&abs_dir)
            .with_context(|| format!("Failed to discover repository root from {}", dir.display()))?
        {
            Some(repo) => repo
                .locate()
                .in_config("shelf.ctmt")
                .candidate(abs_dir.join("shelf.ctmt")),
            None => RepoDirs::from_root(&abs_dir)
                .locate()
                .in_config("shelf.ctmt")
                .in_root("shelf.ctmt"),
        };
        Ok(locator)
    }

    /// Resolves the existing `shelf.ctmt` path for `dir`, preferring `<repo_root>/.config/shelf.ctmt`
    /// and falling back to `<dir>/shelf.ctmt`.
    pub fn resolve_path_for_dir(dir: &Path) -> Result<Option<PathBuf>> {
        Ok(Self::locator_for_dir(dir)?.resolve()?)
    }

    /// Returns the preferred `shelf.ctmt` path for `dir` (`<repo_root>/.config/shelf.ctmt`).
    pub fn preferred_path_for_dir(dir: &Path) -> Result<PathBuf> {
        Self::locator_for_dir(dir)?
            .preferred()
            .context("ConfigLocator has no candidate paths")
    }

    pub fn load_from_dir(dir: &Path) -> Result<Self> {
        match Self::resolve_path_for_dir(dir)? {
            Some(config_path) => {
                let content = std::fs::read_to_string(&config_path)
                    .with_context(|| format!("Failed to read {}", config_path.display()))?;
                Self::load_from_str(&content)
                    .with_context(|| format!("Failed to parse {}", config_path.display()))
            }
            None => Ok(BookConfig::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefixes(url: &str, asset: &str) -> BuildConfig {
        BuildConfig {
            url_prefix: url.to_string(),
            asset_prefix: asset.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn output_dirs_are_derived_from_the_configured_prefixes() {
        let cfg = prefixes("/docs", "/media");
        assert_eq!(cfg.wiki_out_rel(), "docs");
        assert_eq!(cfg.asset_out_rel(), "media");
        assert_eq!(cfg.clean_url_prefix(), "/docs");
        assert_eq!(cfg.clean_asset_prefix(), "/media");
    }

    #[test]
    fn the_defaults_still_land_in_wiki_and_vault() {
        let cfg = BuildConfig::default();
        assert_eq!(cfg.wiki_out_rel(), "wiki");
        assert_eq!(cfg.asset_out_rel(), "vault");
    }

    #[test]
    fn surrounding_slashes_are_normalized() {
        let cfg = prefixes("/docs/", "media/");
        assert_eq!(cfg.wiki_out_rel(), "docs");
        assert_eq!(cfg.asset_out_rel(), "media");
        assert_eq!(cfg.clean_url_prefix(), "/docs");
    }

    #[test]
    fn nested_prefixes_keep_their_depth() {
        let cfg = prefixes("/en/wiki", "/en/vault");
        assert_eq!(cfg.wiki_out_rel(), "en/wiki");
        assert_eq!(cfg.asset_out_rel(), "en/vault");
    }

    #[test]
    fn a_root_prefix_means_the_destination_root() {
        let cfg = prefixes("/", "/");
        assert_eq!(cfg.wiki_out_rel(), "");
        assert_eq!(cfg.clean_url_prefix(), "");
    }

    #[test]
    fn base_path_and_base_alias_configuration() {
        let def = BuildConfig::default();
        assert_eq!(def.base_path, None);
        assert_eq!(def.clean_base_path(), "");
        assert_eq!(def.full_url_prefix(), "/wiki");
        assert_eq!(def.full_asset_prefix(), "/vault");

        let custom = BookConfig::load_from_str(
            r#"
build {
  base_path: "/docs"
}
"#,
        )
        .unwrap();
        assert_eq!(custom.build.base_path.as_deref(), Some("/docs"));
        assert_eq!(custom.build.clean_base_path(), "/docs");
        assert_eq!(custom.build.full_url_prefix(), "/docs/wiki");
        assert_eq!(custom.build.full_asset_prefix(), "/docs/vault");

        let aliased = BookConfig::load_from_str(
            r#"
build {
  base: "/tomet-shelf"
}
"#,
        )
        .unwrap();
        assert_eq!(aliased.build.base_path.as_deref(), Some("/tomet-shelf"));
        assert_eq!(aliased.build.clean_base_path(), "/tomet-shelf");
    }

    #[test]
    fn language_english_detection() {
        assert!(is_english("en"));
        assert!(is_english("en-US"));
        assert!(is_english("EN-GB"));
        assert!(is_english(" en "));
        assert!(!is_english("ja"));
        assert!(!is_english("ja-JP"));
        assert!(!is_english("fr"));

        let meta_en = BookMeta {
            lang: "en".to_string(),
            ..Default::default()
        };
        assert!(meta_en.is_english());

        let meta_ja = BookMeta {
            lang: "ja".to_string(),
            ..Default::default()
        };
        assert!(!meta_ja.is_english());
    }

    #[test]
    fn parses_leading_kind_header_and_scopes() {
        let cfg = BookConfig::load_from_str(
            r##"
::kind(shelf, version: "0.1.0")

book {
  title: "tomet-shelf docs"
  lang:  en
  dest:  out
}

build {
  base:         "/tomet-shelf"
  kinds:        ("*", "!config", "!blueprint")
  routing:      id
  on_collision: disambiguate
  search:       pagefind
}

ui {
  rail_title:   "Docs"
  default_view: index

  infobox {
    enable: false
    labels: (status: "Status")
  }

  strings {
    "panel.toc": "Contents"
  }
}

ui.markers {
  enable:        true
  strikethrough: false
}
"##,
        )
        .unwrap();

        assert_eq!(cfg.book.title, "tomet-shelf docs");
        assert_eq!(cfg.book.lang, "en");
        assert_eq!(cfg.book.dest, PathBuf::from("out"));

        assert_eq!(cfg.build.base_path.as_deref(), Some("/tomet-shelf"));
        assert_eq!(cfg.build.kinds, vec!["*", "!config", "!blueprint"]);
        assert_eq!(cfg.build.routing, RoutingStrategy::Id);
        assert_eq!(cfg.build.on_collision, CollisionStrategy::Disambiguate);
        assert_eq!(cfg.build.search, SearchEngine::Pagefind);

        assert_eq!(cfg.ui.rail_title.as_deref(), Some("Docs"));
        assert_eq!(cfg.ui.default_view, "index");
        assert!(!cfg.ui.infobox.enable);
        assert_eq!(
            cfg.ui.infobox.labels.get("status").map(String::as_str),
            Some("Status")
        );
        assert_eq!(
            cfg.ui.strings.get("panel.toc").map(String::as_str),
            Some("Contents")
        );
        assert!(cfg.ui.markers.enable);
        assert!(!cfg.ui.markers.strikethrough);
    }

    #[test]
    fn parses_hero_chips_positional_mixed_and_named_tuples() {
        let cfg = BookConfig::load_from_str(
            r#"
ui.hero_chips: (
  (status, label: "Status")
  (updated, format: "YYYY-MM-DD")
  (type.element-a)
  (author, "Author", "plain")
  (key: tags, label: "Tags")
)
"#,
        )
        .unwrap();

        assert_eq!(
            cfg.ui.hero_chips,
            vec![
                HeroChipConfig {
                    key: "status".into(),
                    label: Some("Status".into()),
                    format: None,
                },
                HeroChipConfig {
                    key: "updated".into(),
                    label: None,
                    format: Some("YYYY-MM-DD".into()),
                },
                HeroChipConfig {
                    key: "type.element-a".into(),
                    label: None,
                    format: None,
                },
                HeroChipConfig {
                    key: "author".into(),
                    label: Some("Author".into()),
                    format: Some("plain".into()),
                },
                HeroChipConfig {
                    key: "tags".into(),
                    label: Some("Tags".into()),
                    format: None,
                },
            ]
        );
    }

    #[test]
    fn parses_marker_entry_config_in_all_forms_and_round_trips() {
        let cfg = BookConfig::load_from_str(
            r##"
ui.markers {
  enable: true
  custom {
    fire:               icon(flame)
    fire_color:         icon(flame, color: "#f97316")
    fire_full:          icon(flame, color: "#f97316", pkg: lucide)
    fire_named:         icon(icon: flame, color: "#f97316")
    fire_pos:           icon(lightbulb, "#22c55e", simple)
    fire_ns:            shelf.icon(flame, color: "#f97316", pkg: lucide)
    hot:                "💫"
    wip:                "WIP"
    literal_icon:       "icon"
    literal_text:       "text"
    literal_shelf_icon: "shelf.icon"
    literal_shelf_text: "shelf.text"
    warn:               text("!", color: "#ef4444")
    warn_plain:         text("!")
    warn_named:         text(text: "?", color: "#3b82f6")
    warn_pos:           text("*", "#f59e0b")
    warn_ns:            shelf.text("!", color: "#ef4444")
  }
}
"##,
        )
        .unwrap();

        let custom = &cfg.ui.markers.custom;
        assert_eq!(
            custom.get("fire"),
            Some(&MarkerEntryConfig::Icon {
                icon: "flame".into(),
                color: None,
                pkg: None,
            })
        );
        assert_eq!(
            custom.get("fire_color"),
            Some(&MarkerEntryConfig::Icon {
                icon: "flame".into(),
                color: Some("#f97316".into()),
                pkg: None,
            })
        );
        assert_eq!(
            custom.get("fire_full"),
            Some(&MarkerEntryConfig::Icon {
                icon: "flame".into(),
                color: Some("#f97316".into()),
                pkg: Some("lucide".into()),
            })
        );
        assert_eq!(
            custom.get("fire_named"),
            Some(&MarkerEntryConfig::Icon {
                icon: "flame".into(),
                color: Some("#f97316".into()),
                pkg: None,
            })
        );
        assert_eq!(
            custom.get("fire_pos"),
            Some(&MarkerEntryConfig::Icon {
                icon: "lightbulb".into(),
                color: Some("#22c55e".into()),
                pkg: Some("simple".into()),
            })
        );
        assert_eq!(
            custom.get("fire_ns"),
            Some(&MarkerEntryConfig::Icon {
                icon: "flame".into(),
                color: Some("#f97316".into()),
                pkg: Some("lucide".into()),
            })
        );
        assert_eq!(
            custom.get("hot"),
            Some(&MarkerEntryConfig::Text {
                text: "💫".into(),
                color: None,
            })
        );
        assert_eq!(
            custom.get("wip"),
            Some(&MarkerEntryConfig::Text {
                text: "WIP".into(),
                color: None,
            })
        );
        assert_eq!(
            custom.get("literal_icon"),
            Some(&MarkerEntryConfig::Text {
                text: "icon".into(),
                color: None,
            })
        );
        assert_eq!(
            custom.get("literal_text"),
            Some(&MarkerEntryConfig::Text {
                text: "text".into(),
                color: None,
            })
        );
        assert_eq!(
            custom.get("literal_shelf_icon"),
            Some(&MarkerEntryConfig::Text {
                text: "shelf.icon".into(),
                color: None,
            })
        );
        assert_eq!(
            custom.get("literal_shelf_text"),
            Some(&MarkerEntryConfig::Text {
                text: "shelf.text".into(),
                color: None,
            })
        );
        assert_eq!(
            custom.get("warn"),
            Some(&MarkerEntryConfig::Text {
                text: "!".into(),
                color: Some("#ef4444".into()),
            })
        );
        assert_eq!(
            custom.get("warn_plain"),
            Some(&MarkerEntryConfig::Text {
                text: "!".into(),
                color: None,
            })
        );
        assert_eq!(
            custom.get("warn_named"),
            Some(&MarkerEntryConfig::Text {
                text: "?".into(),
                color: Some("#3b82f6".into()),
            })
        );
        assert_eq!(
            custom.get("warn_pos"),
            Some(&MarkerEntryConfig::Text {
                text: "*".into(),
                color: Some("#f59e0b".into()),
            })
        );
        assert_eq!(
            custom.get("warn_ns"),
            Some(&MarkerEntryConfig::Text {
                text: "!".into(),
                color: Some("#ef4444".into()),
            })
        );

        // Verify symmetric cotomet serialization output shapes.
        assert_eq!(
            cotomet::to_string(&MarkerEntryConfig::Icon {
                icon: "flame".into(),
                color: Some("#f97316".into()),
                pkg: None,
            })
            .unwrap(),
            "icon(icon: flame, color: #f97316)"
        );
        assert_eq!(
            cotomet::to_string(&MarkerEntryConfig::Text {
                text: "WIP".into(),
                color: None,
            })
            .unwrap(),
            "WIP"
        );
        assert_eq!(
            cotomet::to_string(&MarkerEntryConfig::Text {
                text: "!".into(),
                color: Some("#ef4444".into()),
            })
            .unwrap(),
            r#"text(text: "!", color: #ef4444)"#
        );

        // Round-trip through cotomet serialization.
        let serialized = cotomet::to_string(&cfg).unwrap();
        let reparsed = BookConfig::load_from_str(&serialized).unwrap();
        assert_eq!(reparsed.ui.markers, cfg.ui.markers);
    }

    #[test]
    fn marker_entry_config_rejects_invalid_forms() {
        for (src, reason) in [
            ("ui.markers.custom.bad: icon()", "empty icon() must error"),
            (
                "ui.markers.custom.bad: shelf.icon()",
                "empty shelf.icon() must error",
            ),
            ("ui.markers.custom.bad: text()", "empty text() must error"),
            (
                "ui.markers.custom.bad: shelf.text()",
                "empty shelf.text() must error",
            ),
            (
                "ui.markers.custom.bad: shelf.unknown(flame)",
                "unknown namespaced call must error",
            ),
            (
                "ui.markers.custom.bad: other.icon(flame)",
                "wrong namespace call must error",
            ),
            (
                r#"ui.markers.custom.bad: icon("")"#,
                "empty icon name must error",
            ),
            (
                r#"ui.markers.custom.bad: text("")"#,
                "empty text marker must error",
            ),
            (
                r#"ui.markers.custom.bad: """#,
                "empty plain string must error",
            ),
            (
                "ui.markers.custom.bad: foo(bar)",
                "unknown call with arg must error",
            ),
            (
                "ui.markers.custom.bad: foo()",
                "empty unknown call must error",
            ),
            (
                "ui.markers.custom.bad: foo(k: v)",
                "unknown call with named arg must error",
            ),
            (
                "ui.markers.custom.bad: icon(flame, icon: star)",
                "duplicate positional + named icon must error",
            ),
            (
                r#"ui.markers.custom.bad: text("!", text: "?")"#,
                "duplicate positional + named text must error",
            ),
            (
                r##"ui.markers.custom.bad: icon(a, "#fff", lucide, extra)"##,
                "excess positional fields in icon() must error",
            ),
            (
                r##"ui.markers.custom.bad: text("!", "#fff", extra)"##,
                "excess positional fields in text() must error",
            ),
            (
                "ui.markers.custom.bad: icon(flame, unknown: 1)",
                "unknown field in icon() must error",
            ),
            (
                r#"ui.markers.custom.bad: text("!", pkg: lucide)"#,
                "pkg field in text() must error",
            ),
            (
                r##"ui.markers.custom.bad: (flame, color: "#f97316")"##,
                "legacy tuple syntax must error",
            ),
            ("ui.markers.custom.bad: ()", "empty tuple must error"),
            ("ui.markers.custom.bad: 123", "integer must error"),
            ("ui.markers.custom.bad: true", "boolean must error"),
            ("ui.markers.custom.bad: none", "none must error"),
        ] {
            assert!(BookConfig::load_from_str(src).is_err(), "{reason}: {src}");
        }
    }

    #[test]
    fn parses_none_enum_variants_bare_and_quoted() {
        let bare = BookConfig::load_from_str(
            r#"
build.search: none
ui.links.favicon_service: none
"#,
        )
        .unwrap();
        assert_eq!(bare.build.search, SearchEngine::None);
        assert_eq!(bare.ui.links.favicon_service, FaviconService::None);

        let quoted = BookConfig::load_from_str(
            r#"
build.search: "none"
ui.links.favicon_service: "none"
"#,
        )
        .unwrap();
        assert_eq!(quoted.build.search, SearchEngine::None);
        assert_eq!(quoted.ui.links.favicon_service, FaviconService::None);
    }

    struct TempDir {
        path: PathBuf,
    }

    impl TempDir {
        fn new(name: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static COUNTER: AtomicU64 = AtomicU64::new(0);
            let id = COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "tomet-shelf-config-test-{}-{}-{}",
                name,
                std::process::id(),
                id
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            Self { path }
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }

    #[test]
    fn loads_dot_config_shelf_ctmt_from_repo_root() {
        let tmp = TempDir::new("dot-config");
        let root = &tmp.path;
        let tmtroot = root.join("tmtroot");
        std::fs::create_dir_all(root.join(".config")).unwrap();
        std::fs::create_dir_all(&tmtroot).unwrap();
        std::fs::write(
            root.join(".config/shelf.ctmt"),
            "book {\n  title: \"From Config\"\n}\n",
        )
        .unwrap();

        let cfg = BookConfig::load_from_dir(&tmtroot).unwrap();
        assert_eq!(cfg.book.title, "From Config");
    }

    #[test]
    fn falls_back_to_shelf_ctmt_in_dir() {
        let tmp = TempDir::new("dir-fallback");
        let root = &tmp.path;
        let tmtroot = root.join("tmtroot");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(&tmtroot).unwrap();
        std::fs::write(
            tmtroot.join("shelf.ctmt"),
            "book {\n  title: \"Dir Config\"\n}\n",
        )
        .unwrap();

        let cfg = BookConfig::load_from_dir(&tmtroot).unwrap();
        assert_eq!(cfg.book.title, "Dir Config");
    }

    #[test]
    fn errors_when_both_dot_config_and_dir_shelf_ctmt_exist() {
        let tmp = TempDir::new("ambiguous");
        let root = &tmp.path;
        let tmtroot = root.join("tmtroot");
        std::fs::create_dir_all(root.join(".config")).unwrap();
        std::fs::create_dir_all(&tmtroot).unwrap();
        std::fs::write(
            root.join(".config/shelf.ctmt"),
            "book {\n  title: \"New\"\n}\n",
        )
        .unwrap();
        std::fs::write(tmtroot.join("shelf.ctmt"), "book {\n  title: \"Old\"\n}\n").unwrap();

        let err = BookConfig::load_from_dir(&tmtroot).unwrap_err();
        let resolve_err = err.downcast_ref::<repo_dirs::ResolveError>().unwrap();
        assert!(matches!(resolve_err, repo_dirs::ResolveError::Ambiguous(_)));
    }

    #[test]
    fn preferred_path_for_dir_returns_repo_dot_config_shelf_ctmt() {
        let tmp = TempDir::new("preferred");
        let root = &tmp.path;
        let tmtroot = root.join("tmtroot");
        std::fs::create_dir_all(root.join(".git")).unwrap();
        std::fs::create_dir_all(&tmtroot).unwrap();

        let preferred = BookConfig::preferred_path_for_dir(&tmtroot).unwrap();
        assert_eq!(preferred, root.join(".config/shelf.ctmt"));
    }
}
