//! Minimal JSONC support: comments and trailing commas.

/// Strip `//` and `/* */` comments and trailing commas outside strings.
pub fn strip(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;
    while index < chars.len() {
        let current = chars[index];
        if in_string {
            out.push(current);
            if escaped {
                escaped = false;
            } else if current == '\\' {
                escaped = true;
            } else if current == '"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        match current {
            '"' => {
                in_string = true;
                out.push(current);
                index += 1;
            }
            '/' if index + 1 < chars.len() && chars[index + 1] == '/' => {
                while index < chars.len() && chars[index] != '\n' {
                    index += 1;
                }
            }
            '/' if index + 1 < chars.len() && chars[index + 1] == '*' => {
                index += 2;
                while index + 1 < chars.len() && !(chars[index] == '*' && chars[index + 1] == '/') {
                    index += 1;
                }
                index = (index + 2).min(chars.len());
            }
            _ => {
                out.push(current);
                index += 1;
            }
        }
    }
    remove_trailing_commas(&out)
}

fn remove_trailing_commas(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut index = 0;
    let mut in_string = false;
    let mut escaped = false;
    while index < chars.len() {
        let current = chars[index];
        if in_string {
            out.push(current);
            if escaped {
                escaped = false;
            } else if current == '\\' {
                escaped = true;
            } else if current == '"' {
                in_string = false;
            }
            index += 1;
            continue;
        }
        if current == '"' {
            in_string = true;
            out.push(current);
            index += 1;
            continue;
        }
        if current == ',' {
            let mut lookahead = index + 1;
            while lookahead < chars.len() && chars[lookahead].is_whitespace() {
                lookahead += 1;
            }
            if lookahead < chars.len() && (chars[lookahead] == ']' || chars[lookahead] == '}') {
                index += 1;
                continue;
            }
        }
        out.push(current);
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::strip;

    #[test]
    fn removes_comments_and_trailing_commas() {
        let input = r#"{
  // a line comment
  "url": "https://example.com//not-a-comment",
  /* block */
  "list": [1, 2,],
}"#;
        let output = strip(input);
        let parsed: serde_json::Value = serde_json::from_str(&output).unwrap();
        assert_eq!(parsed["url"], "https://example.com//not-a-comment");
        assert_eq!(parsed["list"][1], 2);
    }

    #[test]
    fn keeps_escaped_quotes() {
        let input = r#"{"text": "a \"quoted\" // value",}"#;
        let parsed: serde_json::Value = serde_json::from_str(&strip(input)).unwrap();
        assert_eq!(parsed["text"], "a \"quoted\" // value");
    }
}
