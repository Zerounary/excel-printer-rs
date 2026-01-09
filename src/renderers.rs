use anyhow::Result;
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Worksheet};
use serde_json::Value;

use crate::layout::estimate_row_height;
use crate::styles::apply_style_to_format;
use crate::utils::merge_styles;

pub fn merge_across(
    worksheet: &mut Worksheet,
    row: u32,
    col_start: u16,
    col_end: u16,
    value: &str,
    format: &Format,
) -> Result<()> {
    if col_end > col_start {
        worksheet.merge_range(row, col_start, row, col_end, value, format)?;
    } else {
        worksheet.write_with_format(row, col_start, value, format)?;
    }
    Ok(())
}

pub fn render_title(
    worksheet: &mut Worksheet,
    max_columns: u16,
    cursor_row: u32,
    value: &str,
    style: &Value,
) -> Result<u32> {
    let base = Format::new()
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_font_name("宋体")
        .set_font_size(16.0)
        .set_bold()
        .set_text_wrap();
    let fmt = apply_style_to_format(base, style);

    merge_across(worksheet, cursor_row, 0, max_columns.saturating_sub(1), value, &fmt)?;
    worksheet.set_row_height(cursor_row, 30.0)?;
    Ok(cursor_row + 1)
}

pub fn render_space_row(
    worksheet: &mut Worksheet,
    max_columns: u16,
    cursor_row: u32,
    count: u32,
    height: Option<f64>,
) -> Result<u32> {
    let n = count.max(1);
    let format = Format::new().set_border(FormatBorder::Thin);
    for i in 0..n {
        let r = cursor_row + i;
        merge_across(worksheet, r, 0, max_columns.saturating_sub(1), "", &format)?;
        if let Some(h) = height {
            if h > 0.0 {
                worksheet.set_row_height(r, h)?;
            }
        }
    }
    Ok(cursor_row + n)
}

pub fn render_text(worksheet: &mut Worksheet, max_columns: u16, cursor_row: u32, value: &str, style: &Value) -> Result<u32> {
    let base = Format::new()
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_font_name("宋体")
        .set_font_size(11.0)
        .set_border(FormatBorder::Thin);

    let fmt = apply_style_to_format(base, style);

    merge_across(worksheet, cursor_row, 0, max_columns.saturating_sub(1), value, &fmt)?;

    // Estimate height based on total width.
    let total_width = max_columns as f64 * 14.0;
    let h = estimate_row_height(value, total_width, 18.0);
    worksheet.set_row_height(cursor_row, h)?;

    Ok(cursor_row + 1)
}

pub fn render_form(
    worksheet: &mut Worksheet,
    max_columns: u16,
    cursor_row: u32,
    fields: &[Value],
    style: &Value,
    field_style: &Value,
) -> Result<u32> {
    let per_row = 2u16;
    let field_width = max_columns / per_row;
    let remainder = max_columns - field_width * per_row;

    let mut row = cursor_row;
    for (i, field) in fields.iter().enumerate() {
        let idx_in_row = (i as u16) % per_row;
        if idx_in_row == 0 && i != 0 {
            row += 1;
        }

        let left_width = if idx_in_row == 0 {
            field_width + remainder
        } else {
            field_width
        };
        let col_start = if idx_in_row == 0 { 0 } else { field_width + remainder };
        let col_end = (col_start + left_width).saturating_sub(1).min(max_columns.saturating_sub(1));

        let label = field.get("label").and_then(|v| v.as_str()).unwrap_or("");
        let val = field.get("value").and_then(|v| v.as_str()).unwrap_or("");
        let text = if val.is_empty() {
            format!("{}：", label)
        } else {
            format!("{}：{}", label, val)
        };

        let merged_style = merge_styles(&[
            style.clone(),
            field_style.clone(),
            field.get("style").cloned().unwrap_or(Value::Null),
        ]);

        let base = Format::new()
            .set_align(FormatAlign::Left)
            .set_align(FormatAlign::VerticalCenter)
            .set_text_wrap()
            .set_font_name("宋体")
            .set_font_size(11.0)
            .set_border(FormatBorder::Thin);
        let fmt = apply_style_to_format(base, &merged_style);

        merge_across(worksheet, row, col_start, col_end, &text, &fmt)?;
    }

    worksheet.set_row_height(row, 20.0)?;
    Ok(row + 1)
}

pub fn render_table(
    worksheet: &mut Worksheet,
    max_columns: u16,
    cursor_row: u32,
    headers: &[Value],
    rows: &[Value],
    column_widths: Option<&Value>,
    merge_header_same: bool,
    merge_columns: Option<&Value>,
    style: &Value,
    header_style: &Value,
    body_style: &Value,
    column_styles: Option<&Value>,
    row_styles: Option<&Value>,
    cell_styles: Option<&Value>,
) -> Result<u32> {
    // Column widths.
    if let Some(cw) = column_widths {
        if let Some(arr) = cw.as_array() {
            for (i, v) in arr.iter().enumerate().take(max_columns as usize) {
                if let Some(w) = v.as_f64() {
                    if w > 0.0 {
                        worksheet.set_column_width(i as u16, w)?;
                    }
                }
            }
        } else if let Some(map) = cw.as_object() {
            let header_labels: Vec<String> = (0..max_columns)
                .map(|i| headers.get(i as usize).and_then(|v| v.as_str()).unwrap_or("").to_string())
                .collect();

            for (k, v) in map {
                let Some(w) = v.as_f64() else { continue };
                if w <= 0.0 {
                    continue;
                }
                let mut idx: Option<usize> = None;
                if let Ok(n) = k.parse::<usize>() {
                    if n >= 1 {
                        idx = Some(n - 1);
                    }
                } else {
                    idx = header_labels.iter().position(|h| h == k);
                }
                if let Some(i) = idx {
                    if i < max_columns as usize {
                        worksheet.set_column_width(i as u16, w)?;
                    }
                }
            }
        }
    }

    let header_labels: Vec<String> = (0..max_columns)
        .map(|i| headers.get(i as usize).and_then(|v| v.as_str()).unwrap_or("").to_string())
        .collect();

    // Build mergeColumns set.
    let mut merge_column_set = std::collections::BTreeSet::<u16>::new();
    if let Some(mc) = merge_columns {
        if let Some(arr) = mc.as_array() {
            for item in arr {
                if let Some(n) = item.as_u64() {
                    let idx = n as i64;
                    if idx >= 1 && idx <= max_columns as i64 {
                        merge_column_set.insert(idx as u16);
                    }
                    continue;
                }
                if let Some(s) = item.as_str() {
                    if let Some(pos) = header_labels.iter().position(|h| h == s) {
                        merge_column_set.insert(pos as u16 + 1);
                    }
                }
            }
        }
    }

    let mut row = cursor_row;

    // Header row.
    for c in 0..max_columns {
        let key = format!("0,{}", c + 1);
        let col_style = column_styles
            .and_then(|v| v.as_array())
            .and_then(|arr| arr.get(c as usize))
            .cloned()
            .unwrap_or(Value::Null);
        let cell_style = cell_styles
            .and_then(|v| v.as_object())
            .and_then(|m| m.get(&key))
            .cloned()
            .unwrap_or(Value::Null);

        let merged = merge_styles(&[style.clone(), header_style.clone(), col_style, cell_style]);

        let base = Format::new()
            .set_align(FormatAlign::Center)
            .set_align(FormatAlign::VerticalCenter)
            .set_text_wrap()
            .set_font_name("宋体")
            .set_font_size(11.0)
            .set_bold()
            .set_border(FormatBorder::Thin);
        let fmt = apply_style_to_format(base, &merged);

        worksheet.write_with_format(row, c, &header_labels[c as usize], &fmt)?;
    }
    worksheet.set_row_height(row, 22.0)?;

    // Merge identical adjacent headers if requested.
    if merge_header_same {
        let mut start = 0u16;
        while start < max_columns {
            let label = &header_labels[start as usize];
            let mut end = start;
            while end + 1 < max_columns && header_labels[(end + 1) as usize] == *label {
                end += 1;
            }
            if end > start {
                // Merge. Use same merged style as the start cell.
                let key = format!("0,{}", start + 1);
                let col_style = column_styles
                    .and_then(|v| v.as_array())
                    .and_then(|arr| arr.get(start as usize))
                    .cloned()
                    .unwrap_or(Value::Null);
                let cell_style = cell_styles
                    .and_then(|v| v.as_object())
                    .and_then(|m| m.get(&key))
                    .cloned()
                    .unwrap_or(Value::Null);
                let merged = merge_styles(&[style.clone(), header_style.clone(), col_style, cell_style]);

                let base = Format::new()
                    .set_align(FormatAlign::Center)
                    .set_align(FormatAlign::VerticalCenter)
                    .set_text_wrap()
                    .set_font_name("宋体")
                    .set_font_size(11.0)
                    .set_bold()
                    .set_border(FormatBorder::Thin);
                let fmt = apply_style_to_format(base, &merged);
                worksheet.merge_range(row, start, row, end, label, &fmt)?;
            }
            start = end + 1;
        }
    }

    row += 1;

    // Body rows.
    let mut filled_rows: Vec<Vec<String>> = rows
        .iter()
        .map(|r| {
            let arr = r.as_array();
            (0..max_columns)
                .map(|i| {
                    arr.and_then(|a| a.get(i as usize))
                        .map(|v| match v {
                            Value::String(s) => s.clone(),
                            Value::Null => "".to_string(),
                            _ => v.to_string(),
                        })
                        .unwrap_or_else(|| "".to_string())
                })
                .collect::<Vec<_>>()
        })
        .collect();

    // Node mergeColumns step 1: for merge columns, fill blank values with last non-empty.
    if !merge_column_set.is_empty() {
        let mut last: std::collections::HashMap<u16, String> = std::collections::HashMap::new();
        for r in filled_rows.iter_mut() {
            for c1 in merge_column_set.iter().copied() {
                let idx = (c1 - 1) as usize;
                let v = r.get(idx).cloned().unwrap_or_default();
                if v.is_empty() {
                    if let Some(prev) = last.get(&c1).cloned() {
                        if idx < r.len() {
                            r[idx] = prev;
                        }
                    }
                } else {
                    last.insert(c1, v);
                }
            }
        }
    }

    for (idx, data_row) in filled_rows.iter().enumerate() {
        let table_row_index = idx + 1;
        for c in 0..max_columns {
            let key = format!("{},{}", table_row_index, c + 1);
            let col_style = column_styles
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.get(c as usize))
                .cloned()
                .unwrap_or(Value::Null);
            let row_style = row_styles
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.get(idx))
                .cloned()
                .unwrap_or(Value::Null);
            let cell_style = cell_styles
                .and_then(|v| v.as_object())
                .and_then(|m| m.get(&key))
                .cloned()
                .unwrap_or(Value::Null);

            let merged = merge_styles(&[style.clone(), body_style.clone(), col_style, row_style, cell_style]);

            let mut base = Format::new()
                .set_align(FormatAlign::Center)
                .set_align(FormatAlign::VerticalCenter)
                .set_text_wrap()
                .set_font_name("宋体")
                .set_font_size(11.0)
                .set_border(FormatBorder::Thin);
            if c == 0 {
                base = base.set_align(FormatAlign::Left);
            }
            let fmt = apply_style_to_format(base, &merged);

            worksheet.write_with_format(row, c, &data_row[c as usize], &fmt)?;
        }

            // Approximate row height from first column.
        let first_text = &data_row[0];
        let h = estimate_row_height(first_text, 30.0, 20.0);
        worksheet.set_row_height(row, h)?;

        row += 1;
    }

    // Node mergeColumns step 2: merge consecutive identical values vertically.
    if !merge_column_set.is_empty() && !filled_rows.is_empty() {
        let first_data_row = cursor_row + 1;
        for col_1based in merge_column_set.iter().copied() {
            let col = (col_1based - 1) as u16;
            let mut seg_start: usize = 0;
            let mut seg_val: &str = filled_rows[0][col as usize].as_str();

            for i in 1..=filled_rows.len() {
                let cur_val = if i < filled_rows.len() {
                    filled_rows[i][col as usize].as_str()
                } else {
                    "__END__"
                };
                if cur_val != seg_val {
                    let seg_end = i.saturating_sub(1);
                    if seg_end > seg_start && !seg_val.is_empty() {
                        // Recreate format for the first row in the segment.
                        let table_row_index = seg_start + 1;
                        let key = format!("{},{}", table_row_index, col_1based);
                        let col_style = column_styles
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.get(col as usize))
                            .cloned()
                            .unwrap_or(Value::Null);
                        let row_style = row_styles
                            .and_then(|v| v.as_array())
                            .and_then(|arr| arr.get(seg_start))
                            .cloned()
                            .unwrap_or(Value::Null);
                        let cell_style = cell_styles
                            .and_then(|v| v.as_object())
                            .and_then(|m| m.get(&key))
                            .cloned()
                            .unwrap_or(Value::Null);

                        let merged = merge_styles(&[
                            style.clone(),
                            body_style.clone(),
                            col_style,
                            row_style,
                            cell_style,
                        ]);

                        let mut base = Format::new()
                            .set_align(FormatAlign::Center)
                            .set_align(FormatAlign::VerticalCenter)
                            .set_text_wrap()
                            .set_font_name("宋体")
                            .set_font_size(11.0)
                            .set_border(FormatBorder::Thin);
                        if col == 0 {
                            base = base.set_align(FormatAlign::Left);
                        }
                        let fmt = apply_style_to_format(base, &merged);

                        worksheet.merge_range(
                            first_data_row + seg_start as u32,
                            col,
                            first_data_row + seg_end as u32,
                            col,
                            seg_val,
                            &fmt,
                        )?;
                    }

                    seg_start = i;
                    seg_val = cur_val;
                }
            }
        }
    }

    Ok(row)
}
