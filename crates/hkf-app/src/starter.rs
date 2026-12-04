//! "Start a theme file": every design token the base stylesheet declares,
//! set to the values of the theme in use, as a theme file to edit and upload.

/// A starter theme. `base_css` is the base stylesheet; its first `:root`
/// block is copied line by line, comments and grouping included, with each
/// token's value replaced by the one `theme_css` sets (if any). Tokens the
/// theme adds that the base lacks are listed at the end.
pub fn starter_theme(base_css: &str, theme_css: &str, theme_name: &str) -> String {
    let overrides = root_tokens(theme_css);
    let mut out = format!(
        "/* @name My theme  @author You */\n\
         /*\n \
         * Started from {theme_name}. Every design token is listed with its\n \
         * current value: change what you like, delete the lines you don't\n \
         * change (they keep the Midnight felt value), then upload this file\n \
         * from Themes. A light theme keeps --color-scheme: light.\n \
         */\n\n:root {{\n"
    );
    let mut seen = Vec::new();
    for line in base_root_lines(base_css) {
        let trimmed = line.trim();
        if let Some((name, value)) = token_line(trimmed) {
            let value = overrides
                .iter()
                .rev()
                .find(|(n, _)| n == name)
                .map_or(value, |(_, v)| v.as_str());
            out.push_str(&format!("  {name}: {value};\n"));
            seen.push(name.to_string());
        } else if trimmed.is_empty() || trimmed.starts_with("/*") || trimmed.starts_with('*') {
            out.push_str(&format!("  {trimmed}\n"));
        }
        // Anything else (e.g. `color-scheme: var(--color-scheme)`) is the
        // base's own wiring, not a token.
    }
    // In first-seen order, each with its last value.
    let mut extra: Vec<(&str, &str)> = Vec::new();
    for (name, value) in &overrides {
        if seen.contains(name) {
            continue;
        }
        match extra.iter_mut().find(|(n, _)| n == name) {
            Some(entry) => entry.1 = value,
            None => extra.push((name, value)),
        }
    }
    if !extra.is_empty() {
        out.push_str(&format!("\n  /* Also set by {theme_name} */\n"));
        for (name, value) in extra {
            out.push_str(&format!("  {name}: {value};\n"));
        }
    }
    out.push_str("}\n");
    out
}

/// The lines inside the base stylesheet's first `:root { … }`. The base is
/// ours: one declaration per line.
fn base_root_lines(base_css: &str) -> Vec<&str> {
    let mut lines = base_css
        .lines()
        .skip_while(|l| !l.trim_start().starts_with(":root"));
    lines.next();
    lines.take_while(|l| l.trim() != "}").collect()
}

/// `--name: value;` on one line.
fn token_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("--")?;
    let (name, value) = rest.split_once(':')?;
    let value = value.trim().strip_suffix(';')?.trim();
    Some((&line[..name.len() + 2], value))
}

/// Custom properties declared in `:root` rules of any (uploaded) theme, in
/// order. Tolerant of comments, strings and nested brackets in values, such
/// as `url("data:…;base64,…")`.
fn root_tokens(css: &str) -> Vec<(String, String)> {
    let css = strip_comments(css);
    let mut tokens = Vec::new();
    let mut rest = css.as_str();
    while let Some(open) = rest.find('{') {
        let selector = rest[..open].rsplit('}').next().unwrap_or("").trim();
        let body_start = open + 1;
        let Some(close) = matching_brace(&rest[body_start..]) else {
            break;
        };
        let body = &rest[body_start..body_start + close];
        if selector == ":root" {
            for decl in split_top_level(body, ';') {
                if let Some((name, value)) = decl.split_once(':') {
                    let name = name.trim();
                    let value = value.split_whitespace().collect::<Vec<_>>().join(" ");
                    if name.starts_with("--") && !value.is_empty() {
                        tokens.push((name.to_string(), value));
                    }
                }
            }
        }
        rest = &rest[body_start + close + 1..];
    }
    tokens
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut chars = css.chars().peekable();
    let mut quote = None;
    while let Some(c) = chars.next() {
        match quote {
            Some(q) => {
                out.push(c);
                if c == '\\' {
                    if let Some(next) = chars.next() {
                        out.push(next);
                    }
                } else if c == q {
                    quote = None;
                }
            }
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                out.push(c);
            }
            None if c == '/' && chars.peek() == Some(&'*') => {
                chars.next();
                let mut prev = ' ';
                for c in chars.by_ref() {
                    if prev == '*' && c == '/' {
                        break;
                    }
                    prev = c;
                }
            }
            None => out.push(c),
        }
    }
    out
}

/// Byte offset of the `}` closing a block whose body starts at `body[0]`.
fn matching_brace(body: &str) -> Option<usize> {
    let mut depth = 0usize;
    let mut quote = None;
    let mut escaped = false;
    for (i, c) in body.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '{' => depth += 1,
            '}' if depth == 0 => return Some(i),
            '}' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// Split on `sep` outside quotes and brackets.
fn split_top_level(text: &str, sep: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut quote = None;
    let mut escaped = false;
    let mut start = 0;
    for (i, c) in text.char_indices() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' => quote = Some(c),
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth -= 1,
            c if c == sep && depth == 0 => {
                parts.push(&text[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "/* @name Base */\n:root {\n  --color-scheme: dark;\n  color-scheme: var(--color-scheme);\n  /* Surfaces */\n  --bg: #000;\n  --font-body: \"Inter\", sans-serif;\n\n  --radius: 14px;\n}\n\nbody { color: red; }\n";

    #[test]
    fn every_base_token_with_the_themes_values() {
        let theme = "/* @name Sea; not a decl */ :root { --bg: #0d1b2a; --radius:\n 4px; }\n\
                     .x { --bg: #fff; } :root { --radius: 6px; --glow: url(\"data:image/svg+xml;utf8,<svg/>\"); }";
        let out = starter_theme(BASE, theme, "Sea");
        assert!(out.starts_with("/* @name My theme"), "{out}");
        assert!(out.contains("Started from Sea."), "{out}");
        assert!(out.contains("  --color-scheme: dark;\n"), "{out}");
        assert!(!out.contains("color-scheme: var"), "{out}");
        assert!(
            out.contains("  /* Surfaces */\n  --bg: #0d1b2a;\n"),
            "{out}"
        );
        assert!(
            out.contains("  --font-body: \"Inter\", sans-serif;\n"),
            "{out}"
        );
        assert!(
            out.contains("  --radius: 6px;\n"),
            "the later :root wins: {out}"
        );
        assert!(
            out.contains(
                "/* Also set by Sea */\n  --glow: url(\"data:image/svg+xml;utf8,<svg/>\");\n"
            ),
            "{out}"
        );
        assert!(!out.contains("color: red"), "{out}");
        assert!(out.ends_with("}\n"), "{out}");
    }

    #[test]
    fn midnight_felt_is_the_base_as_it_is() {
        let out = starter_theme(BASE, "", "Midnight felt");
        assert!(
            out.contains("  --bg: #000;\n") && !out.contains("Also set by"),
            "{out}"
        );
    }
}
