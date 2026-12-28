//! OSC-berichten (Open Sound Control 1.0) lezen, ook in bundels, en schrijven.

#[derive(Debug, Clone, PartialEq)]
pub enum OscArg {
    Number(f64),
    Text(String),
    Bool(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub struct OscMsg {
    pub addr: String,
    pub args: Vec<OscArg>,
}

/// Bundels in bundels: verder dan dit lezen we niet.
const DEPTH: u8 = 4;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (a, b) = self.0.split_at_checked(n)?;
        self.0 = b;
        Some(a)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    /// Tekst tot een 0, aangevuld tot een veelvoud van 4 bytes.
    fn text(&mut self) -> Option<String> {
        let len = self.0.iter().position(|b| *b == 0)?;
        let text = std::str::from_utf8(&self.0[..len]).ok()?.to_string();
        self.take((len + 4) & !3)?;
        Some(text)
    }
}

/// Alle berichten in een pakket. Wat niet te lezen is, valt weg.
pub fn parse(packet: &[u8]) -> Vec<OscMsg> {
    let mut out = Vec::new();
    read(packet, DEPTH, &mut out);
    out
}

fn read(packet: &[u8], depth: u8, out: &mut Vec<OscMsg>) {
    if let Some(rest) = packet.strip_prefix(b"#bundle\0") {
        let mut r = Reader(rest);
        if depth == 0 || r.take(8).is_none() {
            return;
        }
        while let Some(len) = r.array().map(u32::from_be_bytes) {
            let Some(part) = r.take(len as usize) else { return };
            read(part, depth - 1, out);
        }
    } else if let Some(m) = message(packet) {
        out.push(m);
    }
}

fn message(packet: &[u8]) -> Option<OscMsg> {
    let mut r = Reader(packet);
    let addr = r.text().filter(|a| a.starts_with('/'))?;
    let mut args = Vec::new();
    // Oude programma's laten de typelijst weg als er geen waarden zijn.
    let types = r.text().unwrap_or_default();
    for t in types.strip_prefix(',').unwrap_or("").chars() {
        args.push(match t {
            'i' => OscArg::Number(i32::from_be_bytes(r.array()?) as f64),
            // Via tekst, zodat 2,1 niet 2,0999999 wordt.
            'f' => {
                let v = f32::from_be_bytes(r.array()?);
                OscArg::Number(v.to_string().parse().ok().filter(|v: &f64| v.is_finite())?)
            }
            'h' => OscArg::Number(i64::from_be_bytes(r.array()?) as f64),
            'd' => OscArg::Number(Some(f64::from_be_bytes(r.array()?)).filter(|v| v.is_finite())?),
            's' | 'S' => OscArg::Text(r.text()?),
            'T' => OscArg::Bool(true),
            'F' => OscArg::Bool(false),
            'N' | 'I' => continue,
            _ => return None,
        });
    }
    Some(OscMsg { addr, args })
}

fn put_text(out: &mut Vec<u8>, s: &str) {
    out.extend(s.bytes().filter(|b| *b != 0));
    // Altijd minstens één 0, aangevuld tot een veelvoud van 4.
    out.resize((out.len() + 4) & !3, 0);
}

/// Eén bericht als pakket. Getallen gaan als float, zoals OSC-apps verwachten.
pub fn write(m: &OscMsg) -> Vec<u8> {
    let mut out = Vec::new();
    put_text(&mut out, &m.addr);
    let types = m.args.iter().map(|a| match a {
        OscArg::Number(_) => 'f',
        OscArg::Text(_) => 's',
        OscArg::Bool(true) => 'T',
        OscArg::Bool(false) => 'F',
    });
    put_text(&mut out, &std::iter::once(',').chain(types).collect::<String>());
    for a in &m.args {
        match a {
            OscArg::Number(n) => out.extend((*n as f32).to_be_bytes()),
            OscArg::Text(s) => put_text(&mut out, s),
            OscArg::Bool(_) => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Vec<u8> {
        let mut b = s.as_bytes().to_vec();
        b.resize((s.len() + 4) & !3, 0);
        b
    }

    #[test]
    fn berichten_lezen() {
        assert_eq!(parse(&text("/go")), [OscMsg { addr: "/go".into(), args: vec![] }]);
        let mut p = [text("/a/bcd"), text(",ifsTF")].concat();
        p.extend(3i32.to_be_bytes());
        p.extend(2.1f32.to_be_bytes());
        p.extend(text("abcd"));
        let m = parse(&p);
        assert_eq!(m[0].addr, "/a/bcd");
        assert_eq!(
            m[0].args,
            [
                OscArg::Number(3.0),
                OscArg::Number(2.1),
                OscArg::Text("abcd".into()),
                OscArg::Bool(true),
                OscArg::Bool(false)
            ]
        );
    }

    #[test]
    fn schrijven_en_teruglezen() {
        for addr in ["/a", "/ab", "/abc", "/abcd"] {
            let m = OscMsg {
                addr: addr.into(),
                args: vec![OscArg::Number(0.5), OscArg::Text("Zaal é".into()), OscArg::Bool(true)],
            };
            let p = write(&m);
            assert_eq!(p.len() % 4, 0);
            assert_eq!(parse(&p), [m]);
        }
        assert_eq!(
            write(&OscMsg { addr: "/go".into(), args: vec![OscArg::Text(String::new())] }),
            b"/go\0,s\0\0\0\0\0\0"
        );
    }

    #[test]
    fn bundels_en_onzin() {
        let go = [text("/go"), text(",")].concat();
        let mut b = b"#bundle\0\0\0\0\0\0\0\0\x01".to_vec();
        for _ in 0..2 {
            b.extend((go.len() as u32).to_be_bytes());
            b.extend(&go);
        }
        assert_eq!(parse(&b).len(), 2);
        // Kapotte pakketten mogen nooit een fout geven.
        for n in 0..b.len() {
            parse(&b[..n]);
        }
        assert!(parse(b"geen osc").is_empty());
        assert!(
            parse(&[text("/x"), text(",f"), f32::NAN.to_be_bytes().to_vec()].concat()).is_empty()
        );
        assert!(parse(&[b"#bundle\0\0\0\0\0\0\0\0\x01".as_slice(), &[0xff; 8]].concat()).is_empty());
    }
}
