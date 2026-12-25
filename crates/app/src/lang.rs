//! English and Portuguese. Each text is written next to its translation.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Pt,
}

impl Lang {
    pub fn t(self, en: &'static str, pt: &'static str) -> &'static str {
        match self {
            Lang::En => en,
            Lang::Pt => pt,
        }
    }

    pub fn code(self) -> &'static str {
        self.t("en", "pt")
    }

    pub fn from_code(code: &str) -> Self {
        if code.to_ascii_lowercase().starts_with("pt") {
            Lang::Pt
        } else {
            Lang::En
        }
    }
}
