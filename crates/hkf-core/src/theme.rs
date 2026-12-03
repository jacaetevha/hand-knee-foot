//! Theme metadata and CSS validation. Themes are CSS files that override the
//! design tokens declared in the apps' base stylesheet.

use lightningcss::rules::CssRule;
use lightningcss::stylesheet::{ParserOptions, StyleSheet};
use serde::{Deserialize, Serialize};

use crate::error::ThemeError;

pub const BUILTIN_THEME_SLUG: &str = "midnight-felt";
pub const BUILTIN_THEME_NAME: &str = "Midnight felt";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeMeta {
    pub slug: String,
    pub name: String,
    pub author: Option<String>,
    pub builtin: bool,
}

pub fn builtin_theme() -> ThemeMeta {
    ThemeMeta {
        slug: BUILTIN_THEME_SLUG.to_string(),
        name: BUILTIN_THEME_NAME.to_string(),
        author: None,
        builtin: true,
    }
}

/// `(name, author)` from the first comment, e.g. `/* @name Ocean  @author Jason */`.
pub fn parse_meta(css: &str) -> (Option<String>, Option<String>) {
    let Some(start) = css.find("/*") else {
        return (None, None);
    };
    let body = &css[start + 2..];
    let comment = body.find("*/").map_or(body, |end| &body[..end]);
    (tag_value(comment, "@name"), tag_value(comment, "@author"))
}

fn tag_value(comment: &str, tag: &str) -> Option<String> {
    let rest = &comment[comment.find(tag)? + tag.len()..];
    let end = rest.find(['@', '\n']).unwrap_or(rest.len());
    let value = rest[..end].trim().trim_end_matches('*').trim();
    (!value.is_empty()).then(|| value.to_string())
}

/// Lowercase ASCII letters, digits and single dashes; "theme" if nothing is left.
pub fn slugify(name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "theme".to_string()
    } else {
        slug.to_string()
    }
}

/// Reject CSS that does not parse, uses `@import`, or loads remote resources.
pub fn validate_css(css: &str) -> Result<(), ThemeError> {
    let sheet = StyleSheet::parse(css, ParserOptions::default())
        .map_err(|e| ThemeError::Parse(e.to_string()))?;
    if sheet
        .rules
        .0
        .iter()
        .any(|rule| matches!(rule, CssRule::Import(_)))
    {
        return Err(ThemeError::ForbiddenImport);
    }
    if let Some(url) = find_remote_url(css) {
        return Err(ThemeError::RemoteUrl(url));
    }
    Ok(())
}

fn find_remote_url(css: &str) -> Option<String> {
    let lower = css.to_ascii_lowercase();
    lower.match_indices("url(").find_map(|(i, _)| {
        let rest = lower[i + 4..].trim_start().trim_start_matches(['"', '\'']);
        let remote =
            rest.starts_with("http:") || rest.starts_with("https:") || rest.starts_with("//");
        remote.then(|| {
            let end = rest.find([')', '"', '\'', ' ']).unwrap_or(rest.len());
            rest[..end].to_string()
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_from_one_line_header() {
        let css = "/* @name Ocean  @author Jason */\n:root { --bg: #001; }";
        assert_eq!(
            parse_meta(css),
            (Some("Ocean".into()), Some("Jason".into()))
        );
    }

    #[test]
    fn meta_from_multi_line_header() {
        let css = "/*\n * @name Ocean Breeze\n * @author Kim\n */\n:root{}";
        assert_eq!(
            parse_meta(css),
            (Some("Ocean Breeze".into()), Some("Kim".into()))
        );
    }

    #[test]
    fn meta_missing() {
        assert_eq!(parse_meta(":root { --bg: #000; }"), (None, None));
        assert_eq!(parse_meta("/* just a comment */"), (None, None));
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Ocean Breeze!"), "ocean-breeze");
        assert_eq!(slugify("  --Neon  Glass-- "), "neon-glass");
        assert_eq!(slugify("!!!"), "theme");
    }

    #[test]
    fn accepts_token_overrides() {
        validate_css(":root { --bg: #000; --accent: gold; }").unwrap();
        validate_css(":root { --bg-image: url(data:image/png;base64,AAAA); }").unwrap();
    }

    #[test]
    fn rejects_unparseable_css() {
        assert!(matches!(
            validate_css("this is not css"),
            Err(ThemeError::Parse(_))
        ));
    }

    #[test]
    fn rejects_imports() {
        assert_eq!(
            validate_css("@import url(foo.css); :root{}"),
            Err(ThemeError::ForbiddenImport)
        );
    }

    #[test]
    fn rejects_remote_urls() {
        let err = validate_css(r#":root { --bg-image: url("https://example.com/x.png"); }"#);
        assert_eq!(
            err,
            Err(ThemeError::RemoteUrl("https://example.com/x.png".into()))
        );
        assert!(validate_css(":root { --bg-image: url( //cdn.test/x.png ); }").is_err());
    }
}
