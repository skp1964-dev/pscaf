//! Minimal TOML value renderer matching the reference metadata format.

/// A value that can be written into a TOML document.
#[derive(Clone, Debug, PartialEq)]
pub enum TomlValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<TomlValue>),
}

impl TomlValue {
    /// Render the value the way the reference implementation writes it.
    pub fn render(&self) -> String {
        match self {
            TomlValue::Bool(value) => (if *value { "true" } else { "false" }).to_string(),
            TomlValue::Int(value) => value.to_string(),
            TomlValue::Float(value) => value.to_string(),
            TomlValue::Str(value) => {
                let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\"")
            }
            TomlValue::List(items) => {
                let rendered: Vec<String> = items.iter().map(TomlValue::render).collect();
                format!("[{}]", rendered.join(", "))
            }
        }
    }
}

impl From<&str> for TomlValue {
    fn from(value: &str) -> Self {
        TomlValue::Str(value.to_string())
    }
}

impl From<String> for TomlValue {
    fn from(value: String) -> Self {
        TomlValue::Str(value)
    }
}

impl From<bool> for TomlValue {
    fn from(value: bool) -> Self {
        TomlValue::Bool(value)
    }
}

impl From<Vec<String>> for TomlValue {
    fn from(value: Vec<String>) -> Self {
        TomlValue::List(value.into_iter().map(TomlValue::Str).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_scalars_like_the_reference() {
        assert_eq!(TomlValue::Bool(true).render(), "true");
        assert_eq!(TomlValue::Bool(false).render(), "false");
        assert_eq!(TomlValue::Int(1).render(), "1");
        assert_eq!(TomlValue::from("3.12").render(), "\"3.12\"");
        assert_eq!(TomlValue::from("a\\b\"c").render(), "\"a\\\\b\\\"c\"");
    }

    #[test]
    fn renders_lists_inline() {
        let list = TomlValue::from(vec!["conda-forge".to_string(), "pytorch".to_string()]);
        assert_eq!(list.render(), "[\"conda-forge\", \"pytorch\"]");
    }
}
