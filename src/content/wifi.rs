//! Wireless networks.

use std::fmt;

use super::{bad, guarded, line, pairs};
use crate::error::{Error, Wrong};

/// How a wireless network is locked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Lock {
    /// WPA, WPA2 or WPA3 with a password.
    #[default]
    Wpa,
    /// WEP, long broken.
    Wep,
    /// Not at all.
    Open,
    /// Something else, by its name: `WPA2-EAP`. What it needs goes into `more`.
    Other(String),
}

/// A wireless network. Its password is not shown by `{:?}`.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Wifi {
    /// Its name, up to 32 bytes.
    pub name: String,
    /// 8 to 63 letters of ASCII for WPA.
    pub password: String,
    /// How it is locked.
    pub lock: Lock,
    /// It does not say its name by itself.
    pub hidden: bool,
    /// Other fields, by their names: `("I", "user")`.
    pub more: Vec<(String, String)>,
}

impl fmt::Debug for Wifi {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let more: Vec<&str> = self.more.iter().map(|m| m.0.as_str()).collect();
        f.debug_struct("Wifi")
            .field("name", &self.name)
            .field("lock", &self.lock)
            .field("hidden", &self.hidden)
            .field("more", &more)
            .finish_non_exhaustive()
    }
}

impl Wifi {
    pub(super) fn text(&self) -> Result<String, Error> {
        if !(1..=32).contains(&self.name.len()) {
            return Err(bad("name", Wrong::Length));
        }
        let password = self.password.as_str();
        let sort = match &self.lock {
            Lock::Wpa => {
                let raw = password.len() == 64 && password.bytes().all(|b| b.is_ascii_hexdigit());
                if !raw && !(8..=63).contains(&password.len()) {
                    return Err(bad("password", Wrong::Length));
                }
                "WPA"
            }
            Lock::Wep if password.is_empty() => return Err(bad("password", Wrong::Length)),
            Lock::Wep => "WEP",
            Lock::Open if !password.is_empty() => return Err(bad("password", Wrong::Value)),
            Lock::Open => "nopass",
            Lock::Other(name) => {
                line("lock", name, 1, 30)?;
                name
            }
        };
        let mut all = vec![("T", sort), ("S", &self.name)];
        if !password.is_empty() {
            all.push(("P", password));
        }
        if self.hidden {
            all.push(("H", "true"));
        }
        for (name, value) in &self.more {
            let good = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric());
            if !good || all.iter().any(|a| a.0 == name) {
                return Err(bad("more", Wrong::Value));
            }
            all.push((name, value));
        }
        let mut text = "WIFI:".to_owned();
        for (name, value) in all {
            if value.chars().any(char::is_control) {
                let field = match name {
                    "S" => "name",
                    "P" => "password",
                    _ => "more",
                };
                return Err(bad(field, Wrong::Letter));
            }
            text.push_str(&format!("{name}:{};", guarded(value, "\\;,:\"")));
        }
        text.push(';');
        Ok(text)
    }

    pub(super) fn read(rest: &str) -> Result<Self, Error> {
        let mut all = Self {
            lock: Lock::Open,
            ..Self::default()
        };
        for (name, value) in pairs(rest) {
            match name.as_str() {
                "T" => {
                    all.lock = match value.to_ascii_uppercase().as_str() {
                        "WPA" | "WPA2" | "WPA3" | "SAE" | "WPA/WPA2" => Lock::Wpa,
                        "WEP" => Lock::Wep,
                        "" | "NOPASS" => Lock::Open,
                        _ => Lock::Other(value),
                    }
                }
                "S" => all.name = value,
                "P" => all.password = value,
                "H" if value.eq_ignore_ascii_case("true") => all.hidden = true,
                "H" if value.eq_ignore_ascii_case("false") => {}
                _ => all.more.push((name, value)),
            }
        }
        if all.name.is_empty() {
            return Err(bad("name", Wrong::Length));
        }
        Ok(all)
    }
}
