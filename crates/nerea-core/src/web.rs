//! Reading one web page as text: a single GET, no shell.
//!
//! `fetch` accepts http and https only, refuses pages that are not text and
//! stops a body past one mebibyte. HTML is reduced to readable text so a blog
//! post does not arrive as tags and scripts.

use std::time::Duration;

use futures::StreamExt;

/// The most we download before giving up: one page, not a dataset.
const MAX_BYTES: usize = 1024 * 1024;
/// The most text she gets back from one page; the turn budget clips further.
const MAX_TEXT_CHARS: usize = 40_000;

/// Downloads one URL and returns its readable text.
pub async fn fetch(url: &str) -> Result<String, String> {
    let trimmed = url.trim();
    let parsed =
        reqwest::Url::parse(trimmed).map_err(|err| format!("la URL no es válida: {err}"))?;
    match parsed.scheme() {
        "http" | "https" => {}
        other => return Err(format!("solo leo http o https, no «{other}»")),
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(25))
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(concat!("nerea/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|err| format!("no pude preparar la pedida: {err}"))?;

    let response = client
        .get(parsed)
        .send()
        .await
        .map_err(|err| format!("no pude leer {trimmed}: {err}"))?;
    let status = response.status();
    if !status.is_success() {
        return Err(format!("{trimmed} respondió {status}"));
    }

    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_lowercase();
    let essence = content_type.split(';').next().unwrap_or_default().trim().to_owned();

    let mut stream = response.bytes_stream();
    let mut body: Vec<u8> = Vec::new();
    let mut truncated = false;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|err| format!("corté la lectura de {trimmed}: {err}"))?;
        if body.len() + chunk.len() > MAX_BYTES {
            let take = MAX_BYTES.saturating_sub(body.len());
            body.extend_from_slice(&chunk[..take]);
            truncated = true;
            break;
        }
        body.extend_from_slice(&chunk);
    }

    if body.contains(&0) {
        return Err(format!("{trimmed} devolvió contenido binario: no lo puedo leer como texto"));
    }

    let looks_html = content_type.contains("html");
    let is_text = looks_html
        || essence.is_empty()
        || essence.starts_with("text/")
        || essence.contains("json")
        || essence.contains("javascript")
        || (essence.contains("xml")
            && !essence.starts_with("image/")
            && !essence.starts_with("audio/")
            && !essence.starts_with("video/"));
    if !is_text {
        return Err(format!("{trimmed} devolvió «{essence}», que no es texto"));
    }

    let raw = String::from_utf8_lossy(&body).into_owned();
    let is_html = looks_html || (essence.is_empty() && raw.trim_start().starts_with('<'));
    let readable = if is_html { html_to_text(&raw) } else { raw.trim().to_owned() };

    if readable.is_empty() {
        return Ok(format!("{trimmed} no tiene texto para leer."));
    }

    let mut out = format!("# {trimmed}\n{readable}");
    if truncated {
        out.push_str("\n\n[recortado: la página era más grande que el límite de lectura]");
    }
    Ok(cap_text(out, MAX_TEXT_CHARS))
}

fn cap_text(text: String, max: usize) -> String {
    if text.chars().count() <= max {
        return text;
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}\n\n[recortado: la página era más larga que el límite de lectura]")
}

/// Keeps the words, drops the tags, scripts and styles, and decodes entities.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0usize;

    while i < bytes.len() {
        if bytes[i] == b'<' {
            if html[i..].starts_with("<!--") {
                if let Some(pos) = html[i + 4..].find("-->") {
                    i = i + 4 + pos + 3;
                    continue;
                }
                break;
            }

            let Some(end) = find_tag_end(html, i) else {
                break;
            };
            let inner = html[i + 1..end].trim();

            let closing = inner.starts_with('/');
            let tag = inner
                .trim_start_matches('/')
                .split(|character: char| character.is_whitespace() || character == '/')
                .next()
                .unwrap_or_default()
                .to_ascii_lowercase();

            if !closing
                && matches!(tag.as_str(), "script" | "style" | "noscript" | "svg" | "template")
            {
                let closing_tag = format!("</{tag}");
                if let Some(pos) = find_ignore_case(&html[end + 1..], &closing_tag) {
                    let after = end + 1 + pos;
                    i = html[after..].find('>').map(|offset| after + offset + 1).unwrap_or(bytes.len());
                } else {
                    i = bytes.len();
                }
                continue;
            }

            if matches!(
                tag.as_str(),
                "p" | "div"
                    | "br"
                    | "hr"
                    | "li"
                    | "tr"
                    | "section"
                    | "article"
                    | "header"
                    | "footer"
                    | "h1"
                    | "h2"
                    | "h3"
                    | "h4"
                    | "h5"
                    | "h6"
                    | "blockquote"
                    | "pre"
                    | "title"
            ) {
                out.push('\n');
            }
            i = end + 1;
            continue;
        }

        if bytes[i] == b'&'
            && let Some(semi) = html[i + 1..].find(';').filter(|offset| *offset <= 12)
        {
            let name = &html[i + 1..i + 1 + semi];
            if let Some(decoded) = decode_entity(name) {
                out.push(decoded);
                i = i + semi + 2;
                continue;
            }
        }

        let character = html[i..].chars().next().unwrap_or_default();
        out.push(character);
        i += character.len_utf8();
    }

    tidy_text(&out)
}

/// The closing `>` of a tag, ignoring `>` inside quoted attribute values.
/// A quote only opens a value right after `=`, so an unquoted apostrophe like
/// `title=it's` cannot swallow the rest of the page.
fn find_tag_end(html: &str, start: usize) -> Option<usize> {
    let bytes = html.as_bytes();
    let mut quote: Option<u8> = None;
    let mut i = start + 1;
    let mut after_equals = false;
    while i < bytes.len() {
        let byte = bytes[i];
        match quote {
            Some(open) => {
                if byte == open {
                    quote = None;
                }
            }
            None => {
                if (byte == b'\'' || byte == b'"') && after_equals {
                    quote = Some(byte);
                } else if byte == b'>' {
                    return Some(i);
                }
            }
        }
        if quote.is_none() {
            after_equals = match byte {
                b'=' => true,
                b if b.is_ascii_whitespace() => after_equals,
                _ => false,
            };
        }
        i += 1;
    }
    None
}

fn find_ignore_case(haystack: &str, needle: &str) -> Option<usize> {
    let haystack = haystack.as_bytes();
    let needle = needle.as_bytes();
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|window| window.eq_ignore_ascii_case(needle))
}

fn decode_entity(name: &str) -> Option<char> {
    let named = match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        "mdash" => Some('—'),
        "ndash" => Some('–'),
        "hellip" => Some('…'),
        "laquo" => Some('«'),
        "raquo" => Some('»'),
        "lsquo" => Some('‘'),
        "rsquo" => Some('’'),
        "ldquo" => Some('“'),
        "rdquo" => Some('”'),
        "copy" => Some('©'),
        "eacute" => Some('é'),
        "aacute" => Some('á'),
        "iacute" => Some('í'),
        "oacute" => Some('ó'),
        "uacute" => Some('ú'),
        "ntilde" => Some('ñ'),
        "uuml" => Some('ü'),
        "Eacute" => Some('É'),
        "Aacute" => Some('Á'),
        "Iacute" => Some('Í'),
        "Oacute" => Some('Ó'),
        "Uacute" => Some('Ú'),
        "Ntilde" => Some('Ñ'),
        "Uuml" => Some('Ü'),
        "iexcl" => Some('¡'),
        "iquest" => Some('¿'),
        "euro" => Some('€'),
        "deg" => Some('°'),
        _ => None,
    };
    if named.is_some() {
        return named;
    }

    let rest = name.strip_prefix('#')?;
    let code = if let Some(hex) = rest.strip_prefix('x').or_else(|| rest.strip_prefix('X')) {
        u32::from_str_radix(hex, 16).ok()
    } else {
        rest.parse::<u32>().ok()
    }?;
    char::from_u32(code)
}

fn tidy_text(text: &str) -> String {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let line = raw.split_whitespace().collect::<Vec<_>>().join(" ");
        if line.is_empty() {
            if lines.last().is_some_and(|last| !last.is_empty()) {
                lines.push(String::new());
            }
        } else {
            lines.push(line);
        }
    }
    while lines.first().is_some_and(|line| line.is_empty()) {
        lines.remove(0);
    }
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[test]
    fn html_keeps_the_text_and_drops_scripts_and_styles() {
        let html = r#"<!DOCTYPE html><html><head><title>Nerea</title><style>.x{color:red}</style>
            </head><body><h1>Hola mundo</h1><p>Un párrafo &amp; más</p>
            <script>alert('no')</script><noscript>oculto</noscript></body></html>"#;

        let text = html_to_text(html);

        assert!(text.contains("Hola mundo"), "{text}");
        assert!(text.contains("Un párrafo & más"), "{text}");
        assert!(!text.contains("alert"), "{text}");
        assert!(!text.contains("color:red"), "{text}");
        assert!(!text.contains("oculto"), "{text}");
        assert!(!text.contains("<h1>"), "{text}");
    }

    #[test]
    fn entities_and_comments_do_not_reach_the_text() {
        let html = "antes <!-- comentario --> despu&eacute;s &#39;ok&#x27; &lt;fin&gt;";
        let text = html_to_text(html);

        assert!(text.contains("antes"), "{text}");
        assert!(text.contains("después"), "{text}");
        assert!(!text.contains("comentario"), "{text}");
        assert!(text.contains("'ok'"), "{text}");
        assert!(text.contains("<fin>"), "{text}");
    }

    #[test]
    fn a_greater_than_inside_an_attribute_does_not_end_the_tag() {
        let html = r#"<a title="a>b">link</a><p>después</p>"#;
        let text = html_to_text(html);

        assert!(text.contains("link"), "{text}");
        assert!(text.contains("después"), "{text}");
        assert!(!text.contains("b\">"), "{text}");
    }

    #[test]
    fn an_unquoted_apostrophe_does_not_swallow_the_rest() {
        let text = html_to_text("<a title=it's>link</a><p>después</p>");

        assert!(text.contains("link"), "{text}");
        assert!(text.contains("después"), "{text}");
    }

    #[tokio::test]
    async fn fetch_reads_a_local_page_as_text() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept");
            let mut buffer = [0u8; 2048];
            let _ = socket.read(&mut buffer).await;
            let body = "<html><body><h1>Hola desde la red</h1><p>Texto &amp; más</p></body></html>";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.shutdown().await;
        });

        let text = fetch(&format!("http://{addr}/pagina")).await.expect("fetch");

        assert!(text.contains("Hola desde la red"), "{text}");
        assert!(text.contains("Texto & más"), "{text}");
        assert!(!text.contains("<h1>"), "{text}");
        assert!(text.contains("http://"), "{text}");
    }

    #[tokio::test]
    async fn fetch_refuses_other_schemes_before_opening_a_socket() {
        let err = fetch("file:///etc/passwd").await.expect_err("must refuse");
        assert!(err.contains("http o https"), "{err}");
    }

    #[tokio::test]
    async fn fetch_reports_a_non_text_content_type() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept");
            let mut buffer = [0u8; 2048];
            let _ = socket.read(&mut buffer).await;
            let body = [0x89u8, b'P', b'N', b'G', 0, 1];
            let mut response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            )
            .into_bytes();
            response.extend_from_slice(&body);
            let _ = socket.write_all(&response).await;
            let _ = socket.shutdown().await;
        });

        let err = fetch(&format!("http://{addr}/foto.png")).await.expect_err("must refuse");
        assert!(err.contains("no es texto") || err.contains("binario"), "{err}");

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind svg");
        let addr = listener.local_addr().expect("addr svg");
        tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept svg");
            let mut buffer = [0u8; 2048];
            let _ = socket.read(&mut buffer).await;
            let body = b"<svg><script>alert(1)</script></svg>";
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/svg+xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.write_all(body).await;
            let _ = socket.shutdown().await;
        });

        let err = fetch(&format!("http://{addr}/x.svg")).await.expect_err("svg must refuse");
        assert!(err.contains("no es texto"), "{err}");
    }
}
