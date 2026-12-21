//! The `[_.pscaf]` metadata block stored in `mise.toml`.

use crate::error::Result;
use crate::project::Project;
use crate::toml_value::TomlValue;

/// Render the `[_.pscaf]` tables (ignored by mise itself).
pub fn pscaf_metadata_block(stack: &str, created: &str, options: &[(String, TomlValue)]) -> String {
    let mut lines = vec![
        "[_.pscaf]".to_string(),
        format!("stack = {}", TomlValue::from(stack).render()),
        "schema = 1".to_string(),
        format!("created = {}", TomlValue::from(created).render()),
    ];
    if !options.is_empty() {
        lines.push(String::new());
        lines.push("[_.pscaf.options]".to_string());
        for (key, value) in options {
            lines.push(format!("{key} = {}", value.render()));
        }
    }
    lines.join("\n") + "\n"
}

/// Append `[_.pscaf]` metadata to `mise.toml` when not already present.
///
/// Legacy `[_.prj]` metadata from projects scaffolded before the rename is
/// accepted too, so it is never duplicated.
pub fn write_pscaf_metadata(project: &Project) -> Result<()> {
    let Some(stack) = project.stack.as_deref() else {
        return Ok(());
    };
    let path = project.dir.join("mise.toml");
    if !path.exists() {
        return Ok(());
    }
    let text = std::fs::read_to_string(&path)?;
    let Ok(data) = text.parse::<toml::Table>() else {
        return Ok(());
    };
    if let Some(under) = data.get("_").and_then(|value| value.as_table()) {
        for key in ["pscaf", "prj"] {
            if let Some(existing) = under.get(key).and_then(|value| value.as_table()) {
                let has_stack = match existing.get("stack") {
                    Some(toml::Value::String(stack)) => !stack.is_empty(),
                    Some(_) => true,
                    None => false,
                };
                if has_stack {
                    return Ok(());
                }
            }
        }
    }
    let block = pscaf_metadata_block(stack, &project.today, &project.options);
    let new_text = format!("{}\n\n{}", text.trim_end(), block);
    std::fs::write(path, new_text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::pscaf_metadata_block;
    use crate::TomlValue;

    #[test]
    fn block_matches_reference_format() {
        let options = vec![
            ("python".to_string(), TomlValue::from("3.11")),
            (
                "channels".to_string(),
                TomlValue::from(vec!["conda-forge".to_string()]),
            ),
        ];
        let block = pscaf_metadata_block("pixi", "2026-12-21", &options);
        assert_eq!(
            block,
            "[_.pscaf]\nstack = \"pixi\"\nschema = 1\ncreated = \"2026-12-21\"\n\n[_.pscaf.options]\npython = \"3.11\"\nchannels = [\"conda-forge\"]\n"
        );
    }

    #[test]
    fn block_without_options() {
        let block = pscaf_metadata_block("uv", "2026-12-21", &[]);
        assert_eq!(
            block,
            "[_.pscaf]\nstack = \"uv\"\nschema = 1\ncreated = \"2026-12-21\"\n"
        );
    }
}
