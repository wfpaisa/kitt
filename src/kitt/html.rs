//! Convierte el HTML del portapapeles en texto con las listas numeradas como «1. …».
//! Es un lector mínimo: solo le importan los bloques, las listas y las entidades.

pub fn has_list(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("<li") && (lower.contains("<ol") || lower.contains("<ul"))
}

const BLOCKS: &[&str] = &[
    "p",
    "div",
    "br",
    "hr",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "ul",
    "ol",
    "li",
    "tr",
    "table",
    "blockquote",
    "pre",
    "section",
    "article",
    "header",
    "footer",
    "dt",
    "dd",
    "figure",
];
const SKIP: &[&str] = &["script", "style", "head", "template", "title"];

struct List {
    ordered: bool,
    next: i64,
}

pub fn to_text(html: &str) -> String {
    let mut out = String::new();
    let mut lists: Vec<List> = Vec::new();
    let mut skip: Option<String> = None;
    let mut pre = 0usize;
    let mut marker = usize::MAX;
    let mut rest = html;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |i| &after[i + 3..]);
            continue;
        }
        if rest.starts_with('<') {
            let end = rest.find('>').unwrap_or(rest.len() - 1);
            let tag = &rest[1..end];
            rest = &rest[end + 1..];
            let closing = tag.starts_with('/');
            let body = tag.trim_start_matches('/');
            let name: String = body
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect::<String>()
                .to_ascii_lowercase();
            if let Some(skipped) = &skip {
                if closing && name == *skipped {
                    skip = None;
                }
                continue;
            }
            if !closing && SKIP.contains(&name.as_str()) && !body.ends_with('/') {
                skip = Some(name);
                continue;
            }
            // Un <p> dentro de un <li> no separa el número de su texto.
            if BLOCKS.contains(&name.as_str()) && out.len() != marker {
                newline(&mut out);
            } else if matches!(name.as_str(), "td" | "th") {
                out.push(' ');
            }
            match (name.as_str(), closing) {
                ("ol", false) => lists.push(List {
                    ordered: true,
                    next: attribute(body, "start")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(1),
                }),
                ("ul", false) => lists.push(List {
                    ordered: false,
                    next: 1,
                }),
                ("ol" | "ul", true) => {
                    lists.pop();
                }
                ("li", false) => {
                    if let Some(list) = lists.last_mut() {
                        if let Some(value) = attribute(body, "value").and_then(|v| v.parse().ok()) {
                            list.next = value;
                        }
                        if list.ordered {
                            out.push_str(&format!("{}. ", list.next));
                            list.next += 1;
                        } else {
                            out.push_str("- ");
                        }
                        marker = out.len();
                    }
                }
                ("pre", false) => pre += 1,
                ("pre", true) => pre = pre.saturating_sub(1),
                _ => {}
            }
            continue;
        }
        let end = rest.find('<').unwrap_or(rest.len());
        let chunk = decode(&rest[..end]);
        rest = &rest[end..];
        if skip.is_some() {
            continue;
        }
        if pre > 0 {
            out.push_str(&chunk);
        } else {
            for (i, word) in chunk.split_whitespace().enumerate() {
                let starts_space = i == 0 && chunk.starts_with(char::is_whitespace);
                if (i > 0 || starts_space) && !out.ends_with([' ', '\n']) && !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(word);
            }
            if chunk.ends_with(char::is_whitespace) && !chunk.trim().is_empty() {
                out.push(' ');
            }
        }
    }
    out.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn newline(out: &mut String) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push('\n');
    }
}

fn attribute(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find(name) {
        let at = from + found;
        from = at + name.len();
        let before_ok = at == 0 || lower.as_bytes()[at - 1].is_ascii_whitespace();
        let after = lower[from..].trim_start();
        if !before_ok || !after.starts_with('=') {
            continue;
        }
        let offset = tag.len() - after.len() + 1;
        let value = tag[offset..].trim_start();
        let value = match value.chars().next() {
            Some(q @ ('"' | '\'')) => value[1..].split(q).next().unwrap_or(""),
            _ => value
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or(""),
        };
        return Some(value.trim().to_owned());
    }
    None
}

fn decode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest[..rest.len().min(12)].find(';') else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            _ => entity
                .strip_prefix("#x")
                .or_else(|| entity.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| entity.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match decoded {
            Some(c) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{has_list, to_text};

    #[test]
    fn lista_numerada_del_chat() {
        let html = r#"<ol dir="ltr" start="1"><li>Comprar pan.</li><li>Llamar a mamá.</li><li>Pagar la luz.</li></ol>"#;
        assert!(has_list(html));
        assert_eq!(
            to_text(html),
            "1. Comprar pan.\n2. Llamar a mamá.\n3. Pagar la luz."
        );
    }

    #[test]
    fn inicio_viñetas_y_anidadas() {
        let html = "<p>Pasos:</p><ol start=\"3\"><li><p>Abrir</p><ul><li>uno</li><li>dos</li></ul></li><li>Cerrar</li></ol>";
        assert_eq!(to_text(html), "Pasos:\n3. Abrir\n- uno\n- dos\n4. Cerrar");
    }

    #[test]
    fn entidades_estilos_y_espacios() {
        let html = "<html><head><style>p{}</style></head><body><!-- x --><p>Tom &amp; Jerry&nbsp;<b>dicen</b>   &#191;hola&#x3F;</p><br>fin</body></html>";
        assert_eq!(to_text(html), "Tom & Jerry dicen ¿hola?\nfin");
        assert!(!has_list(html));
    }
}
