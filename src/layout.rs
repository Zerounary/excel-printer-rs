use crate::utils::normalize_max_columns;
use serde_json::Value;

const BASE_SIX_COL_PATTERN: [f64; 6] = [32.0, 14.0, 10.0, 12.0, 12.0, 18.0];
const DEFAULT_MARGIN: (f64, f64, f64, f64, f64, f64) = (0.3, 0.3, 0.4, 0.4, 0.2, 0.2);

pub fn estimate_row_height(text: &str, col_width: f64, base: f64) -> f64 {
    if text.is_empty() {
        return base;
    }
    let approx_chars_per_line = (col_width * 1.6).floor().max(10.0) as usize;
    let mut lines = 0usize;
    for part in text.split(['\r', '\n']) {
        if part.is_empty() {
            lines += 1;
            continue;
        }
        lines += (part.len() + approx_chars_per_line - 1) / approx_chars_per_line;
    }
    let extra = if lines > 1 { (lines - 1) as f64 * 14.0 } else { 0.0 };
    (base + extra).min(120.0)
}

fn base_six_total() -> f64 {
    BASE_SIX_COL_PATTERN.iter().sum()
}

pub fn build_column_widths(max_columns: u16, requested_total: Option<f64>) -> Vec<f64> {
    if max_columns == 0 {
        return vec![];
    }
    let base = if max_columns == 6 {
        base_six_total()
    } else {
        max_columns as f64 * 14.0
    };
    let target_total = requested_total.unwrap_or(base).max(base);

    if max_columns == 6 {
        let ratio = target_total / base_six_total();
        return BASE_SIX_COL_PATTERN
            .iter()
            .map(|w| (w * ratio * 100.0).round() / 100.0)
            .collect();
    }

    let even = target_total / max_columns as f64;
    (0..max_columns)
        .map(|_| (even * 100.0).round() / 100.0)
        .collect()
}

pub fn default_margins() -> (f64, f64, f64, f64, f64, f64) {
    DEFAULT_MARGIN
}

pub fn normalize_max_columns_value(val: &Value) -> u16 {
    normalize_max_columns(val)
}
