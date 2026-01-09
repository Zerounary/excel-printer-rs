use serde_json::{json, Map, Value};

use crate::template::apply_template;
use crate::utils::{is_plain_object, merge_deep};

#[derive(Debug, Clone)]
pub struct NormalizedConfig {
    pub global_style: Value,
    pub variables: Value,
    pub sheets: Vec<Value>,
}

fn get_obj<'a>(v: &'a Value) -> Option<&'a Map<String, Value>> {
    match v {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

fn get_obj_mut<'a>(v: &'a mut Value) -> Option<&'a mut Map<String, Value>> {
    match v {
        Value::Object(m) => Some(m),
        _ => None,
    }
}

fn find_template<'a>(templates: &'a [Value], key: &str) -> Option<&'a Value> {
    templates.iter().find(|t| {
        if let Some(obj) = get_obj(t) {
            if let Some(Value::String(id)) = obj.get("id") {
                if id == key {
                    return true;
                }
            }
            if let Some(Value::String(name)) = obj.get("name") {
                if name == key {
                    return true;
                }
            }
        }
        false
    })
}

pub fn normalize_sheets_config(config: &Value) -> NormalizedConfig {
    if !is_plain_object(config) {
        return NormalizedConfig {
            global_style: Value::Null,
            variables: Value::Null,
            sheets: vec![],
        };
    }

    let global_style = config
        .get("style")
        .filter(|v| is_plain_object(v))
        .cloned()
        .unwrap_or(Value::Null);

    let variables_raw = config
        .get("variables")
        .filter(|v| is_plain_object(v))
        .cloned()
        .or_else(|| config.get("vars").filter(|v| is_plain_object(v)).cloned())
        .unwrap_or(Value::Null);

    let templates = config
        .get("sheetsTemplates")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter(|v| is_plain_object(v)).cloned().collect::<Vec<_>>());

    let instances = variables_raw
        .get("sheets")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter(|v| is_plain_object(v)).cloned().collect::<Vec<_>>());

    if let (Some(template_list), Some(instance_list)) = (templates, instances) {
        // Remove variables.sheets from the global variables (like Node version).
        let mut variables = variables_raw.clone();
        if let Some(obj) = get_obj_mut(&mut variables) {
            obj.remove("sheets");
        }

        let mut sheets = Vec::new();
        for (index, inst) in instance_list.into_iter().enumerate() {
            let template_key = inst
                .get("template")
                .or_else(|| inst.get("sheetsTemplate"))
                .or_else(|| inst.get("templateId"))
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if template_key.is_empty() {
                continue;
            }

            let tmpl = match find_template(&template_list, &template_key) {
                Some(t) => t.clone(),
                None => continue,
            };

            // Determine inst variables: variables|vars|data.
            let inst_vars = inst
                .get("variables")
                .filter(|v| is_plain_object(v))
                .cloned()
                .or_else(|| inst.get("vars").filter(|v| is_plain_object(v)).cloned())
                .or_else(|| inst.get("data").filter(|v| is_plain_object(v)).cloned())
                .unwrap_or(Value::Null);

            let merged_vars = merge_deep(&variables, &inst_vars);

            let sheet_name = inst
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .or_else(|| {
                    tmpl.get("name")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                })
                .unwrap_or_else(|| "Sheet".to_string());

            let sheet_info = json!({
                "name": sheet_name,
                "index": index,
                "template": template_key,
            });
            let sheet_vars = merge_deep(&merged_vars, &json!({"sheet": sheet_info}));

            // Merge template + sheet override fields (exclude special fields).
            let mut sheet_override = inst.clone();
            if let Some(obj) = get_obj_mut(&mut sheet_override) {
                obj.remove("template");
                obj.remove("sheetsTemplate");
                obj.remove("templateId");
                obj.remove("variables");
                obj.remove("vars");
                obj.remove("data");
            }

            let mut merged_sheet = merge_deep(&tmpl, &sheet_override);
            if let Some(obj) = get_obj_mut(&mut merged_sheet) {
                obj.insert("name".to_string(), Value::String(sheet_name));
                obj.insert("_variables".to_string(), sheet_vars);
            }

            sheets.push(merged_sheet);
        }

        return NormalizedConfig {
            global_style,
            variables,
            sheets,
        };
    }

    // Legacy: config.sheets
    if let Some(arr) = config.get("sheets").and_then(|v| v.as_array()) {
        let sheets = arr.iter().filter(|v| is_plain_object(v)).cloned().collect::<Vec<_>>();
        return NormalizedConfig {
            global_style,
            variables: variables_raw,
            sheets,
        };
    }

    // Older single sheet.
    let legacy_sheet = json!({
        "name": config.get("name").or_else(|| config.get("sheetName")).cloned().unwrap_or(Value::String("打印".to_string())),
        "maxColumns": config.get("maxColumns").cloned().unwrap_or(Value::Null),
        "style": config.get("sheetStyle").cloned().unwrap_or(Value::Null),
        "rows": config.get("rows").cloned().unwrap_or(Value::Null)
    });

    NormalizedConfig {
        global_style,
        variables: variables_raw,
        sheets: vec![legacy_sheet],
    }
}

pub fn resolve_sheet_value(sheet: &Value, key: &str, variables: &Value) -> Value {
    if let Some(v) = sheet.get(key) {
        apply_template(v, variables)
    } else {
        Value::Null
    }
}
