//! HTML email → readable plain text, for Mail.
//!
//! Not a browser: it keeps the words and their shape (paragraphs,
//! headings, list bullets, table rows) and drops everything else. Links
//! keep their address after the text, images their alt text. Nothing is
//! loaded from the network, so tracking pixels never fire.

/// Tags whose content isn't shown.
const HIDDEN: [&str; 8] = ["head", "style", "script", "title", "noscript", "template", "svg", "xml"];

/// Tags that start a new line.
const LINE: [&str; 15] =
    ["div", "tr", "table", "section", "header", "footer", "article", "center", "dl", "dt", "dd", "address", "form", "main", "nav"];

/// Tags that start a new paragraph (a blank line before and after).
const PARAGRAPH: [&str; 10] = ["p", "h1", "h2", "h3", "h4", "h5", "h6", "blockquote", "pre", "hr"];

/// Characters email templates use for spacing tricks; never shown.
const INVISIBLE: [char; 6] = ['\u{200b}', '\u{200c}', '\u{200d}', '\u{feff}', '\u{034f}', '\u{00ad}'];

#[derive(Default)]
struct Out {
    buf: String,
    /// A space is due before the next word.
    space: bool,
}

impl Out {
    fn word(&mut self, s: &str) {
        if self.space && !self.buf.is_empty() && !self.buf.ends_with(['\n', ' ']) {
            self.buf.push(' ');
        }
        self.space = false;
        self.buf.push_str(s);
    }

    /// Flowing text: runs of whitespace become one space.
    fn text(&mut self, s: &str) {
        if s.starts_with(char::is_whitespace) {
            self.space = true;
        }
        let mut words = s.split_whitespace().peekable();
        while let Some(w) = words.next() {
            self.word(w);
            if words.peek().is_some() {
                self.space = true;
            }
        }
        if s.ends_with(char::is_whitespace) && !s.trim().is_empty() {
            self.space = true;
        }
    }

    /// Preformatted text, kept as it is.
    fn raw(&mut self, s: &str) {
        self.buf.push_str(s);
        self.space = false;
    }

    /// A `<br>`: each one is a line break of its own, so two in a row
    /// leave a blank line.
    fn line_break(&mut self) {
        self.space = false;
        while self.buf.ends_with(' ') {
            self.buf.pop();
        }
        if !self.buf.is_empty() {
            self.buf.push('\n');
        }
    }

    /// Ends the line, leaving `n` line breaks (2 = a blank line).
    fn breaks(&mut self, n: usize) {
        self.space = false;
        while self.buf.ends_with(' ') {
            self.buf.pop();
        }
        if self.buf.is_empty() {
            return;
        }
        let have = self.buf.len() - self.buf.trim_end_matches('\n').len();
        for _ in have..n {
            self.buf.push('\n');
        }
    }
}

/// The value of attribute `name` in a tag's attribute text.
fn attr(attrs: &str, name: &str) -> Option<String> {
    let b = attrs.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        let start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'>' {
            i += 1;
        }
        let key = &attrs[start..i];
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = None;
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                let vs = i + 1;
                i = vs;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                value = Some(&attrs[vs..i]);
                i += 1;
            } else {
                let vs = i;
                while i < b.len() && !b[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = Some(&attrs[vs..i]);
            }
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(decode(value.unwrap_or("")));
        }
        if i == start {
            i += 1;
        }
    }
    None
}

/// Decodes character references: `&amp;`, `&#8217;`, `&#x2019;` and the
/// named ones email uses most. Unknown names are left as written.
pub fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest[1..].find(|c: char| !c.is_ascii_alphanumeric() && c != '#').map(|e| e + 1).unwrap_or(rest.len());
        let name = &rest[1..end];
        let c = if let Some(n) = name.strip_prefix("#x").or_else(|| name.strip_prefix("#X")) {
            u32::from_str_radix(n, 16).ok().and_then(char::from_u32)
        } else if let Some(n) = name.strip_prefix('#') {
            n.parse().ok().and_then(char::from_u32)
        } else {
            named(name)
        };
        match c {
            Some(c) => {
                out.push(c);
                rest = &rest[end..];
                rest = rest.strip_prefix(';').unwrap_or(rest);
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

fn named(name: &str) -> Option<char> {
    Some(match name {
        "amp" | "AMP" => '&',
        "lt" | "LT" => '<',
        "gt" | "GT" => '>',
        "quot" | "QUOT" => '"',
        "apos" => '\'',
        "nbsp" => ' ',
        "ensp" | "emsp" | "thinsp" => ' ',
        "zwnj" | "zwj" | "shy" => '\u{200c}',
        "lsquo" => '‘',
        "rsquo" => '’',
        "ldquo" => '“',
        "rdquo" => '”',
        "sbquo" => '‚',
        "bdquo" => '„',
        "laquo" => '«',
        "raquo" => '»',
        "ndash" => '–',
        "mdash" => '—',
        "hellip" => '…',
        "bull" | "middot" => '·',
        "copy" => '©',
        "reg" => '®',
        "trade" => '™',
        "deg" => '°',
        "times" => '×',
        "divide" => '÷',
        "euro" => '€',
        "pound" => '£',
        "yen" => '¥',
        "cent" => '¢',
        "sect" => '§',
        "para" => '¶',
        "larr" => '←',
        "rarr" => '→',
        "uarr" => '↑',
        "darr" => '↓',
        "hearts" => '♥',
        "check" => '✓',
        _ => return None,
    })
}

/// Where the tag starting at `s[0] == '<'` ends (just past its `>`),
/// stepping over quoted attribute values.
fn tag_end(s: &str) -> Option<usize> {
    let mut quote = None;
    for (i, c) in s.char_indices().skip(1) {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), _) => {}
            (None, '"' | '\'') => quote = Some(c),
            (None, '>') => return Some(i + 1),
            _ => {}
        }
    }
    None
}

/// A link's address as shown: the site, and the path only when it's
/// short. Mailing-list links are mostly long tracking codes that can't be
/// read (or tapped) anyway.
pub fn short_url(url: &str) -> String {
    let rest = url.trim_start_matches("https://").trim_start_matches("http://");
    let rest = rest.strip_prefix("www.").unwrap_or(rest);
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let path = path.trim_end_matches('/');
    if path.is_empty() {
        host.to_string()
    } else if path.chars().count() <= 24 {
        format!("{host}/{path}")
    } else {
        format!("{host}/…")
    }
}

/// Joins soft-wrapped lines: a line ending in a space continues on the
/// next one (format=flowed, RFC 3676), so text reflows to the screen
/// instead of breaking at the sender's 72 or 78 columns.
fn unwrap_flowed(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut lines = text.split('\n').peekable();
    while let Some(line) = lines.next() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let soft = line.ends_with(' ') && line != "-- " && !line.trim().is_empty();
        let next_has_text = lines.peek().is_some_and(|n| !n.trim().is_empty());
        if soft && next_has_text {
            out.push_str(line.trim_end());
            out.push(' ');
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out.truncate(out.trim_end_matches('\n').len());
    out
}

/// Plain-text mail: soft-wrapped lines joined, links written
/// `text<https://…>` turned into `text (site/…)`, and long bare addresses
/// shortened the same way.
pub fn tidy_plain(text: &str) -> String {
    let text = &unwrap_flowed(text);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_str();
    while let Some(i) = rest.find("http") {
        let at = &rest[i..];
        if !(at.starts_with("http://") || at.starts_with("https://")) {
            out.push_str(&rest[..i + 4]);
            rest = &rest[i + 4..];
            continue;
        }
        let angled = rest[..i].ends_with('<');
        let end = at.find(|c: char| c.is_whitespace() || c == '>' || c == '"').unwrap_or(at.len());
        let url = at[..end].trim_end_matches(['.', ',', ')', ';', ':']);
        if angled {
            // "Text<url>" → "Text (site/…)"; a bare "<url>" → "site/…".
            let before = rest[..i - 1].trim_end_matches([' ', '\t']);
            out.push_str(before);
            if !before.is_empty() && !before.ends_with('\n') {
                out.push(' ');
                out.push_str(&format!("({})", short_url(url)));
            } else {
                out.push_str(&short_url(url));
            }
            rest = &at[url.len()..];
            rest = rest.strip_prefix('>').unwrap_or(rest);
        } else {
            out.push_str(&rest[..i]);
            out.push_str(&if url.len() > 40 { short_url(url) } else { url.to_string() });
            rest = &at[url.len()..];
        }
    }
    out.push_str(rest);
    out
}

/// Whether a "plain text" part is really HTML. Some senders (Interactive
/// Brokers, for one) label HTML as text/plain.
pub fn looks_like_html(text: &str) -> bool {
    let lower = text.trim_start().get(..200.min(text.trim_start().len())).unwrap_or("").to_ascii_lowercase();
    let starts = ["<html", "<!doctype html", "<body", "<div", "<table", "<p>", "<p "].iter().any(|t| lower.starts_with(t));
    // Or several unmistakable tags: one alone could be someone quoting HTML.
    let lower = text.to_ascii_lowercase();
    let tags = ["<br>", "<br/>", "<br />", "</p>", "</div>", "</a>", "</td>", "</li>"].iter().map(|t| lower.matches(t).count()).sum::<usize>();
    starts || tags >= 3
}

/// A text part that's really HTML: the HTML made readable, and any plain
/// text after `</html>` (often a footer added by the sending service) kept
/// as it is.
pub fn mixed_to_text(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    match lower.rfind("</html>") {
        Some(i) => {
            let tail = text[i + "</html>".len()..].trim();
            let head = to_text(&text[..i]);
            if tail.is_empty() { head } else { format!("{head}\n\n{tail}") }
        }
        None => to_text(text),
    }
}

pub fn to_text(html: &str) -> String {
    let mut out = Out::default();
    let mut rest = html;
    // The tag whose content is being skipped (style, script, ...).
    let mut hidden: Option<String> = None;
    let mut pre = 0usize;
    // Open links: their address, and where their text starts in `out`.
    let mut links: Vec<(Option<String>, usize)> = Vec::new();
    // Open lists: None for bullets, Some(n) for numbered.
    let mut lists: Vec<Option<u32>> = Vec::new();

    while !rest.is_empty() {
        let (text, at_tag) = match rest.find('<') {
            Some(i) => (&rest[..i], true),
            None => (rest, false),
        };
        if hidden.is_none() && !text.is_empty() {
            let t = decode(text);
            if pre > 0 { out.raw(&t) } else { out.text(&t) }
        }
        rest = &rest[text.len()..];
        if !at_tag {
            break;
        }
        // Comments and declarations.
        if let Some(r) = rest.strip_prefix("<!--") {
            rest = r.find("-->").map(|e| &r[e + 3..]).unwrap_or("");
            continue;
        }
        let next = rest[1..].chars().next();
        if !matches!(next, Some(c) if c.is_ascii_alphabetic() || c == '/' || c == '!' || c == '?') {
            // A lone '<' in text.
            if hidden.is_none() {
                out.word("<");
            }
            rest = &rest[1..];
            continue;
        }
        let Some(end) = tag_end(rest) else { break };
        let inner = &rest[1..end - 1];
        rest = &rest[end..];
        if inner.starts_with('!') || inner.starts_with('?') {
            continue;
        }
        let closing = inner.starts_with('/');
        let inner = inner.trim_start_matches('/');
        let name_len = inner.find(|c: char| c.is_whitespace() || c == '/' || c == '>').unwrap_or(inner.len());
        let name = inner[..name_len].to_ascii_lowercase();
        let attrs = &inner[name_len..];
        let self_closing = inner.ends_with('/');

        if let Some(h) = &hidden {
            if closing && *h == name {
                hidden = None;
            }
            continue;
        }
        if HIDDEN.contains(&name.as_str()) {
            if !closing && !self_closing {
                hidden = Some(name);
            }
            continue;
        }
        // Inline styles that hide an element are left alone: a hidden
        // preheader is a fine summary line.
        match name.as_str() {
            "br" => out.line_break(),
            "li" if !closing => {
                out.breaks(1);
                let marker = match lists.last_mut() {
                    Some(Some(n)) => {
                        *n += 1;
                        format!("{n}.")
                    }
                    _ => "•".to_string(),
                };
                out.word(&marker);
                out.space = true;
            }
            "li" => out.breaks(1),
            "ul" | "ol" if !closing => {
                out.breaks(1);
                lists.push((name == "ol").then_some(0));
            }
            "ul" | "ol" => {
                lists.pop();
                out.breaks(1);
            }
            "td" | "th" if closing => out.space = true,
            "a" if !closing => {
                let href = attr(attrs, "href").map(|h| h.trim().to_string());
                links.push((href, out.buf.len()));
            }
            "a" => {
                if let Some((Some(href), start)) = links.pop() {
                    let shown = out.buf.get(start..).unwrap_or("").trim().to_string();
                    let target = href.strip_prefix("mailto:").map(|m| m.split('?').next().unwrap_or(m).to_string());
                    let web = href.starts_with("http://") || href.starts_with("https://");
                    let bare = |s: &str| s.trim_start_matches("https://").trim_start_matches("http://").trim_end_matches('/').to_ascii_lowercase();
                    let suffix = match target {
                        Some(addr) if !shown.is_empty() && !shown.contains(&addr) => Some(addr),
                        None if web && !shown.is_empty() && bare(&shown) != bare(&href) && !bare(&href).starts_with(&bare(&shown)) => {
                            Some(short_url(&href))
                        }
                        _ => None,
                    };
                    if let Some(x) = suffix {
                        out.space = true;
                        out.word(&format!("({x})"));
                    }
                }
            }
            "img" => {
                if let Some(alt) = attr(attrs, "alt").map(|a| a.trim().to_string()).filter(|a| !a.is_empty()) {
                    out.word(&format!("[{alt}]"));
                }
            }
            n if PARAGRAPH.contains(&n) => {
                out.breaks(2);
                if n == "pre" {
                    pre = if closing { pre.saturating_sub(1) } else { pre + 1 };
                }
            }
            n if LINE.contains(&n) => out.breaks(1),
            _ => {}
        }
    }

    // Tidy: no invisible characters, no trailing spaces, at most one blank
    // line in a row.
    let mut text = String::with_capacity(out.buf.len());
    let mut blank = 0;
    for line in out.buf.lines() {
        let line: String = line.chars().filter(|c| !INVISIBLE.contains(c)).collect();
        // Leading spaces only survive from <pre>: flowing text never
        // starts a line with one.
        let line = line.trim_end();
        if line.is_empty() {
            blank += 1;
            if blank > 1 || text.is_empty() {
                continue;
            }
        } else {
            blank = 0;
        }
        text.push_str(line);
        text.push('\n');
    }
    text.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newsletter() {
        let html = "<html><head><style>.a{color:red}</style><title>News</title></head><body>\
            <div style=\"display:none\">Our biggest sale&zwnj;&nbsp;&zwnj;&nbsp;</div>\
            <table><tr><td><img src=\"x.png\" alt=\"Shop logo\"><img src=\"pixel.gif\" alt=\"\"></td></tr>\
            <tr><td><h1>Big&nbsp;sale &amp; more</h1><p>Hello <b>Sam</b>,</p>\
            <p>Save 50% <a href=\"https://shop.example/x?id=1\">today</a>. Mail <a href=\"mailto:help@shop.example\">us</a>.</p>\
            <ul><li>One</li><li>Two</li></ul><ol><li>First</li><li>Second</li></ol>\
            <p>Visit <a href=\"https://shop.example/\">shop.example</a></p></td></tr></table>\
            <script>var x = '<p>no</p>';</script><!-- hidden <p>comment</p> --></body></html>";
        assert_eq!(
            to_text(html),
            "Our biggest sale\n[Shop logo]\n\nBig sale & more\n\nHello Sam,\n\n\
             Save 50% today (shop.example/x?id=1). Mail us (help@shop.example).\n\n\
             • One\n• Two\n1. First\n2. Second\n\nVisit shop.example"
        );
    }

    #[test]
    fn breaks_and_entities() {
        assert_eq!(to_text("Line one<br>Line two<br/><br>Line&#160;three &#x2019;s &rsquo; &unknown; a < b"), "Line one\nLine two\n\nLine three ’s ’ &unknown; a < b");
        assert_eq!(to_text("<pre>  keep\n    this</pre>after"), "  keep\n    this\n\nafter");
    }

    #[test]
    fn html_labelled_as_plain_text() {
        // As Interactive Brokers sends it: HTML in a text/plain part, then
        // a plain footer.
        let ib = "<html>Trading activity has been detected on your account, U****2298.<br />As of: (HKT) 20:17 2026-12-04    <br />Number of trades executed: 1<br /><br />If you have not placed any trade orders, contact us. You can opt out via <a href=\"https://www.example.com/sso/Login?action=AM_NOTIFICATIONS\">Portal</a>.</html>\nMessage Reference Number: 5-1796\nMRN:GE3TSNR";
        assert!(looks_like_html(ib));
        assert_eq!(
            mixed_to_text(ib),
            "Trading activity has been detected on your account, U****2298.\nAs of: (HKT) 20:17 2026-12-04\nNumber of trades executed: 1\n\n\
             If you have not placed any trade orders, contact us. You can opt out via Portal (example.com/…).\n\n\
             Message Reference Number: 5-1796\nMRN:GE3TSNR"
        );
        assert!(!looks_like_html("Use <br> for a line break in HTML.\nThanks"));
    }

    #[test]
    fn plain_text_links() {
        // As Google sends its plain-text newsletters.
        let text = "Google AI  \nStudio<https://c.gle/AGSJxQy_rprXGyYzRXGVcYLCsWWX5Qxm3Slaj3d1wPTWdw>\n\nGet API key<https://c.gle/AGSJxQxJTSeoEdxNFq5jY-hDVuSwtDFeQc>\n\n<https://ai.google.dev/>\nSee https://example.com/a/very/long/path/that/goes/on/and/on/forever.\nShort: https://x.io/a, fine";
        assert_eq!(
            tidy_plain(text),
            "Google AI Studio (c.gle/…)\n\nGet API key (c.gle/…)\n\nai.google.dev\nSee example.com/….\nShort: https://x.io/a, fine"
        );
        assert_eq!(short_url("https://www.interactivebrokers.com/"), "interactivebrokers.com");
    }

    #[test]
    fn soft_wrapped_lines_join() {
        let text = "We are excited  \nto introduce it. \nNew paragraph\n\nKept\nas is\n-- \nSam";
        assert_eq!(tidy_plain(text), "We are excited to introduce it. New paragraph\n\nKept\nas is\n-- \nSam");
    }

    #[test]
    fn cut_off_halfway() {
        // The inbox preview only fetches the start of a message.
        assert_eq!(to_text("<p>Hello there</p><p>More <a href=\"https://x.example"), "Hello there\n\nMore");
        assert_eq!(to_text("<head><style>body{margin:0"), "");
    }
}
