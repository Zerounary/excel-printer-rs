use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{anyhow, Result};
use chrono::Local;
use rust_xlsxwriter::{Workbook, XlsxError};
use serde_json::{json, Value};

use crate::config::normalize_sheets_config;
use crate::layout::build_column_widths;
use crate::renderers::{render_form, render_space_row, render_table, render_text, render_title};
use crate::template::apply_template;
use crate::utils::{is_plain_object, normalize_max_columns, to_excel_column_name, merge_styles};

fn resolve_paper_options(paper: &Value) -> (u8, f64) {
    // Match Node presets in src/core/layout.js.
    // A3: 8, totalWidth: 120
    // A4: 9, totalWidth: 98 (BASE_SIX_TOTAL)
    // A5: 11, totalWidth: 80
    // A6: 70, totalWidth: 64
    const DEFAULT_PAPER_SIZE: u8 = 9;
    const DEFAULT_TOTAL_WIDTH: f64 = 98.0;

    if let Some(n) = paper.as_f64() {
        if n.is_finite() {
            let numeric = n
                .floor()
                .max(1.0)
                .min(u8::MAX as f64) as u8;
            return (numeric, DEFAULT_TOTAL_WIDTH);
        }
    }

    if let Some(s) = paper.as_str() {
        let normalized = s.trim().to_uppercase();
        return match normalized.as_str() {
            "A3" => (8, 120.0),
            "A4" => (9, DEFAULT_TOTAL_WIDTH),
            "A5" => (11, 80.0),
            "A6" => (70, 64.0),
            _ => (DEFAULT_PAPER_SIZE, DEFAULT_TOTAL_WIDTH),
        };
    }

    (DEFAULT_PAPER_SIZE, DEFAULT_TOTAL_WIDTH)
}

fn sanitize_file_component(value: &str) -> String {
    value
        .chars()
        .map(|ch| match ch {
            '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => ch,
        })
        .collect()
}

fn ensure_xlsx_extension(name: &str) -> String {
    if name.to_lowercase().ends_with(".xlsx") {
        name.to_string()
    } else {
        format!("{}.xlsx", name)
    }
}

fn today_parts() -> (String, String, String, String) {
    let now = Local::now();
    let year = now.format("%Y").to_string();
    let month = now.format("%m").to_string();
    let day = now.format("%d").to_string();
    let today = format!("{}-{}-{}", year, month, day);
    (today, year, month, day)
}

fn build_filename_template_context(variables: &Value, file_name: &str, base_name: &str) -> Value {
    let (today, year, month, day) = today_parts();

    let mut base = if is_plain_object(variables) {
        variables.clone()
    } else {
        json!({})
    };

    if let Some(map) = base.as_object_mut() {
        map.insert(
            "file".to_string(),
            json!({"name": file_name, "baseName": base_name}),
        );
        map.insert("today".to_string(), Value::String(today.clone()));
        map.insert(
            "date".to_string(),
            json!({"today": today, "year": year, "month": month, "day": day}),
        );
    }

    base
}

fn resolve_name_from_file(base_name_template: &str, file_name: &str, variables: &Value) -> String {
    let ctx = build_filename_template_context(variables, file_name, base_name_template);
    let resolved = apply_template(&Value::String(base_name_template.to_string()), &ctx);
    let name = resolved.as_str().unwrap_or(base_name_template).trim();
    let sanitized = sanitize_file_component(if name.is_empty() { base_name_template } else { name });
    ensure_xlsx_extension(&sanitized)
}

pub fn generate_workbook_from_config(config: &Value) -> Result<Workbook> {
    let normalized = normalize_sheets_config(config);

    let mut workbook = Workbook::new();

    for sheet in normalized.sheets.iter() {
        let sheet_vars = sheet
            .get("_variables")
            .filter(|v| is_plain_object(v))
            .cloned()
            .unwrap_or_else(|| normalized.variables.clone());

        let resolved_max = sheet
            .get("maxColumns")
            .map(|v| apply_template(v, &sheet_vars))
            .unwrap_or(Value::Null);
        let max_columns = normalize_max_columns(&resolved_max);

        let sheet_style = sheet.get("style").filter(|v| is_plain_object(v)).cloned().unwrap_or(Value::Null);
        let merged_global_style = merge_styles(&[normalized.global_style.clone(), sheet_style]);

        let resolved_name = sheet
            .get("name")
            .map(|v| apply_template(v, &sheet_vars))
            .unwrap_or(Value::String("Sheet".to_string()));
        let sheet_name = resolved_name.as_str().unwrap_or("Sheet").to_string();

        let worksheet = workbook.add_worksheet();
        worksheet.set_name(&sheet_name)?;

        // Paper / page setup.
        let resolved_paper = sheet
            .get("paper")
            .or_else(|| sheet.get("paperSize"))
            .map(|v| apply_template(v, &sheet_vars))
            .unwrap_or(Value::Null);
        let (paper_size, paper_total_width) = resolve_paper_options(&resolved_paper);
        worksheet.set_paper_size(paper_size);

        if sheet.get("orientation").and_then(|v| v.as_str()) == Some("landscape") {
            worksheet.set_landscape();
        } else {
            worksheet.set_portrait();
        }

        let fit_to_page = sheet.get("fitToPage").and_then(|v| v.as_bool()).unwrap_or(true);
        if fit_to_page {
            let fit_to_width = sheet.get("fitToWidth").and_then(|v| v.as_u64()).unwrap_or(1) as u16;
            let fit_to_height = sheet.get("fitToHeight").and_then(|v| v.as_u64()).unwrap_or(0) as u16;
            worksheet.set_print_fit_to_pages(fit_to_width, fit_to_height);
        }

        if let Some(scale) = sheet.get("scale").and_then(|v| v.as_u64()) {
            worksheet.set_print_scale(scale as u16);
        }

        let center_h = sheet
            .get("horizontalCentered")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        worksheet.set_print_center_horizontally(center_h);
        let center_v = sheet
            .get("verticalCentered")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        worksheet.set_print_center_vertically(center_v);

        // Apply column widths.
        let total_width = sheet
            .get("totalWidth")
            .and_then(|v| v.as_f64())
            .or(Some(paper_total_width));
        let col_widths = build_column_widths(max_columns, total_width);
        for (i, w) in col_widths.iter().enumerate() {
            worksheet.set_column_width(i as u16, *w)?;
        }

        // Margins.
        if let Some(m) = sheet.get("margins").and_then(|v| v.as_object()) {
            let left = m.get("left").and_then(|v| v.as_f64()).unwrap_or(0.3);
            let right = m.get("right").and_then(|v| v.as_f64()).unwrap_or(0.3);
            let top = m.get("top").and_then(|v| v.as_f64()).unwrap_or(0.4);
            let bottom = m.get("bottom").and_then(|v| v.as_f64()).unwrap_or(0.4);
            let header = m.get("header").and_then(|v| v.as_f64()).unwrap_or(0.2);
            let footer = m.get("footer").and_then(|v| v.as_f64()).unwrap_or(0.2);
            worksheet.set_margins(left, right, top, bottom, header, footer);
        } else {
            worksheet.set_margins(0.3, 0.3, 0.4, 0.4, 0.2, 0.2);
        }

        let mut cursor_row: u32 = 0;

        let rows = sheet.get("rows").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for raw_block in rows.iter() {
            let block = apply_template(raw_block, &sheet_vars);
            let Some(obj) = block.as_object() else { continue };
            let block_type = obj.get("type").and_then(|v| v.as_str()).unwrap_or("");

            match block_type {
                "title" => {
                    let value = obj
                        .get("value")
                        .or_else(|| obj.get("val"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");

                    let style = obj.get("style").cloned().unwrap_or(Value::Null);
                    let merged = merge_styles(&[merged_global_style.clone(), style]);
                    cursor_row = render_title(worksheet, max_columns, cursor_row, value, &merged)?;
                }
                "space-row" => {
                    let count = obj.get("count").and_then(|v| v.as_u64()).unwrap_or(1) as u32;
                    let height = obj.get("height").and_then(|v| v.as_f64());
                    cursor_row = render_space_row(worksheet, max_columns, cursor_row, count, height)?;
                }
                "text" => {
                    let value = obj
                        .get("value")
                        .or_else(|| obj.get("val"))
                        .and_then(|v| v.as_str())
                        .unwrap_or("");
                    let style = obj.get("style").cloned().unwrap_or(Value::Null);
                    let merged = merge_styles(&[merged_global_style.clone(), style]);
                    cursor_row = render_text(worksheet, max_columns, cursor_row, value, &merged)?;
                }
                "form" => {
                    let fields = obj.get("fields").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let style = obj.get("style").cloned().unwrap_or(Value::Null);
                    let field_style = obj.get("fieldStyle").cloned().unwrap_or(Value::Null);
                    let merged = merge_styles(&[merged_global_style.clone(), style]);
                    cursor_row = render_form(worksheet, max_columns, cursor_row, &fields, &merged, &field_style)?;
                }
                "table" => {
                    let headers = obj.get("headers").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let rows = obj.get("rows").and_then(|v| v.as_array()).cloned().unwrap_or_default();
                    let column_widths = obj.get("columnWidths");
                    let merge_header_same = obj.get("mergeHeaderSame").and_then(|v| v.as_bool()).unwrap_or(false);
                    let merge_columns = obj.get("mergeColumns");
                    let style = obj.get("style").cloned().unwrap_or(Value::Null);
                    let header_style = obj.get("headerStyle").cloned().unwrap_or(Value::Null);
                    let body_style = obj.get("bodyStyle").cloned().unwrap_or(Value::Null);
                    let column_styles = obj.get("columnStyles");
                    let row_styles = obj.get("rowStyles");
                    let cell_styles = obj.get("cellStyles");

                    let merged = merge_styles(&[merged_global_style.clone(), style]);
                    cursor_row = render_table(
                        worksheet,
                        max_columns,
                        cursor_row,
                        &headers,
                        &rows,
                        column_widths,
                        merge_header_same,
                        merge_columns,
                        &merged,
                        &header_style,
                        &body_style,
                        column_styles,
                        row_styles,
                        cell_styles,
                    )?;
                }
                _ => {}
            }
        }

        let last_row = if cursor_row == 0 { 0 } else { cursor_row - 1 };
        let last_col = max_columns.saturating_sub(1) as u16;

        // Print area.
        worksheet.set_print_area(0, 0, last_row, last_col);

        // Silence unused warning for `to_excel_column_name` parity.
        let _ = to_excel_column_name(max_columns);
    }

    Ok(workbook)
}

pub fn generate_xlsx_file_from_config_file(config_path: &Path, out_path: &Path) -> Result<PathBuf> {
    let config_str = fs::read_to_string(config_path)?;
    let config: Value = serde_json::from_str(&config_str)?;
    let mut workbook = generate_workbook_from_config(&config)?;
    workbook
        .save(out_path)
        .map_err(|e: XlsxError| anyhow!(e.to_string()))?;
    Ok(out_path.to_path_buf())
}

pub fn generate_xlsx_files_from_config_dir(config_dir: &Path, out_dir: &Path) -> Result<Vec<(PathBuf, PathBuf)>> {
    if !config_dir.is_dir() {
        return Err(anyhow!("configDir is not a directory"));
    }
    fs::create_dir_all(out_dir)?;

    let mut results = Vec::new();
    for entry in fs::read_dir(config_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if path.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()) != Some("json".to_string()) {
            continue;
        }

        let file_name = path.file_name().and_then(|s| s.to_str()).unwrap_or("config.json");
        let base_name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("output");

        let config_str = fs::read_to_string(&path)?;
        let config: Value = serde_json::from_str(&config_str)?;
        let variables = config.get("variables").cloned().unwrap_or(Value::Null);

        let out_file = resolve_name_from_file(base_name, file_name, &variables);
        let out_path = out_dir.join(out_file);

        let mut workbook = generate_workbook_from_config(&config)?;
        workbook
            .save(&out_path)
            .map_err(|e: XlsxError| anyhow!(e.to_string()))?;

        results.push((path, out_path));
    }

    Ok(results)
}
