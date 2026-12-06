//! Theme metadata and CSS validation. Themes are CSS files that override the
//! design tokens declared in the apps' base stylesheet.

use cssparser::{Parser, ParserInput, Token};
use lightningcss::rules::CssRule;
use lightningcss::stylesheet::{ParserOptions, StyleSheet};
use serde::{Deserialize, Serialize};

use crate::error::ThemeError;

/// The default theme: Midnight felt, which is the base stylesheet itself.
pub const BUILTIN_THEME_SLUG: &str = "midnight-felt";
pub const BUILTIN_THEME_NAME: &str = "Midnight felt";

/// A theme that ships with the app. Its CSS is layered over the base
/// stylesheet like an uploaded theme's; Midnight felt's is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuiltinTheme {
    pub slug: &'static str,
    pub name: &'static str,
    pub css: &'static str,
}

/// In the order the Themes screen lists them.
pub const BUILTIN_THEMES: [BuiltinTheme; 3] = [
    BuiltinTheme {
        slug: BUILTIN_THEME_SLUG,
        name: BUILTIN_THEME_NAME,
        css: "",
    },
    BuiltinTheme {
        slug: "ocean",
        name: "Ocean",
        css: include_str!("../../../shared/theme/ocean.css"),
    },
    BuiltinTheme {
        slug: "daylight",
        name: "Daylight",
        css: include_str!("../../../shared/theme/daylight.css"),
    },
];

/// The built-in theme with this slug.
pub fn builtin(slug: &str) -> Option<&'static BuiltinTheme> {
    BUILTIN_THEMES.iter().find(|t| t.slug == slug)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeMeta {
    pub slug: String,
    pub name: String,
    pub author: Option<String>,
    pub builtin: bool,
}

/// Every built-in theme, Midnight felt first.
pub fn builtin_themes() -> Vec<ThemeMeta> {
    BUILTIN_THEMES
        .iter()
        .map(|t| ThemeMeta {
            slug: t.slug.to_string(),
            name: t.name.to_string(),
            author: None,
            builtin: true,
        })
        .collect()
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

const META_TAGS: [&str; 2] = ["@name", "@author"];

/// The text after `tag` up to the next known tag or the end of the line.
fn tag_value(comment: &str, tag: &str) -> Option<String> {
    let start = comment
        .match_indices(tag)
        .map(|(i, _)| i + tag.len())
        .find(|&end| !comment[end..].starts_with(|c: char| c.is_ascii_alphanumeric()))?;
    let rest = &comment[start..];
    let end = META_TAGS
        .iter()
        .filter_map(|t| rest.find(t))
        .chain(rest.find('\n'))
        .min()
        .unwrap_or(rest.len());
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

/// Reject CSS that does not parse, uses `@import`, or references anything other
/// than `data:` URLs and relative paths.
///
/// This is a friendly first check; the apps' Content-Security-Policy is the
/// real enforcement point. It works on decoded tokens rather than raw text so
/// that CSS escapes (`u\72l(`, `"\68ttps:"`) can't hide a URL, and it checks
/// every string as well as every `url()`, because `image-set("…")`, `src("…")`
/// and `var()` substitution can all turn a plain string into a fetch.
pub fn validate_css(css: &str) -> Result<(), ThemeError> {
    // Previews inline the CSS in a <style> element; never let it close one.
    if css.to_ascii_lowercase().contains("</style") {
        return Err(ThemeError::ClosesStyleElement);
    }
    let sheet = StyleSheet::parse(css, ParserOptions::default()).map_err(|e| {
        let message = e.kind.to_string();
        ThemeError::Parse(match e.loc {
            Some(loc) => format!("{message} (line {}, column {})", loc.line + 1, loc.column),
            None => message,
        })
    })?;
    if sheet
        .rules
        .0
        .iter()
        .any(|rule| matches!(rule, CssRule::Import(_)))
    {
        return Err(ThemeError::ForbiddenImport);
    }
    let mut input = ParserInput::new(css);
    let mut parser = Parser::new(&mut input);
    let mut found = None;
    scan_tokens(&mut parser, &mut found);
    match found {
        Some(url) => Err(ThemeError::RemoteUrl(url)),
        None => Ok(()),
    }
}

/// Walk every token, descending into blocks and functions, and record the first
/// URL-like value that isn't allowed.
fn scan_tokens(parser: &mut Parser<'_, '_>, found: &mut Option<String>) {
    while found.is_none() {
        let Ok(token) = parser.next_including_whitespace_and_comments() else {
            return;
        };
        match token.clone() {
            Token::UnquotedUrl(value) | Token::QuotedString(value) | Token::BadUrl(value) => {
                if !is_allowed_reference(&value) {
                    *found = Some(value.to_string());
                }
            }
            Token::Function(_)
            | Token::ParenthesisBlock
            | Token::SquareBracketBlock
            | Token::CurlyBracketBlock => {
                let _ = parser.parse_nested_block(|nested| {
                    scan_tokens(nested, found);
                    Ok::<(), cssparser::ParseError<'_, ()>>(())
                });
            }
            _ => {}
        }
    }
}

/// Allowlist: `data:` URLs and relative paths. Normalized the way a browser's
/// URL parser would (trim C0/space, drop tab/CR/LF, `\` → `/`) before checking.
fn is_allowed_reference(raw: &str) -> bool {
    let value: String = raw
        .trim_matches(|c: char| c <= ' ')
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .map(|c| if c == '\\' { '/' } else { c })
        .collect();
    if value.starts_with("//") {
        return false;
    }
    match scheme(&value) {
        Some(scheme) => scheme.eq_ignore_ascii_case("data"),
        None => true,
    }
}

/// The URL scheme, if `value` starts with one (`letter (letter|digit|+|-|.)* ":"`).
fn scheme(value: &str) -> Option<&str> {
    let colon = value.find(':')?;
    let candidate = &value[..colon];
    let mut chars = candidate.chars();
    let first = chars.next()?;
    (first.is_ascii_alphabetic()
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')))
    .then_some(candidate)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn built_in_themes_are_valid_and_named_by_their_headers() {
        assert_eq!(BUILTIN_THEMES[0].slug, BUILTIN_THEME_SLUG);
        for theme in BUILTIN_THEMES {
            validate_css(theme.css).unwrap_or_else(|e| panic!("{}: {e}", theme.slug));
            assert_eq!(slugify(theme.name), theme.slug);
            if !theme.css.is_empty() {
                assert_eq!(parse_meta(theme.css).0.as_deref(), Some(theme.name));
            }
        }
        assert_eq!(builtin("ocean").map(|t| t.name), Some("Ocean"));
        assert!(builtin("harbor").is_none());
        assert_eq!(builtin_themes().len(), BUILTIN_THEMES.len());
    }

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
    fn rejects_escaped_and_disguised_remote_urls() {
        let bypasses = [
            r":root{--x:u\72l(https://e.com/a)}",
            r#":root{--x:url("\68ttps://e.com/a")}"#,
            r":root{--x:url(\68ttps://e.com/a)}",
            r#":root{--x:url(" https://e.com/a")}"#,
            r#":root{--x:url("ht\9tps://e.com/a")}"#,
            r#":root{--x:url("\\\\e.com/a")}"#,
            r#":root{--x:url("/\\e.com/a")}"#,
            r#"body{background-image:image-set("https://e.com/a" 1x)}"#,
            r#"body{background-image:-webkit-image-set("https://e.com/a" 1x)}"#,
            r#":root{--x:"https://e.com/a"}"#,
            r#"@font-face{font-family:X;src:url(HTTPS://E.COM/F.WOFF2)}"#,
            r":root{--x:url(ftp://e.com/a)}",
            r":root{--x:url(file:///etc/passwd)}",
            r":root{--x:url(blob:https://e.com/a)}",
        ];
        for css in bypasses {
            assert!(
                matches!(validate_css(css), Err(ThemeError::RemoteUrl(_))),
                "should reject: {css}"
            );
        }
    }

    #[test]
    fn allows_local_resources_and_ordinary_strings() {
        validate_css(r#":root{--font-body:"Segoe UI", sans-serif}"#).unwrap();
        validate_css(r#":root{--bg-image:url("felt.png")}"#).unwrap();
        validate_css(r#":root{--bg-image:url("./img/felt.png")}"#).unwrap();
        validate_css(r#":root{--bg-image:url("data:image/svg+xml;utf8,<svg/>")}"#).unwrap();
    }

    #[test]
    fn parse_errors_use_one_based_lines() {
        let Err(ThemeError::Parse(msg)) = validate_css("a{}\nthis is not css") else {
            panic!("expected a parse error")
        };
        assert!(msg.contains("line 2"), "{msg}");
    }

    #[test]
    fn meta_values_may_contain_at_signs() {
        let css = "/* @name Ocean @author jason@example.com */";
        assert_eq!(
            parse_meta(css),
            (Some("Ocean".into()), Some("jason@example.com".into()))
        );
        assert_eq!(parse_meta("/* @names Nope */"), (None, None));
    }

    #[test]
    fn rejects_css_that_could_close_a_style_element() {
        for css in [
            "/* </style><script>alert(1)</script> */ :root{}",
            r#":root{--x:"</StYle><meta http-equiv=refresh content='0;url=x'>"}"#,
        ] {
            assert_eq!(
                validate_css(css),
                Err(ThemeError::ClosesStyleElement),
                "{css}"
            );
        }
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
