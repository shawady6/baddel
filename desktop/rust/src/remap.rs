//! Key remapping rules (platform independent; the keyboard hook that applies them is in win.rs).
//!
//! A rule says: when the physical key `from` is pressed (optionally only in one input language and
//! only with/without Shift), produce either a text or another physical key instead.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Any,
    Arabic,
    English,
}

impl Lang {
    pub fn as_str(self) -> &'static str {
        match self {
            Lang::Any => "any",
            Lang::Arabic => "ar",
            Lang::English => "en",
        }
    }
    pub fn parse(s: &str) -> Lang {
        match s.trim().to_ascii_lowercase().as_str() {
            "ar" | "arabic" => Lang::Arabic,
            "en" | "english" => Lang::English,
            _ => Lang::Any,
        }
    }
    /// `primary` is the primary language id of the keyboard layout (0x01 Arabic, 0x09 English).
    pub fn matches(self, primary: u32) -> bool {
        match self {
            Lang::Any => true,
            Lang::Arabic => primary == 0x01,
            Lang::English => primary == 0x09,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShiftReq {
    Any,
    With,
    Without,
}

impl ShiftReq {
    pub fn as_str(self) -> &'static str {
        match self {
            ShiftReq::Any => "any",
            ShiftReq::With => "yes",
            ShiftReq::Without => "no",
        }
    }
    pub fn parse(s: &str) -> ShiftReq {
        match s.trim().to_ascii_lowercase().as_str() {
            "yes" | "with" => ShiftReq::With,
            "no" | "without" => ShiftReq::Without,
            _ => ShiftReq::Any,
        }
    }
    pub fn matches(self, shift: bool) -> bool {
        match self {
            ShiftReq::Any => true,
            ShiftReq::With => shift,
            ShiftReq::Without => !shift,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Action {
    /// Type this text.
    Text(String),
    /// Act as this other physical key (scan code, 0x100 bit = extended key).
    Key(u16),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rule {
    pub lang: Lang,
    pub shift: ShiftReq,
    /// Physical key (scan code, 0x100 bit = extended key).
    pub from: u16,
    pub action: Action,
}

pub fn parse_rules(file: &str) -> Vec<Rule> {
    let mut out = Vec::new();
    for line in file.lines() {
        let line = line.trim_start_matches('\u{feff}');
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let parts: Vec<&str> = line.splitn(5, ';').collect();
        if parts.len() != 5 {
            continue;
        }
        let Ok(from) = u16::from_str_radix(parts[2].trim(), 16) else { continue };
        let action = match parts[3].trim() {
            "char" if !parts[4].is_empty() => Action::Text(parts[4].trim_end_matches(['\r', '\n']).to_string()),
            "key" => match u16::from_str_radix(parts[4].trim(), 16) {
                Ok(k) => Action::Key(k),
                Err(_) => continue,
            },
            _ => continue,
        };
        if from == 0 {
            continue;
        }
        let rule = Rule { lang: Lang::parse(parts[0]), shift: ShiftReq::parse(parts[1]), from, action };
        if !out.iter().any(|r: &Rule| r.lang == rule.lang && r.shift == rule.shift && r.from == rule.from) {
            out.push(rule);
        }
    }
    out
}

pub fn serialize_rules(rules: &[Rule]) -> String {
    let mut s = String::from(
        "# Baddel key remap. lang;shift;from(hex scan code);char|key;target   lang: any|ar|en   shift: any|yes|no\r\n",
    );
    for r in rules {
        let (kind, target) = match &r.action {
            Action::Text(t) => ("char", t.replace(['\r', '\n'], " ")),
            Action::Key(k) => ("key", format!("{:X}", k)),
        };
        s.push_str(&format!("{};{};{:X};{};{}\r\n", r.lang.as_str(), r.shift.as_str(), r.from, kind, target));
    }
    s
}

/// The rule for a key press, if any. More specific rules (a language, a Shift requirement) win.
pub fn find_rule(rules: &[Rule], primary_lang: u32, scan: u16, shift: bool) -> Option<&Rule> {
    rules
        .iter()
        .filter(|r| r.from == scan && r.lang.matches(primary_lang) && r.shift.matches(shift))
        .max_by_key(|r| (r.lang != Lang::Any) as u8 * 2 + (r.shift != ShiftReq::Any) as u8)
}

/// Add or replace a rule (same language, Shift requirement and key).
pub fn upsert(rules: &mut Vec<Rule>, rule: Rule) {
    match rules.iter().position(|r| r.lang == rule.lang && r.shift == rule.shift && r.from == rule.from) {
        Some(i) => rules[i] = rule,
        None => rules.push(rule),
    }
}

/// Two rules that exchange keys `a` and `b`.
pub fn swap_rules(lang: Lang, a: u16, b: u16) -> [Rule; 2] {
    [
        Rule { lang, shift: ShiftReq::Any, from: a, action: Action::Key(b) },
        Rule { lang, shift: ShiftReq::Any, from: b, action: Action::Key(a) },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut rules = vec![Rule { lang: Lang::Arabic, shift: ShiftReq::With, from: 0x28, action: Action::Text("@".into()) }];
        rules.extend(swap_rules(Lang::Any, 0x1E, 0x30));
        let text = serialize_rules(&rules);
        assert_eq!(parse_rules(&text), rules);
        assert_eq!(parse_rules("junk\n;;;;\nar;yes;zz;char;x\n"), vec![]);
    }

    #[test]
    fn text_may_contain_separator() {
        let r = parse_rules("any;any;28;char;a;b\n");
        assert_eq!(r[0].action, Action::Text("a;b".into()));
    }

    #[test]
    fn specific_rule_wins() {
        let rules = vec![
            Rule { lang: Lang::Any, shift: ShiftReq::Any, from: 0x28, action: Action::Text("x".into()) },
            Rule { lang: Lang::Arabic, shift: ShiftReq::With, from: 0x28, action: Action::Text("@".into()) },
        ];
        assert_eq!(find_rule(&rules, 0x01, 0x28, true).unwrap().action, Action::Text("@".into()));
        assert_eq!(find_rule(&rules, 0x01, 0x28, false).unwrap().action, Action::Text("x".into()));
        assert_eq!(find_rule(&rules, 0x09, 0x28, true).unwrap().action, Action::Text("x".into()));
        assert!(find_rule(&rules, 0x09, 0x29, true).is_none());
    }

    #[test]
    fn upsert_replaces() {
        let mut rules = Vec::new();
        upsert(&mut rules, Rule { lang: Lang::Any, shift: ShiftReq::Any, from: 1, action: Action::Key(2) });
        upsert(&mut rules, Rule { lang: Lang::Any, shift: ShiftReq::Any, from: 1, action: Action::Key(3) });
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].action, Action::Key(3));
    }
}
