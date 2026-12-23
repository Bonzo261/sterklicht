//! De commandoregel van de programmer.
//!
//! Voorbeelden:
//!
//! | Invoer | Betekenis |
//! | --- | --- |
//! | `1 thru 10 @ 70` | armaturen 1 t/m 10 op 70% |
//! | `1 + 3 + 5 @ vol` | 1, 3 en 5 vol |
//! | `1 thru 10 - 4 @ 30` | 1 t/m 10 behalve 4 op 30% |
//! | `groep 2 @ 50` | groep 2 op 50% |
//! | `@ uit` | de huidige selectie op 0 |
//! | `1 thru 4 preset 3` | preset 3 op armatuur 1 t/m 4 |
//! | `2 home` | armatuur 2 naar de beginstand |
//! | `clear` | programmer leegmaken |
//!
//! Engelse en Nederlandse woorden mogen allebei (`thru`/`t/m`, `full`/`vol`,
//! `out`/`uit`, `group`/`groep`), net als afkortingen (`t`, `f`, `g`, `p`).

use sterklicht_lang::tr;

/// Eén onderdeel van een selectie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    Fixture(u32),
    Range(u32, u32),
    Group(u32),
}

/// Wat er met de selectie gebeurt.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    /// Intensiteit in procent.
    Level(f64),
    Preset(u32),
    Home,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Nieuwe selectie (`true` = toevoegen, `false` = weghalen) en eventueel een actie.
    /// Zonder selectie geldt de actie voor de huidige selectie.
    Apply {
        selection: Vec<(bool, Item)>,
        action: Option<Action>,
    },
    Clear,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(f64),
    Thru,
    Plus,
    Minus,
    At,
    Full,
    Out,
    Group,
    Preset,
    Home,
    Clear,
}

fn tokenize(input: &str) -> Result<Vec<Tok>, String> {
    let mut out = Vec::new();
    let s = input.to_lowercase().replace("t/m", " thru ");
    let mut chars = s.chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_whitespace() {
            chars.next();
        } else if c == '+' || c == '-' || c == '@' || c == '>' {
            chars.next();
            out.push(match c {
                '+' => Tok::Plus,
                '-' => Tok::Minus,
                '>' => Tok::Thru,
                _ => Tok::At,
            });
        } else if c.is_ascii_digit() || c == '.' || c == ',' {
            let mut n = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_ascii_digit() || d == '.' || d == ',' {
                    n.push(if d == ',' { '.' } else { d });
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(Tok::Num(
                n.parse().map_err(|_| tr!("\"{n}\" is geen getal" => "\"{n}\" is not a number"))?,
            ));
        } else if c.is_alphabetic() {
            let mut w = String::new();
            while let Some(&d) = chars.peek() {
                if d.is_alphabetic() {
                    w.push(d);
                    chars.next();
                } else {
                    break;
                }
            }
            out.push(match w.as_str() {
                "thru" | "t" | "tm" | "tot" => Tok::Thru,
                "full" | "vol" | "f" => Tok::Full,
                "out" | "uit" | "o" => Tok::Out,
                "group" | "groep" | "g" => Tok::Group,
                "preset" | "p" => Tok::Preset,
                "home" | "h" => Tok::Home,
                "clear" | "c" | "wis" => Tok::Clear,
                "at" => Tok::At,
                _ => return Err(tr!("onbekend woord \"{w}\"" => "unknown word \"{w}\"")),
            });
        } else {
            return Err(tr!("onbekend teken \"{c}\"" => "unknown character \"{c}\""));
        }
    }
    Ok(out)
}

fn whole(n: f64, what: &str) -> Result<u32, String> {
    if n.fract() != 0.0 || n < 0.0 || n > u32::MAX as f64 {
        return Err(tr!("{what} moet een heel getal zijn" => "{what} must be a whole number"));
    }
    Ok(n as u32)
}

/// Leest een commando.
pub fn parse(input: &str) -> Result<Command, String> {
    let toks = tokenize(input)?;
    if toks.is_empty() {
        return Err(tr(
            "typ een commando, bijv. 1 thru 4 @ 70",
            "type a command, e.g. 1 thru 4 @ 70",
        )
        .into());
    }
    if toks == [Tok::Clear] {
        return Ok(Command::Clear);
    }
    let mut i = 0;
    let mut selection = Vec::new();
    let mut add = true;
    let mut expect_item = true;
    while i < toks.len() {
        match &toks[i] {
            Tok::Num(n) if expect_item => {
                let a = whole(*n, tr("een armatuurnummer", "a fixture number"))?;
                if toks.get(i + 1) == Some(&Tok::Thru) {
                    let Some(Tok::Num(m)) = toks.get(i + 2) else {
                        return Err(tr(
                            "na thru moet een nummer komen",
                            "thru must be followed by a number",
                        )
                        .into());
                    };
                    let b = whole(*m, tr("een armatuurnummer", "a fixture number"))?;
                    selection.push((add, Item::Range(a.min(b), a.max(b))));
                    i += 3;
                } else {
                    selection.push((add, Item::Fixture(a)));
                    i += 1;
                }
                expect_item = false;
            }
            Tok::Group if expect_item => {
                let Some(Tok::Num(n)) = toks.get(i + 1) else {
                    return Err(tr(
                        "na groep moet een nummer komen",
                        "group must be followed by a number",
                    )
                    .into());
                };
                selection
                    .push((add, Item::Group(whole(*n, tr("een groepnummer", "a group number"))?)));
                i += 2;
                expect_item = false;
            }
            Tok::Plus | Tok::Minus if !expect_item => {
                add = toks[i] == Tok::Plus;
                expect_item = true;
                i += 1;
            }
            Tok::At | Tok::Preset | Tok::Home if !expect_item || selection.is_empty() => break,
            t => return Err(tr!("onverwacht \"{}\"" => "unexpected \"{}\"", describe(t))),
        }
    }
    if expect_item && !selection.is_empty() {
        return Err(
            tr("na + of - moet een nummer komen", "+ or - must be followed by a number").into()
        );
    }
    let rest = &toks[i..];
    let action = match rest {
        [] => None,
        [Tok::At, Tok::Num(p)] => {
            if *p > 100.0 {
                return Err(
                    tr("een niveau gaat van 0 tot 100", "a level goes from 0 to 100").into()
                );
            }
            Some(Action::Level(*p))
        }
        [Tok::At, Tok::Full] | [Tok::Full] => Some(Action::Level(100.0)),
        [Tok::At, Tok::Out] | [Tok::Out] => Some(Action::Level(0.0)),
        [Tok::At] => {
            return Err(tr(
                "na @ moet een niveau komen, bijv. @ 70",
                "@ must be followed by a level, e.g. @ 70",
            )
            .into())
        }
        [Tok::Preset, Tok::Num(n)] | [Tok::At, Tok::Preset, Tok::Num(n)] => {
            Some(Action::Preset(whole(*n, tr("een presetnummer", "a preset number"))?))
        }
        [Tok::Home] => Some(Action::Home),
        _ => {
            return Err(tr(
                "dit commando begrijp ik niet; bijv. 1 thru 4 @ 70",
                "I do not understand this command; e.g. 1 thru 4 @ 70",
            )
            .into())
        }
    };
    if selection.is_empty() && action.is_none() {
        return Err(tr(
            "dit commando begrijp ik niet; bijv. 1 thru 4 @ 70",
            "I do not understand this command; e.g. 1 thru 4 @ 70",
        )
        .into());
    }
    Ok(Command::Apply { selection, action })
}

fn describe(t: &Tok) -> String {
    match t {
        Tok::Num(n) => n.to_string(),
        Tok::Thru => "thru".into(),
        Tok::Plus => "+".into(),
        Tok::Minus => "-".into(),
        Tok::At => "@".into(),
        Tok::Full => tr("vol", "full").into(),
        Tok::Out => tr("uit", "out").into(),
        Tok::Group => tr("groep", "group").into(),
        Tok::Preset => "preset".into(),
        Tok::Home => "home".into(),
        Tok::Clear => "clear".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Item::*;

    fn apply(selection: Vec<(bool, Item)>, action: Option<Action>) -> Command {
        Command::Apply { selection, action }
    }

    #[test]
    fn gewone_commandos() {
        assert_eq!(
            parse("1 thru 10 @ 70").unwrap(),
            apply(vec![(true, Range(1, 10))], Some(Action::Level(70.0)))
        );
        assert_eq!(
            parse("1+3+5@vol").unwrap(),
            apply(
                vec![(true, Fixture(1)), (true, Fixture(3)), (true, Fixture(5))],
                Some(Action::Level(100.0))
            )
        );
        assert_eq!(
            parse("1 t/m 10 - 4 @ 30").unwrap(),
            apply(vec![(true, Range(1, 10)), (false, Fixture(4))], Some(Action::Level(30.0)))
        );
        assert_eq!(
            parse("Groep 2 @ uit").unwrap(),
            apply(vec![(true, Group(2))], Some(Action::Level(0.0)))
        );
        assert_eq!(parse("@ 50").unwrap(), apply(vec![], Some(Action::Level(50.0))));
        assert_eq!(parse("@ 33,5").unwrap(), apply(vec![], Some(Action::Level(33.5))));
        assert_eq!(parse("4 thru 1").unwrap(), apply(vec![(true, Range(1, 4))], None));
        assert_eq!(
            parse("1 t 4 p 3").unwrap(),
            apply(vec![(true, Range(1, 4))], Some(Action::Preset(3)))
        );
        assert_eq!(parse("2 home").unwrap(), apply(vec![(true, Fixture(2))], Some(Action::Home)));
        assert_eq!(parse("clear").unwrap(), Command::Clear);
    }

    #[test]
    fn fouten_zijn_begrijpelijk() {
        assert!(parse("").is_err());
        assert!(parse("1 thru").unwrap_err().contains("na thru"));
        assert!(parse("1 @ 150").unwrap_err().contains("0 tot 100"));
        assert!(parse("1 @").unwrap_err().contains("na @"));
        assert!(parse("1 + @ 5").unwrap_err().contains("onverwacht"));
        assert!(parse("1.5 @ 5").unwrap_err().contains("heel getal"));
        assert!(parse("lamp 1").unwrap_err().contains("onbekend woord"));
        assert!(parse("1 2").unwrap_err().contains("onverwacht"));
    }
}
