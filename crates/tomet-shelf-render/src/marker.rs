//! List marker processing: enhances `tomet-html`'s `<span class="tm-list-marker">`
//! into SVG icons (for checkboxes and task markers), custom text/emoji markers, or
//! clean badge pills (for timestamps, tags, and unmapped text).

use regex::Regex;
use std::sync::LazyLock;

use crate::html::escape_html;
use tomet_shelf_config::{MarkerEntryConfig, MarkersConfig};
use tomet_shelf_icons::IconRenderer;

fn is_lucide_icon(name: &str, renderer: Option<&dyn IconRenderer>) -> bool {
    if let Some(r) = renderer {
        return r.has_icon("lucide", name);
    }
    !name.is_empty()
        && name.chars().all(|c| c.is_ascii_lowercase() || c == '-')
        && !name.contains(':')
        && !name.chars().all(|c| c.is_ascii_digit())
}

static LI_MARKER_RE: LazyLock<Regex> = LazyLock::new(|| {
    // The trailing ` ?` swallows the one space `tomet-html` always emits
    // after `</span>` to separate the marker from the text that follows
    // it -- needed there as the plain-text default, but redundant once
    // the marker becomes an icon, text marker, or badge here:
    // `.tm-list-marker-icon`, `.tm-list-marker-text`, and `.tm-list-marker-badge`
    // already carry their own `margin-right` (`60-content.css`), so keeping
    // the literal space too doubles the gap.
    Regex::new(r#"(?s)<li([^>]*)>(\s*)<span class="tm-list-marker"([^>]*)>(.*?)</span> ?"#)
        .expect("valid regex for list item marker")
});

static DATA_MARKER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"data-marker="([^"]*)""#).expect("valid regex for data-marker"));

enum ResolvedMarker {
    Icon {
        icon: String,
        color: Option<String>,
        pkg: String,
        is_done: bool,
    },
    Text {
        text: String,
        color: Option<String>,
        is_done: bool,
    },
    Badge {
        html: String,
    },
}

fn extract_data_marker(attrs: &str) -> Option<&str> {
    DATA_MARKER_RE
        .captures(attrs)
        .and_then(|caps| caps.get(1))
        .map(|m| m.as_str())
}

fn strip_brackets(s: &str) -> &str {
    let s = s.trim();
    if s.starts_with('[') && s.ends_with(']') && s.len() >= 2 {
        &s[1..s.len() - 1]
    } else {
        s
    }
}

pub(crate) fn normalize_lucide_name(name: &str) -> &str {
    match name {
        "check-square" => "square-check",
        "minus-circle" => "circle-minus",
        "alert-triangle" => "triangle-alert",
        "help-circle" | "circle-help" => "circle-question-mark",
        "arrow-right-circle" => "circle-arrow-right",
        other => other,
    }
}

fn resolve_marker(
    raw_val: &str,
    content: &str,
    config: &MarkersConfig,
    icon_renderer: Option<&dyn IconRenderer>,
) -> ResolvedMarker {
    // When the feature is disabled, render everything as a clean pill badge.
    if !config.enable {
        let badge_content = if !content.trim().is_empty() {
            strip_brackets(content)
        } else {
            raw_val
        };
        return ResolvedMarker::Badge {
            html: badge_content.to_string(),
        };
    }

    // 1. Empty markers: `- ()` or `- ( )` -> square (todo checkbox)
    if raw_val.trim().is_empty() && (content.trim().is_empty() || content.trim() == "[ ]") {
        return ResolvedMarker::Icon {
            icon: "square".to_string(),
            color: None,
            pkg: "lucide".to_string(),
            is_done: false,
        };
    }

    let trimmed = raw_val.trim();

    // 2. Custom definitions from shelf.ctmt (ui.markers.custom)
    if let Some(entry) = config.custom.get(trimmed) {
        let is_done = trimmed.eq_ignore_ascii_case("x") || trimmed.eq_ignore_ascii_case("done");
        return match entry {
            MarkerEntryConfig::Icon { icon, color, pkg } => {
                let pkg = pkg.as_deref().unwrap_or("lucide");
                let icon_name = if pkg == "lucide" {
                    normalize_lucide_name(icon)
                } else {
                    icon.as_str()
                };
                ResolvedMarker::Icon {
                    icon: icon_name.to_string(),
                    color: color.clone(),
                    pkg: pkg.to_string(),
                    is_done,
                }
            }
            MarkerEntryConfig::Text { text, color } => ResolvedMarker::Text {
                text: text.clone(),
                color: color.clone(),
                is_done,
            },
        };
    }

    // 3. Built-in presets (Obsidian-style alternate checkboxes)
    match trimmed {
        "x" | "X" | "done" => {
            return ResolvedMarker::Icon {
                icon: "square-check".to_string(),
                color: Some("var(--marker-done-color, #22c55e)".to_string()),
                pkg: "lucide".to_string(),
                is_done: true,
            };
        }
        "/" | "wip" => {
            return ResolvedMarker::Icon {
                icon: "clock".to_string(),
                color: Some("#eab308".to_string()),
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        "-" | "canceled" | "cancel" => {
            return ResolvedMarker::Icon {
                icon: "circle-minus".to_string(),
                color: Some("var(--text-muted)".to_string()),
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        "!" | "important" => {
            return ResolvedMarker::Icon {
                icon: "triangle-alert".to_string(),
                color: Some("#ef4444".to_string()),
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        "?" | "question" => {
            return ResolvedMarker::Icon {
                icon: "circle-question-mark".to_string(),
                color: Some("#3b82f6".to_string()),
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        "i" | "info" => {
            return ResolvedMarker::Icon {
                icon: "info".to_string(),
                color: Some("#3b82f6".to_string()),
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        "*" | "star" => {
            return ResolvedMarker::Icon {
                icon: "star".to_string(),
                color: Some("#f59e0b".to_string()),
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        ">" | "forward" => {
            return ResolvedMarker::Icon {
                icon: "circle-arrow-right".to_string(),
                color: Some("var(--text-muted)".to_string()),
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        "todo" => {
            return ResolvedMarker::Icon {
                icon: "square".to_string(),
                color: None,
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
        _ => {}
    }

    // 4. Namespaced icon name: `lucide.name`
    if let Some(lucide_name) = trimmed.strip_prefix("lucide.") {
        let norm = normalize_lucide_name(lucide_name);
        if is_lucide_icon(norm, icon_renderer) || icon_renderer.is_none() {
            return ResolvedMarker::Icon {
                icon: norm.to_string(),
                color: None,
                pkg: "lucide".to_string(),
                is_done: false,
            };
        }
    }

    // 5. Bare icon name in Lucide sprite (e.g. `flame`, `bug`, `triangle-alert`, etc.)
    let norm = normalize_lucide_name(trimmed);
    if is_lucide_icon(norm, icon_renderer) {
        return ResolvedMarker::Icon {
            icon: norm.to_string(),
            color: None,
            pkg: "lucide".to_string(),
            is_done: false,
        };
    }

    // 6. Fallback: clean pill badge for timestamps, tags, numbers, or inline elements
    let badge_content = if !content.trim().is_empty() {
        strip_brackets(content)
    } else {
        trimmed
    };
    ResolvedMarker::Badge {
        html: badge_content.to_string(),
    }
}

fn add_class_to_attrs(attrs: &str, new_class: &str) -> String {
    if let Some(pos) = attrs.find("class=\"") {
        let insert_pos = pos + "class=\"".len();
        format!(
            "{}{new_class} {}",
            &attrs[..insert_pos],
            &attrs[insert_pos..]
        )
    } else {
        format!(" class=\"{new_class}\"{attrs}")
    }
}

fn format_marker_attr(raw_val: &str) -> String {
    if raw_val.is_empty() {
        String::new()
    } else {
        format!(" data-marker=\"{}\"", escape_html(raw_val))
    }
}

fn task_li_attrs(li_attrs: &str, is_done: bool, strikethrough: bool) -> String {
    let mut li_classes = vec!["tm-task-item"];
    if is_done {
        li_classes.push("tm-task-done");
        if strikethrough {
            li_classes.push("tm-strikethrough");
        }
    }
    add_class_to_attrs(li_attrs, &li_classes.join(" "))
}

fn format_task_marker_span(
    marker_class: &str,
    raw_val: &str,
    color: Option<&str>,
    is_done: bool,
    inner_html: &str,
) -> String {
    let done_marker_class = if is_done { " tm-marker-done" } else { "" };
    let style_attr = match color {
        Some(c) => format!(" style=\"--marker-color: {};\"", escape_html(c)),
        None => String::new(),
    };
    let safe_marker_attr = format_marker_attr(raw_val);
    format!(
        "<span class=\"tm-list-marker {marker_class}{done_marker_class}\"{safe_marker_attr}{style_attr}>{inner_html}</span>"
    )
}

fn render_icon_html(
    icon: &str,
    pkg: &str,
    base_path: &str,
    icon_renderer: Option<&dyn IconRenderer>,
) -> String {
    let fallback = || {
        let safe_icon = escape_html(icon);
        let safe_pkg = escape_html(pkg);
        format!(
            "<svg class=\"tm-doc-icon\" aria-hidden=\"true\"><use href=\"{base_path}/icons/{safe_pkg}.svg#{safe_icon}\"></use></svg>"
        )
    };

    if let Some(renderer) = icon_renderer {
        renderer
            .render_marker(icon, pkg, base_path)
            .unwrap_or_else(fallback)
    } else if let Some(renderer) = tomet_shelf_icons::default_icon_renderer() {
        renderer
            .render_marker(icon, pkg, base_path)
            .unwrap_or_else(fallback)
    } else {
        fallback()
    }
}

/// Enhances list markers in the rendered HTML:
/// - Replaces checkbox/icon markers with SVG icons or custom text markers (if `config.enable` is true)
/// - Replaces raw bracketed text markers `[xxx]` with pill badges
/// - Injects task item classes onto enclosing `<li>`s
pub fn enhance_list_markers(
    body_html: &str,
    config: &MarkersConfig,
    base_path: &str,
    icon_renderer: Option<&dyn IconRenderer>,
) -> String {
    LI_MARKER_RE
        .replace_all(body_html, |caps: &regex::Captures| {
            let li_attrs = &caps[1];
            let ws = &caps[2];
            let span_attrs = &caps[3];
            let span_content = &caps[4];

            let raw_val = extract_data_marker(span_attrs).unwrap_or("");
            let resolved = resolve_marker(raw_val, span_content, config, icon_renderer);

            match resolved {
                ResolvedMarker::Icon {
                    icon,
                    color,
                    pkg,
                    is_done,
                } => {
                    let new_li_attrs = task_li_attrs(li_attrs, is_done, config.strikethrough);
                    let icon_html = render_icon_html(&icon, &pkg, base_path, icon_renderer);
                    let span = format_task_marker_span(
                        "tm-list-marker-icon",
                        raw_val,
                        color.as_deref(),
                        is_done,
                        &icon_html,
                    );
                    format!("<li{new_li_attrs}>{ws}{span}")
                }
                ResolvedMarker::Text {
                    text,
                    color,
                    is_done,
                } => {
                    let new_li_attrs = task_li_attrs(li_attrs, is_done, config.strikethrough);
                    let safe_text = escape_html(&text);
                    let span = format_task_marker_span(
                        "tm-list-marker-text",
                        raw_val,
                        color.as_deref(),
                        is_done,
                        &safe_text,
                    );
                    format!("<li{new_li_attrs}>{ws}{span}")
                }
                ResolvedMarker::Badge { html } => {
                    let new_li_attrs = add_class_to_attrs(li_attrs, "tm-list-item-with-badge");
                    let safe_marker_attr = format_marker_attr(raw_val);

                    format!(
                        "<li{new_li_attrs}>{ws}<span class=\"tm-list-marker tm-list-marker-badge\"{safe_marker_attr}>{html}</span>"
                    )
                }
            }
        })
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use tomet_shelf_config::MarkerEntryConfig;

    fn enhance(html: &str, config: &MarkersConfig) -> String {
        enhance_list_markers(html, config, "", None)
    }

    #[test]
    fn marker_renders_with_base_path() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom: HashMap::new(),
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\"></span> todo item</li>\n</ul>";
        let out = enhance_list_markers(html, &config, "/my-repo", None);
        assert!(out.contains("<use href=\"/my-repo/icons/lucide.svg#square\"></use>"));
    }

    #[test]
    fn disabled_by_default_renders_all_markers_as_badges_without_icons_or_strikethrough() {
        let config = MarkersConfig::default();
        let html = "<ul>\n<li><span class=\"tm-list-marker\" data-marker=\"x\">[x]</span> task</li>\n<li><span class=\"tm-list-marker\" data-marker=\"12:01\">[12:01]</span> breakfast</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(
            !out.contains("<svg"),
            "must not contain svg icon when disabled"
        );
        assert!(!out.contains("tm-task-done"), "must not have done class");
        assert!(out.contains("<li class=\"tm-list-item-with-badge\">"));
        assert!(out.contains(
            "<span class=\"tm-list-marker tm-list-marker-badge\" data-marker=\"x\">x</span>"
        ));
        assert!(out.contains(
            "<span class=\"tm-list-marker tm-list-marker-badge\" data-marker=\"12:01\">12:01</span>"
        ));
    }

    #[test]
    fn enabled_renders_empty_marker_as_square_checkbox() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom: HashMap::new(),
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\"></span> todo item</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(out.contains("class=\"tm-task-item\""));
        assert!(out.contains("<use href=\"/icons/lucide.svg#square\"></use>"));
    }

    #[test]
    fn enabled_renders_x_as_done_checkbox_with_strikethrough() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom: HashMap::new(),
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\" data-marker=\"x\">[x]</span> completed task</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(out.contains("class=\"tm-task-item tm-task-done tm-strikethrough\""));
        assert!(out.contains("<use href=\"/icons/lucide.svg#square-check\"></use>"));
        assert!(out.contains("tm-marker-done"));
    }

    #[test]
    fn enabled_renders_done_without_strikethrough_when_disabled_in_config() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: false,
            custom: HashMap::new(),
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\" data-marker=\"x\">[x]</span> completed task</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(out.contains("class=\"tm-task-item tm-task-done\""));
        assert!(!out.contains("tm-strikethrough"));
        assert!(out.contains("<use href=\"/icons/lucide.svg#square-check\"></use>"));
    }

    #[test]
    fn enabled_renders_builtin_alternate_markers() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom: HashMap::new(),
        };
        let html = r#"<ul>
<li><span class="tm-list-marker" data-marker="/">[/]</span> in progress</li>
<li><span class="tm-list-marker" data-marker="-">[-]</span> canceled</li>
<li><span class="tm-list-marker" data-marker="!">!]</span> important</li>
<li><span class="tm-list-marker" data-marker="?">[?]</span> question</li>
<li><span class="tm-list-marker" data-marker="*">[*]</span> star</li>
</ul>"#;
        let out = enhance(html, &config);

        assert!(out.contains("<use href=\"/icons/lucide.svg#clock\"></use>"));
        assert!(out.contains("<use href=\"/icons/lucide.svg#circle-minus\"></use>"));
        assert!(out.contains("<use href=\"/icons/lucide.svg#triangle-alert\"></use>"));
        assert!(out.contains("<use href=\"/icons/lucide.svg#circle-question-mark\"></use>"));
        assert!(out.contains("<use href=\"/icons/lucide.svg#star\"></use>"));
    }

    #[test]
    fn enabled_supports_direct_lucide_icon_and_namespaced_icon() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom: HashMap::new(),
        };
        let html = r#"<ul>
<li><span class="tm-list-marker" data-marker="flame">[flame]</span> hot</li>
<li><span class="tm-list-marker" data-marker="lucide.bug">[lucide.bug]</span> bug</li>
</ul>"#;
        let out = enhance(html, &config);

        assert!(out.contains("<use href=\"/icons/lucide.svg#flame\"></use>"));
        assert!(out.contains("<use href=\"/icons/lucide.svg#bug\"></use>"));
    }

    #[test]
    fn unmapped_text_becomes_a_badge_even_when_enabled() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom: HashMap::new(),
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\" data-marker=\"12:01\">[12:01]</span> breakfast</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(!out.contains("<svg"));
        assert!(out.contains("<li class=\"tm-list-item-with-badge\">"));
        assert!(out.contains(
            "<span class=\"tm-list-marker tm-list-marker-badge\" data-marker=\"12:01\">12:01</span>"
        ));
    }

    #[test]
    fn custom_marker_overrides_builtin() {
        let mut custom = HashMap::new();
        custom.insert(
            "fire".to_string(),
            MarkerEntryConfig::Icon {
                icon: "flame".to_string(),
                color: Some("#f97316".to_string()),
                pkg: None,
            },
        );
        custom.insert(
            "gh".to_string(),
            MarkerEntryConfig::Icon {
                icon: "github".to_string(),
                color: None,
                pkg: Some("simple".to_string()),
            },
        );
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom,
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\" data-marker=\"fire\">[fire]</span> fire item</li>\n<li><span class=\"tm-list-marker\" data-marker=\"gh\">[gh]</span> repo</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(out.contains("<use href=\"/icons/lucide.svg#flame\"></use>"));
        assert!(out.contains("style=\"--marker-color: #f97316;\""));
        assert!(out.contains("<use href=\"/icons/simple.svg#github\"></use>"));
    }

    #[test]
    fn custom_text_markers_render_plain_and_colored_with_escaping() {
        let mut custom = HashMap::new();
        custom.insert(
            "hot".to_string(),
            MarkerEntryConfig::Text {
                text: "💫".to_string(),
                color: None,
            },
        );
        custom.insert(
            "warn".to_string(),
            MarkerEntryConfig::Text {
                text: "!".to_string(),
                color: Some("#ef4444".to_string()),
            },
        );
        custom.insert(
            "escaped".to_string(),
            MarkerEntryConfig::Text {
                text: "<&>".to_string(),
                color: None,
            },
        );
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom,
        };
        let html = concat!(
            "<ul>\n",
            "<li><span class=\"tm-list-marker\" data-marker=\"hot\">[hot]</span> trending</li>\n",
            "<li><span class=\"tm-list-marker\" data-marker=\"warn\">[warn]</span> warning</li>\n",
            "<li><span class=\"tm-list-marker\" data-marker=\"escaped\">[escaped]</span> safe</li>\n",
            "</ul>",
        );
        let out = enhance(html, &config);

        assert!(out.contains(
            "<li class=\"tm-task-item\"><span class=\"tm-list-marker tm-list-marker-text\" data-marker=\"hot\">💫</span>trending</li>"
        ));
        assert!(out.contains(
            "<li class=\"tm-task-item\"><span class=\"tm-list-marker tm-list-marker-text\" data-marker=\"warn\" style=\"--marker-color: #ef4444;\">!</span>warning</li>"
        ));
        assert!(out.contains(
            "<li class=\"tm-task-item\"><span class=\"tm-list-marker tm-list-marker-text\" data-marker=\"escaped\">&lt;&amp;&gt;</span>safe</li>"
        ));
    }

    /// `tomet-html` always emits one literal space after `</span>` to
    /// separate the marker from the text that follows -- needed there as
    /// the plain-text default, but redundant once the marker becomes an
    /// icon, text marker, or badge here, since all three already carry their own
    /// `margin-right` in `60-content.css`. Keeping the space too would
    /// double the visual gap.
    #[test]
    fn icon_marker_drops_the_redundant_trailing_space() {
        let mut custom = HashMap::new();
        custom.insert(
            "idea".to_string(),
            MarkerEntryConfig::Icon {
                icon: "lightbulb".to_string(),
                color: Some("#ffee00".to_string()),
                pkg: None,
            },
        );
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom,
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\" data-marker=\"idea\">[idea]</span> content</li>\n</ul>";
        let out = enhance(html, &config);
        assert!(
            out.contains("</span>content"),
            "expected no literal space between marker span and content, got: {out}"
        );
    }

    #[test]
    fn renders_badge_with_inline_elements() {
        let config = MarkersConfig::default();
        let html = "<ul>\n<li><span class=\"tm-list-marker\"><em>Important</em></span> content</li>\n<li><span class=\"tm-list-marker\"><a class=\"tm-url\" href=\"https://example.com\">Wiki</a></span> docs</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(out.contains(
            "<li class=\"tm-list-item-with-badge\"><span class=\"tm-list-marker tm-list-marker-badge\"><em>Important</em></span>content</li>"
        ));
        assert!(out.contains(
            "<li class=\"tm-list-item-with-badge\"><span class=\"tm-list-marker tm-list-marker-badge\"><a class=\"tm-url\" href=\"https://example.com\">Wiki</a></span>docs</li>"
        ));
    }

    #[test]
    fn enabled_renders_badge_with_inline_elements() {
        let config = MarkersConfig {
            enable: true,
            strikethrough: true,
            custom: HashMap::new(),
        };
        let html = "<ul>\n<li><span class=\"tm-list-marker\"><em>Important</em></span> content</li>\n<li><span class=\"tm-list-marker\"><a class=\"tm-url\" href=\"https://example.com\">Wiki</a></span> docs</li>\n</ul>";
        let out = enhance(html, &config);

        assert!(out.contains(
            "<li class=\"tm-list-item-with-badge\"><span class=\"tm-list-marker tm-list-marker-badge\"><em>Important</em></span>content</li>"
        ));
        assert!(out.contains(
            "<li class=\"tm-list-item-with-badge\"><span class=\"tm-list-marker tm-list-marker-badge\"><a class=\"tm-url\" href=\"https://example.com\">Wiki</a></span>docs</li>"
        ));
    }
}
