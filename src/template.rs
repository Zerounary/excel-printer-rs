use regex::Regex;
use serde_json::Value;

use crate::utils::get_by_path;

fn stringify_maybe(val: &Value) -> String {
    match val {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

fn apply_template_to_string(input: &str, variables: &Value, max_passes: usize) -> String {
    let re = Regex::new(r"\{\{\s*([^}]+?)\s*\}\}").expect("regex");
    let mut cur = input.to_string();
    for _ in 0..max_passes {
        let next = re
            .replace_all(&cur, |caps: &regex::Captures| {
                let expr = caps.get(1).map(|m| m.as_str()).unwrap_or("");
                let v = get_by_path(variables, expr).unwrap_or(&Value::Null);
                stringify_maybe(v)
            })
            .to_string();
        if next == cur {
            return cur;
        }
        cur = next;
    }
    cur
}

pub fn apply_template(input: &Value, variables: &Value) -> Value {
    match input {
        Value::String(s) => Value::String(apply_template_to_string(s, variables, 5)),
        Value::Array(arr) => Value::Array(arr.iter().map(|v| apply_template(v, variables)).collect()),
        Value::Object(map) => {
            if map.len() == 1 {
                if let Some(Value::String(path)) = map.get("$var") {
                    let v = get_by_path(variables, path).unwrap_or(&Value::Null);
                    return apply_template(v, variables);
                }
            }

            let mut out = serde_json::Map::new();
            for (k, v) in map {
                out.insert(k.clone(), apply_template(v, variables));
            }
            Value::Object(out)
        }
        other => other.clone(),
    }
}
