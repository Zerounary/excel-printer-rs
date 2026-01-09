use serde_json::Value;

pub fn is_plain_object(val: &Value) -> bool {
    matches!(val, Value::Object(_))
}

pub fn get_by_path<'a>(obj: &'a Value, path: &str) -> Option<&'a Value> {
    if path.trim().is_empty() {
        return None;
    }

    let mut cur = obj;
    for part in path.split('.').map(str::trim).filter(|s| !s.is_empty()) {
        match cur {
            Value::Object(map) => {
                cur = map.get(part)?;
            }
            Value::Array(arr) => {
                let idx: usize = part.parse().ok()?;
                cur = arr.get(idx)?;
            }
            _ => return None,
        }
    }

    Some(cur)
}

pub fn normalize_max_columns(val: &Value) -> u16 {
    match val {
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                if i >= 1 {
                    return i.min(u16::MAX as i64) as u16;
                }
            }
            if let Some(f) = n.as_f64() {
                if f.is_finite() && f >= 1.0 {
                    return (f.floor() as i64).min(u16::MAX as i64) as u16;
                }
            }
            6
        }
        _ => 6,
    }
}

pub fn to_excel_column_name(col_number_1_indexed: u16) -> String {
    let mut n = col_number_1_indexed as u32;
    let mut name = String::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        name.insert(0, (b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    name
}

pub fn merge_deep(base: &Value, override_val: &Value) -> Value {
    match (base, override_val) {
        (Value::Object(a), Value::Object(b)) => {
            let mut out = a.clone();
            for (k, v) in b {
                if let Some(existing) = out.get(k) {
                    if matches!(existing, Value::Object(_)) && matches!(v, Value::Object(_)) {
                        out.insert(k.clone(), merge_deep(existing, v));
                        continue;
                    }
                }
                out.insert(k.clone(), v.clone());
            }
            Value::Object(out)
        }
        (Value::Null, _) => override_val.clone(),
        (_, Value::Null) => base.clone(),
        (_, _) => override_val.clone(),
    }
}

pub fn merge_styles(styles: &[Value]) -> Value {
    let mut out = Value::Object(serde_json::Map::new());
    for style in styles {
        if !is_plain_object(style) {
            continue;
        }
        out = merge_deep(&out, style);
    }
    out
}
