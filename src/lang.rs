//! Jazyk hry: rozpoznání podle systému a pomůcky pro překlady.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Cs,
    En,
}

/// Text v obou jazycích: (česky, anglicky).
pub type Text = (&'static str, &'static str);

impl Lang {
    /// Přednost má nastavení terminálu, pak systému.
    pub fn detect() -> Lang {
        Lang::from_env(|name| std::env::var(name).ok())
            .or_else(|| Lang::parse(&sys_locale::get_locale()?))
            .unwrap_or(Lang::En)
    }

    /// Pořadí proměnných určuje POSIX, platí první neprázdná.
    fn from_env(var: impl Fn(&str) -> Option<String>) -> Option<Lang> {
        let value = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|name| var(name).filter(|v| !v.is_empty()))?;
        Lang::parse(&value)
    }

    /// `cs_CZ.UTF-8` i `cs-CZ`; „C“ a „POSIX“ o jazyku nic neříkají.
    fn parse(locale: &str) -> Option<Lang> {
        match locale.split(['_', '-', '.', '@']).next()? {
            "" | "C" | "POSIX" => None,
            code if code.eq_ignore_ascii_case("cs") => Some(Lang::Cs),
            _ => Some(Lang::En),
        }
    }

    pub fn other(self) -> Lang {
        self.tr(Lang::En, Lang::Cs)
    }

    /// Název jazyka v něm samotném, ať ho najde i ten, kdo tomu druhému nerozumí.
    pub fn name(self) -> &'static str {
        self.tr("čeština", "English")
    }

    pub fn tr<T>(self, cs: T, en: T) -> T {
        match self {
            Lang::Cs => cs,
            Lang::En => en,
        }
    }

    pub fn of(self, text: Text) -> &'static str {
        self.tr(text.0, text.1)
    }

    pub fn money(self, n: u32) -> String {
        let digits = n.to_string();
        let mut out = String::from("$");
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out.push(self.tr(' ', ','));
            }
            out.push(c);
        }
        out
    }

    /// Od deseti tisíc zaokrouhleně na stovky: `$12,5K`. Jen tam, kde nejde o přesnost.
    pub fn money_short(self, n: u32) -> String {
        if n < 10_000 {
            return self.money(n);
        }
        let hundreds = (n + 50) / 100;
        match hundreds % 10 {
            0 => format!("${}K", hundreds / 10),
            tenth => format!("${}{}{tenth}K", hundreds / 10, self.tr(',', '.')),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_decides_the_language() {
        assert_eq!(Lang::parse("cs_CZ.UTF-8"), Some(Lang::Cs));
        assert_eq!(Lang::parse("cs-CZ"), Some(Lang::Cs));
        assert_eq!(Lang::parse("en_US.UTF-8"), Some(Lang::En));
        assert_eq!(Lang::parse("de"), Some(Lang::En));
        assert_eq!(Lang::parse("C.UTF-8"), None);
        assert_eq!(Lang::parse("POSIX"), None);
    }

    #[test]
    fn environment_follows_posix_order() {
        let env = |vars: &'static [(&str, &str)]| {
            Lang::from_env(|n| vars.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string()))
        };
        assert_eq!(env(&[("LANG", "cs_CZ.UTF-8")]), Some(Lang::Cs));
        assert_eq!(env(&[("LANG", "cs_CZ.UTF-8"), ("LC_ALL", "en_US.UTF-8")]), Some(Lang::En));
        assert_eq!(env(&[("LANG", "cs_CZ.UTF-8"), ("LC_ALL", "")]), Some(Lang::Cs));
        assert_eq!(env(&[]), None);
    }

    #[test]
    fn money_is_grouped() {
        assert_eq!(Lang::Cs.money(5), "$5");
        assert_eq!(Lang::Cs.money(1480), "$1 480");
        assert_eq!(Lang::Cs.money(1234567), "$1 234 567");
        assert_eq!(Lang::En.money(1234567), "$1,234,567");
    }

    #[test]
    fn short_money_starts_at_ten_thousand() {
        assert_eq!(Lang::Cs.money_short(9_999), "$9 999");
        assert_eq!(Lang::Cs.money_short(10_000), "$10K");
        assert_eq!(Lang::Cs.money_short(12_460), "$12,5K");
        assert_eq!(Lang::En.money_short(12_460), "$12.5K");
        assert_eq!(Lang::En.money_short(99_980), "$100K");
        assert_eq!(Lang::Cs.money_short(600_000), "$600K");
    }
}
