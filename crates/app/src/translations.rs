//! Controle van de Engelse vertaling: elke tekst op het scherm moet in
//! `static/js/en.js` staan. Zo valt een nieuwe tekst zonder Engels meteen op.

use std::collections::BTreeSet;

const EN: &str = include_str!("../static/js/en.js");
const PAGES: &[(&str, &str)] = &[
    ("index.html", include_str!("../static/index.html")),
    ("tablet.html", include_str!("../static/tablet.html")),
    ("telefoon.html", include_str!("../static/telefoon.html")),
    ("koppelen.html", include_str!("../static/koppelen.html")),
];

/// Teksten in de pagina's die in het Engels hetzelfde blijven.
const SAME: &[&str] = &[
    "/sterklicht/beattap",
    "/sterklicht/blackout 1",
    "/sterklicht/cue/5",
    "/sterklicht/go",
    "/sterklicht/grandmaster 0.8",
    "/sterklicht/group/2",
    "/sterklicht/macro/3",
    "/sterklicht/smokeburst",
    "/sterklicht/sub/3 0.5",
    "/sterklicht/subgo/3",
    "/sterklicht/tekst/cue",
    "/sterklicht/tekst/koppelen",
    "/sterklicht/tekst/sub/3",
    "/sterklicht/tijdcode/start",
    "24 (film)",
    "Art-Net",
    "BCF2000",
    "Back",
    "Beam",
    "Blackout",
    "Blind",
    "CUE",
    "Clear",
    "Compact",
    "Cue",
    "Cue (auto)",
    "Cues",
    "Delay",
    "Elation MIDIcon",
    "English",
    "Enter",
    "Fader 1",
    "Faders",
    "Fan",
    "GO",
    "Grandmaster",
    "Haze",
    "Highlight",
    "Home",
    "In",
    "Int",
    "Keypad",
    "Label",
    "Macro",
    "Masters",
    "Move in Black",
    "Multicast",
    "Nodes",
    "Nederlands",
    "OK",
    "Oops",
    "Pan",
    "Patch",
    "Presets",
    "Pause",
    "Pixel",
    "Pixel 1, 3, 5, …",
    "Pixels",
    "Pools",
    "Preview",
    "Preview…",
    "RDM",
    "Show",
    "Solo",
    "Start",
    "Sterklicht",
    "Sterklicht · Tablet",
    "Stream Deck",
    "Submaster",
    "Submasters",
    "Tablet",
    "Thru",
    "Tilt",
    "Tracking",
    "Type",
    "UID",
    "UNIVERSE",
    "Universe",
    "Updates",
    "Via",
    "sACN",
];

/// Woorden die alleen in Nederlandse tekst voorkomen.
const DUTCH: &[&str] = &[
    "de",
    "het",
    "een",
    "geen",
    "niet",
    "van",
    "naar",
    "voor",
    "met",
    "wordt",
    "zijn",
    "kies",
    "lamp",
    "lampen",
    "armatuur",
    "nog",
    "deze",
    "naam",
    "opslaan",
    "verwijderen",
    "kleur",
];

fn norm(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// De sleutels van `en.js`: elke regel is `"nl": "en",`.
fn keys() -> BTreeSet<String> {
    let start = EN.find('{').expect("en.js bevat een tabel");
    let end = EN.rfind('}').expect("en.js bevat een tabel");
    let body = EN[start + 1..end].trim().trim_end_matches(',');
    let map: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&format!("{{{body}}}")).expect("en.js is een geldige tabel");
    map.keys().cloned().collect()
}

/// Alle `*.js`-bestanden van de schermen, behalve de vertaling zelf.
fn scripts() -> Vec<(String, String)> {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/static/js");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "js"))
        .map(|p| {
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            (name, std::fs::read_to_string(&p).unwrap())
        })
        .filter(|(n, _)| n != "en.js" && n != "lang.js")
        .collect();
    v.extend(PAGES.iter().map(|(n, s)| (n.to_string(), s.to_string())));
    v
}

/// Een tekst uit JavaScript: de inhoud (`{0}` voor elke waarde) en of hij in `tx` staat.
struct Text {
    text: String,
    wrapped: bool,
    line: usize,
}

/// Leest alle teksten uit een stuk JavaScript, ook die binnen `${…}`.
fn texts(js: &str) -> Vec<Text> {
    let c: Vec<char> = js.chars().collect();
    let mut out = Vec::new();
    code(&c, 0, false, &mut out);
    out
}

/// Leest code vanaf `i`; binnen `${` tot de sluitende accolade. Geeft het einde.
fn code(c: &[char], mut i: usize, nested: bool, out: &mut Vec<Text>) -> usize {
    let mut depth = 0;
    while i < c.len() {
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            // Een reguliere expressie kan aanhalingstekens bevatten.
            '/' if regex_starts(c, i) => {
                i += 1;
                let mut class = false;
                while c[i] != '/' || class {
                    match c[i] {
                        '\\' => i += 1,
                        '[' => class = true,
                        ']' => class = false,
                        _ => {}
                    }
                    i += 1;
                }
                i += 1;
            }
            '"' | '\'' | '`' => i = string(c, i, out),
            '{' => {
                depth += 1;
                i += 1;
            }
            '}' if nested && depth == 0 => return i + 1,
            '}' => {
                depth -= 1;
                i += 1;
            }
            _ => i += 1,
        }
    }
    i
}

fn regex_starts(c: &[char], i: usize) -> bool {
    match c[..i].iter().rev().find(|x| !x.is_whitespace()) {
        None => true,
        Some(p) => "(,=:[!&|?{};>".contains(*p),
    }
}

fn string(c: &[char], start: usize, out: &mut Vec<Text>) -> usize {
    let quote = c[start];
    let mut text = String::new();
    let mut n = 0;
    let mut i = start + 1;
    while c[i] != quote {
        if c[i] == '\\' {
            i += 1;
            text.push(match c[i] {
                'n' => '\n',
                't' => '\t',
                'u' => {
                    let hex: String = c[i + 1..i + 5].iter().collect();
                    i += 4;
                    u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32).unwrap()
                }
                x => x,
            });
            i += 1;
        } else if quote == '`' && c[i] == '$' && c[i + 1] == '{' {
            text.push_str(&format!("{{{n}}}"));
            n += 1;
            i = code(c, i + 2, true, out);
        } else {
            text.push(c[i]);
            i += 1;
        }
    }
    let before: String = c[start.saturating_sub(3)..start].iter().collect();
    let wrapped = if quote == '`' { before.ends_with("tx") } else { before == "tx(" };
    // Met betekenis: tx("uit", "commando") staat in en.js als "uit|commando".
    if wrapped && quote != '`' {
        let rest: String = c[i + 1..(i + 40).min(c.len())].iter().collect();
        if let Some(ctx) = rest.strip_prefix(", \"").and_then(|r| r.split('"').next()) {
            out.push(Text { text: format!("{}|{ctx}", norm(&text)), wrapped: true, line: 0 });
            text.clear();
        }
    }
    let line = c[..start].iter().filter(|x| **x == '\n').count() + 1;
    if !norm(&text).is_empty() {
        out.push(Text { text, wrapped, line });
    }
    i + 1
}

/// Een element uit een pagina, net genoeg om `translatePage()` na te doen.
#[derive(Default)]
struct Node {
    tag: String,
    id: bool,
    inner: (usize, usize),
    kids: Vec<Item>,
}

enum Item {
    Text(String),
    Node(Node),
}

const VOID: &[&str] = &["br", "input", "img", "meta", "link", "hr", "source", "col"];
const INLINE: &[&str] = &["b", "i", "em", "strong", "code", "br", "a"];

fn decode(s: &str) -> String {
    s.replace("&nbsp;", "\u{a0}")
        .replace("&quot;", "\"")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// Alle vaste teksten van een pagina, met de sleutels die `translatePage()` gebruikt.
fn page_texts(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![Node::default()];
    let mut i = html.find("<html").unwrap();
    while i < html.len() {
        let rest = &html[i..];
        if rest.starts_with("<!--") {
            i += rest.find("-->").unwrap() + 3;
        } else if let Some(r) = rest.strip_prefix("</") {
            let tag = r[..r.find('>').unwrap()].trim().to_lowercase();
            let mut n = stack.pop().unwrap();
            assert_eq!(n.tag, tag, "de pagina sluit een ander element dan het laatst geopende");
            n.inner.1 = i;
            stack.last_mut().unwrap().kids.push(Item::Node(n));
            i += rest.find('>').unwrap() + 1;
        } else if rest.starts_with('<') {
            let end = tag_end(rest);
            let head = &rest[1..end];
            let tag: String = head.chars().take_while(|c| c.is_alphanumeric()).collect();
            for a in ["title", "aria-label", "placeholder"] {
                if let Some(p) = head.find(&format!(" {a}=\"")) {
                    let v = &head[p + a.len() + 3..];
                    out.push(norm(&decode(&v[..v.find('"').unwrap()])));
                }
            }
            i += end + 1;
            let node = Node {
                tag: tag.to_lowercase(),
                id: head.contains(" id="),
                inner: (i, i),
                kids: Vec::new(),
            };
            if VOID.contains(&node.tag.as_str()) || head.ends_with('/') {
                stack.last_mut().unwrap().kids.push(Item::Node(node));
            } else if ["script", "style", "pre"].contains(&node.tag.as_str()) {
                i += html[i..].find(&format!("</{}>", node.tag)).unwrap() + node.tag.len() + 3;
            } else {
                stack.push(node);
            }
        } else {
            let end = rest.find('<').unwrap_or(rest.len());
            stack.last_mut().unwrap().kids.push(Item::Text(rest[..end].to_string()));
            i += end;
        }
    }
    assert_eq!(stack.len(), 1, "elk element is gesloten");
    visit(&stack[0], html, &mut out);
    out.retain(|t| !t.is_empty());
    out
}

fn tag_end(s: &str) -> usize {
    let mut quoted = false;
    s.char_indices()
        .find(|(_, c)| {
            quoted ^= *c == '"';
            *c == '>' && !quoted
        })
        .unwrap()
        .0
}

fn all_inline(n: &Node) -> bool {
    n.kids.iter().all(|k| match k {
        Item::Text(_) => true,
        Item::Node(n) => INLINE.contains(&n.tag.as_str()) && !n.id && all_inline(n),
    })
}

fn visit(n: &Node, html: &str, out: &mut Vec<String>) {
    let own = n.kids.iter().any(|k| matches!(k, Item::Text(t) if !norm(t).is_empty()));
    let nested = n.kids.iter().any(|k| matches!(k, Item::Node(_)));
    if own && nested && all_inline(n) {
        out.push(norm(&html[n.inner.0..n.inner.1]));
        return;
    }
    for k in &n.kids {
        match k {
            Item::Text(t) => out.push(norm(&decode(t))),
            Item::Node(n) => visit(n, html, out),
        }
    }
}

/// Een tekst waar iets aan te vertalen valt: minstens twee letters achter elkaar.
fn has_words(s: &str) -> bool {
    s.split(|c: char| !c.is_alphabetic()).any(|w| w.chars().count() > 1)
}

#[test]
fn elke_schermtekst_heeft_engels() {
    let keys = keys();
    let mut missing = BTreeSet::new();
    for (file, js) in scripts() {
        let js = if file.ends_with(".html") {
            js.rsplit("<script>").next().unwrap().split("</script>").next().unwrap().to_string()
        } else {
            js
        };
        for t in texts(&js).iter().filter(|t| t.wrapped) {
            if !keys.contains(&norm(&t.text)) {
                missing.insert(format!("{file}:{}: {}", t.line, norm(&t.text)));
            }
        }
    }
    for (file, html) in PAGES {
        for t in page_texts(html) {
            if has_words(&t) && !keys.contains(&t) && !SAME.contains(&t.as_str()) {
                missing.insert(format!("{file}: {t}"));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "zet deze teksten met hun Engels in static/js/en.js (of in SAME als ze gelijk blijven):\n{}",
        missing.into_iter().collect::<Vec<_>>().join("\n")
    );
}

#[test]
fn nederlandse_tekst_in_scripts_staat_in_tx() {
    let mut loose = Vec::new();
    for (file, js) in scripts().into_iter().filter(|(f, _)| f.ends_with(".js")) {
        for t in texts(&js).iter().filter(|t| !t.wrapped) {
            let low = t.text.to_lowercase();
            let mut words = low.split(|c: char| !c.is_alphabetic());
            // (De programmaatjes voor de grafische kaart tellen niet mee.)
            if t.text.contains(' ') && !t.text.contains("gl_") && words.any(|w| DUTCH.contains(&w))
            {
                loose.push(format!("{file}:{}: {}", t.line, norm(&t.text)));
            }
        }
    }
    assert!(loose.is_empty(), "zet deze teksten in tx(…):\n{}", loose.join("\n"));
}
