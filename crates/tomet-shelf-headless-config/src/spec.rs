//! Cotomet blueprint specification and renderer for `shelf.ctmt`.
//!
//! Models the exact [`crate::BookConfig`] schema using `tomet-spec` so that
//! `tmtroot/schema/shelf@0.1.0.blueprint.ctmt` stays in lockstep with the Rust
//! configuration types.

use cotomet::Scalar;
use tomet_spec::PrinterConfig;
use tomet_spec::blueprint::{
    CtmtBlueprintSpec, EnumVariantExpr, SeatExpr, TupleSpec, TypeArg, TypeArgValue, ValueSpec,
};

fn string_list_optional() -> SeatExpr {
    SeatExpr::builtin_with(
        "list",
        [
            TypeArg::positional(TypeArgValue::ty("string")),
            TypeArg::optional(true),
        ],
    )
}

fn optional_string_or_none_variant() -> Vec<EnumVariantExpr> {
    vec![
        EnumVariantExpr::ty("string"),
        EnumVariantExpr::literal(Scalar::None),
    ]
}

fn optional_string_or_none_seat() -> SeatExpr {
    SeatExpr::enum_of(optional_string_or_none_variant()).optional()
}

fn hero_chip_seat() -> SeatExpr {
    let opt_str = || SeatExpr::enum_of(optional_string_or_none_variant()).optional();

    let named_key = TupleSpec::map()
        .fixed("key", SeatExpr::string())
        .fixed("label", opt_str())
        .fixed("format", opt_str());

    let pos1_named = TupleSpec::new()
        .positional(SeatExpr::string())
        .fixed("label", opt_str())
        .fixed("format", opt_str());

    let pos2_named = TupleSpec::new()
        .positional(SeatExpr::string())
        .positional(opt_str())
        .fixed("format", opt_str());

    let positional_only = TupleSpec::tuple([
        ValueSpec::Seat(SeatExpr::string()),
        ValueSpec::Seat(opt_str()),
        ValueSpec::Seat(opt_str()),
    ]);

    SeatExpr::enum_of([
        EnumVariantExpr::tuple(named_key),
        EnumVariantExpr::tuple(pos1_named),
        EnumVariantExpr::tuple(pos2_named),
        EnumVariantExpr::tuple(positional_only),
    ])
}

/// Returns the cotomet blueprint schema (`shelf@0.1.0.blueprint.ctmt`) for `shelf.ctmt`.
///
/// Reflects the exact configuration schema accepted by [`crate::BookConfig`]:
/// - `book`: metadata (`title`, `description`, `lang`, `dest`)
/// - `build`: output & indexing (`exclude`, `kinds`, `search`, `base_path`/`base`,
///   `url_prefix`, `asset_prefix`, `routing`, `on_collision`, `config_path`)
/// - `ui`: UI presentation (`rail_title`, `default_view`, `custom_css`, `hero_chips`,
///   `infobox`, `strings`, `markers`, `links`), where `ui.markers.custom` accepts
///   `<$enum(string, shelf.icon, shelf.text)>`
pub fn blueprint_spec() -> CtmtBlueprintSpec {
    let book_map = TupleSpec::map()
        .fixed("title", SeatExpr::string().optional())
        .fixed("description", optional_string_or_none_seat())
        .fixed("lang", SeatExpr::string().optional())
        .fixed("dest", SeatExpr::string().optional());

    let search_seat = SeatExpr::enum_of([
        EnumVariantExpr::text("native"),
        EnumVariantExpr::text("pagefind"),
        EnumVariantExpr::text("none"),
        EnumVariantExpr::literal(Scalar::None),
    ])
    .optional();

    let routing_seat = SeatExpr::enum_of([
        EnumVariantExpr::text("hierarchical"),
        EnumVariantExpr::text("flat"),
        EnumVariantExpr::text("id"),
    ])
    .optional();

    let collision_seat = SeatExpr::enum_of([
        EnumVariantExpr::text("error"),
        EnumVariantExpr::text("disambiguate"),
    ])
    .optional();

    let build_map = TupleSpec::map()
        .fixed("exclude", string_list_optional())
        .fixed("kinds", string_list_optional())
        .fixed("search", search_seat)
        .fixed("base_path", optional_string_or_none_seat())
        .fixed("base", optional_string_or_none_seat())
        .fixed("url_prefix", SeatExpr::string().optional())
        .fixed("asset_prefix", SeatExpr::string().optional())
        .fixed("routing", routing_seat)
        .fixed("on_collision", collision_seat)
        .fixed("config_path", optional_string_or_none_seat());

    let hero_chips_seat =
        SeatExpr::enum_of([EnumVariantExpr::tuple(TupleSpec::list(hero_chip_seat()))]).optional();

    let infobox_map = TupleSpec::map()
        .fixed("enable", SeatExpr::bool().optional())
        .fixed("exclude_keys", string_list_optional())
        .fixed(
            "labels",
            TupleSpec::map().dynamic(SeatExpr::string().optional(), SeatExpr::string()),
        );

    let strings_map = TupleSpec::map().dynamic(SeatExpr::string().optional(), SeatExpr::string());

    let marker_entry = SeatExpr::enum_of([
        EnumVariantExpr::ty("string"),
        EnumVariantExpr::constructor("shelf", "icon"),
        EnumVariantExpr::constructor("shelf", "text"),
    ]);

    let markers_map = TupleSpec::map()
        .fixed("enable", SeatExpr::bool().optional())
        .fixed("strikethrough", SeatExpr::bool().optional())
        .fixed(
            "custom",
            TupleSpec::map().dynamic(SeatExpr::string().optional(), marker_entry),
        );

    let favicon_seat = SeatExpr::enum_of([
        EnumVariantExpr::text("google"),
        EnumVariantExpr::text("duckduckgo"),
        EnumVariantExpr::text("none"),
        EnumVariantExpr::literal(Scalar::None),
    ])
    .optional();

    let links_map = TupleSpec::map()
        .fixed("external_icons", SeatExpr::bool().optional())
        .fixed("note_icons", SeatExpr::bool().optional())
        .fixed("internal_icons", SeatExpr::bool().optional())
        .fixed("favicon_service", favicon_seat);

    let ui_map = TupleSpec::map()
        .fixed("rail_title", optional_string_or_none_seat())
        .fixed("default_view", SeatExpr::string().optional())
        .fixed("custom_css", string_list_optional())
        .fixed("hero_chips", hero_chips_seat)
        .fixed("infobox", infobox_map)
        .fixed("strings", strings_map)
        .fixed("markers", markers_map)
        .fixed("links", links_map);

    CtmtBlueprintSpec::new("shelf").body(
        TupleSpec::map()
            .fixed("book", book_map)
            .fixed("build", build_map)
            .fixed("ui", ui_map),
    )
}

/// Renders the complete formatted `shelf@0.1.0.blueprint.ctmt` schema string.
pub fn render_blueprint(config: &PrinterConfig) -> String {
    let spec = blueprint_spec();
    tomet_spec::blueprint::render(&spec, config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tomet_semantics::{Bindings, Vocabulary};
    use tomet_validator_blueprint::{
        extract_ctmt_blueprint_schema, validate_ctmt_against_blueprint, validate_ctmt_blueprint,
    };

    fn shelf_vocab() -> Vocabulary {
        let doc = tomet_ast_parser::parse_document(include_str!(
            "../../../tmtroot/schema/shelf@0.1.0.vocabulary.tmt"
        ))
        .expect("embedded shelf@0.1.0.vocabulary.tmt parses");
        Vocabulary::from_file(&doc).expect("shelf vocabulary")
    }

    fn rendered() -> String {
        render_blueprint(&PrinterConfig::default())
    }

    #[test]
    fn blueprint_is_deterministic_and_self_checks() {
        let first = rendered();
        let second = rendered();
        assert_eq!(first, second, "rendered blueprint must be deterministic");
        let bp_ast = tomet_ast_parser::parse_data_document(&first)
            .expect("rendered blueprint parses as valid cotomet");
        let schema = extract_ctmt_blueprint_schema(&bp_ast)
            .expect("rendered blueprint extracts CtmtBlueprintSchema");
        assert_eq!(schema.target_kind, "shelf");

        let on_disk = include_str!("../../../tmtroot/schema/shelf@0.1.0.blueprint.ctmt");
        let on_disk_ast = tomet_ast_parser::parse_data_document(on_disk)
            .expect("on-disk blueprint parses as valid cotomet");
        let on_disk_schema = extract_ctmt_blueprint_schema(&on_disk_ast)
            .expect("on-disk blueprint extracts CtmtBlueprintSchema");
        assert_eq!(
            schema, on_disk_schema,
            "generated blueprint schema must match tmtroot/schema/shelf@0.1.0.blueprint.ctmt on disk"
        );

        let vocab = shelf_vocab();
        let bindings = Bindings::for_document(&bp_ast, [vocab]);
        let errs = validate_ctmt_blueprint(&bp_ast, &bindings);
        assert!(
            errs.is_empty(),
            "blueprint self-check failed: {errs:?}\n{first}"
        );
    }

    #[test]
    fn blueprint_validates_full_and_invalid_shelf_ctmt() {
        let text = rendered();
        let bp_ast = tomet_ast_parser::parse_data_document(&text).expect("blueprint parses");
        let vocab = shelf_vocab();

        let full = tomet_ast_parser::parse_data_document(
            r##"::kind(shelf, version: "0.1.0")

book {
  title: "tomet-shelf docs"
  description: none
  lang: en
  dest: dist
}

build {
  exclude: (".git", "dist")
  kinds: ("*", "!config")
  search: pagefind
  base: "/tomet-shelf"
  url_prefix: "/wiki"
  asset_prefix: "/vault"
  routing: id
  on_collision: disambiguate
  config_path: none
}

ui {
  rail_title: "Docs"
  default_view: book
  custom_css: ("custom.css")

  hero_chips: (
    (status, label: "Status")
    (updated, format: "YYYY-MM-DD")
    (type.element-a)
    (author, "Author", "plain")
    (key: tags, label: "Tags")
  )

  infobox {
    enable: true
    exclude_keys: ("id", "icon")
    labels: (status: "Status")
  }

  strings {
    "panel.toc": "Contents"
  }

  markers {
    enable: true
    strikethrough: true

    custom {
      fire: icon(flame, color: "#f97316")
      star: shelf.icon(star, pkg: lucide)
      hot: "💫"
      warn: text("!", color: "#ef4444")
      note: shelf.text("N", color: "#3b82f6")
    }
  }

  links {
    external_icons: true
    note_icons: false
    favicon_service: none
  }
}
"##,
        )
        .expect("full shelf.ctmt parses");
        let full_bindings = Bindings::for_document(&full, [vocab.clone()]);
        let full_errs = validate_ctmt_against_blueprint(&full, &bp_ast, &full_bindings);
        assert!(
            full_errs.is_empty(),
            "full shelf.ctmt validation errors: {full_errs:?}\n{text}"
        );

        let invalid = tomet_ast_parser::parse_data_document(
            r##"::kind(shelf)

unknown_top: 1

book {
  title: "ok"
  unknown_book: true
}

build {
  routing: invalid_mode
  search: bad_engine
}

ui {
  hero_chips: (
    (123, extra_chip_key: true)
  )
  infobox {
    enable: "not-a-bool"
    labels: ()
  }
  strings: ()
  markers {
    enable: "not-a-bool"
    custom {
      bad_ctor: shelf.unknown(flame)
      bad_tuple: (flame, color: "#f97316")
    }
  }
  links {
    favicon_service: yahoo
  }
}
"##,
        )
        .expect("invalid shelf.ctmt parses");
        let invalid_bindings = Bindings::for_document(&invalid, [vocab]);
        let invalid_errs = validate_ctmt_against_blueprint(&invalid, &bp_ast, &invalid_bindings);
        assert_eq!(
            invalid_errs.len(),
            10,
            "expected 10 validation errors, got: {invalid_errs:?}"
        );
    }

    #[test]
    fn blueprint_validates_repo_and_empty_shelf_ctmt() {
        let text = rendered();
        let bp_ast = tomet_ast_parser::parse_data_document(&text).expect("blueprint parses");
        let vocab = shelf_vocab();

        let repo_ctmt =
            tomet_ast_parser::parse_data_document(include_str!("../../../.config/shelf.ctmt"))
                .expect(".config/shelf.ctmt parses");
        let repo_bindings = Bindings::for_document(&repo_ctmt, [vocab.clone()]);
        let repo_errs = validate_ctmt_against_blueprint(&repo_ctmt, &bp_ast, &repo_bindings);
        assert!(
            repo_errs.is_empty(),
            ".config/shelf.ctmt validation errors: {repo_errs:?}\n{text}"
        );

        let empty = tomet_ast_parser::parse_data_document("::kind(shelf)\n")
            .expect("empty shelf.ctmt parses");
        let empty_bindings = Bindings::for_document(&empty, [vocab]);
        let empty_errs = validate_ctmt_against_blueprint(&empty, &bp_ast, &empty_bindings);
        assert!(
            empty_errs.is_empty(),
            "empty shelf.ctmt validation errors: {empty_errs:?}\n{text}"
        );
    }
}
