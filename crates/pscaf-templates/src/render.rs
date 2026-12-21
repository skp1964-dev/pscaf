//! Deterministic template renderer used by stack plugins.
//!
//! Syntax (deliberately tiny, no expressions):
//!
//! - `{{ key }}` inserts a string value.
//! - `{% if key %} ... {% else %} ... {% endif %}` keeps or drops a block;
//!   `key` must be a boolean. Blocks nest.
//!
//! Everything else is copied verbatim. An unknown variable, a non-boolean
//! condition or an unbalanced block is an error, never silent output.

use std::collections::BTreeMap;
use std::fmt;

/// A value a template can interpolate or test.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Str(String),
    Bool(bool),
}

impl From<&str> for Value {
    fn from(value: &str) -> Self {
        Value::Str(value.to_string())
    }
}

impl From<String> for Value {
    fn from(value: String) -> Self {
        Value::Str(value)
    }
}

impl From<bool> for Value {
    fn from(value: bool) -> Self {
        Value::Bool(value)
    }
}

/// The variables available to one render.
#[derive(Clone, Debug, Default)]
pub struct Context {
    values: BTreeMap<String, Value>,
}

impl Context {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a variable.
    pub fn with(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.values.insert(key.to_string(), value.into());
        self
    }

    fn get(&self, key: &str) -> Option<&Value> {
        self.values.get(key)
    }
}

/// A template error with its cause.
#[derive(Debug)]
pub struct RenderError(String);

impl RenderError {
    pub fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for RenderError {}

struct Frame {
    parent_active: bool,
    condition: bool,
    in_else: bool,
}

fn active(frames: &[Frame]) -> bool {
    match frames.last() {
        None => true,
        Some(frame) => {
            frame.parent_active
                && if frame.in_else {
                    !frame.condition
                } else {
                    frame.condition
                }
        }
    }
}

fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) if first.is_ascii_alphabetic() || first == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn find_next(text: &str) -> Option<usize> {
    let variable = text.find("{{");
    let directive = text.find("{%");
    match (variable, directive) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    }
}

fn boolean(context: &Context, key: &str) -> Result<bool, RenderError> {
    match context.get(key) {
        Some(Value::Bool(flag)) => Ok(*flag),
        Some(Value::Str(_)) => Err(RenderError::new(format!(
            "template condition '{key}' is not a boolean"
        ))),
        None => Err(RenderError::new(format!(
            "unknown template condition '{key}'"
        ))),
    }
}

/// Render one template.
pub fn render(template: &str, context: &Context) -> Result<String, RenderError> {
    let mut out = String::new();
    let mut rest = template;
    let mut frames: Vec<Frame> = Vec::new();

    while let Some(index) = find_next(rest) {
        let (before, tail) = rest.split_at(index);
        if active(&frames) {
            out.push_str(before);
        }
        if let Some(variable) = tail.strip_prefix("{{") {
            let end = variable
                .find("}}")
                .ok_or_else(|| RenderError::new("unclosed {{ in template"))?
                + 2;
            let inner = variable[..end - 2].trim();
            if active(&frames) {
                if is_identifier(inner) {
                    match context.get(inner) {
                        Some(Value::Str(text)) => out.push_str(text),
                        Some(Value::Bool(flag)) => {
                            out.push_str(if *flag { "true" } else { "false" })
                        }
                        None => {
                            return Err(RenderError::new(format!(
                                "unknown template variable '{inner}'"
                            )))
                        }
                    }
                } else {
                    out.push_str(&tail[..end + 2]);
                }
            }
            rest = &tail[end + 2..];
        } else {
            let end = tail[2..]
                .find("%}")
                .ok_or_else(|| RenderError::new("unclosed {% in template"))?
                + 2;
            let inner = tail[2..end].trim();
            let mut parts = inner.split_whitespace();
            match parts.next() {
                Some("if") => {
                    let key = parts
                        .next()
                        .ok_or_else(|| RenderError::new("{% if %} needs a condition"))?;
                    if parts.next().is_some() || !is_identifier(key) {
                        return Err(RenderError::new(format!(
                            "invalid template condition '{key}'"
                        )));
                    }
                    let parent_active = active(&frames);
                    let condition = if parent_active {
                        boolean(context, key)?
                    } else {
                        false
                    };
                    frames.push(Frame {
                        parent_active,
                        condition,
                        in_else: false,
                    });
                }
                Some("else") => {
                    let frame = frames
                        .last_mut()
                        .ok_or_else(|| RenderError::new("{% else %} without {% if %}"))?;
                    if frame.in_else {
                        return Err(RenderError::new("duplicate {% else %}"));
                    }
                    frame.in_else = true;
                }
                Some("endif") => {
                    frames
                        .pop()
                        .ok_or_else(|| RenderError::new("{% endif %} without {% if %}"))?;
                }
                _ => {
                    return Err(RenderError::new(format!(
                        "unknown template directive '{{% {inner} %}}'"
                    )))
                }
            }
            rest = &tail[end + 2..];
        }
    }

    if !frames.is_empty() {
        return Err(RenderError::new("unclosed {% if %} in template"));
    }
    if active(&frames) {
        out.push_str(rest);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context {
        Context::new()
            .with("name", "demo")
            .with("today", "2026-12-21")
            .with("envrc", true)
            .with("expo", false)
    }

    #[test]
    fn substitutes_variables() {
        let out = render("# {{ name }} on {{ today }}\n", &context()).unwrap();
        assert_eq!(out, "# demo on 2026-12-21\n");
    }

    #[test]
    fn keeps_and_drops_conditional_blocks() {
        let template = "a\n{% if envrc %}envrc\n{% else %}no envrc\n{% endif %}b\n";
        assert_eq!(render(template, &context()).unwrap(), "a\nenvrc\nb\n");
        let template = "{% if expo %}expo{% else %}cli{% endif %}";
        assert_eq!(render(template, &context()).unwrap(), "cli");
    }

    #[test]
    fn nests_blocks() {
        let template = "{% if envrc %}{% if expo %}x{% else %}y{% endif %}{% endif %}";
        assert_eq!(render(template, &context()).unwrap(), "y");
    }

    #[test]
    fn leaves_literal_braces_alone() {
        let out = render("int main(void) {\n  return 0;\n}\n", &context()).unwrap();
        assert_eq!(out, "int main(void) {\n  return 0;\n}\n");
        let out = render("{{ not an identifier }}", &context()).unwrap();
        assert_eq!(out, "{{ not an identifier }}");
    }

    #[test]
    fn reports_errors() {
        assert!(render("{{ missing }}", &context()).is_err());
        assert!(render("{% if name %}x{% endif %}", &context()).is_err());
        assert!(render("{% if expo %}x", &context()).is_err());
        assert!(render("{% else %}", &context()).is_err());
        assert!(render("{% nope %}", &context()).is_err());
    }
}
