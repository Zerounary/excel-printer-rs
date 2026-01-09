use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, FormatPattern};
use serde_json::Value;

use crate::utils::is_plain_object;

pub fn thin_border_format() -> Format {
    Format::new().set_border(FormatBorder::Thin)
}

fn parse_argb_color(argb: &str) -> Option<Color> {
    let s = argb.trim();
    if s.len() == 8 {
        if let Ok(rgb) = u32::from_str_radix(&s[2..], 16) {
            return Some(Color::RGB(rgb));
        }
    }
    if s.len() == 6 {
        if let Ok(rgb) = u32::from_str_radix(s, 16) {
            return Some(Color::RGB(rgb));
        }
    }
    None
}

fn parse_exceljs_color(val: &Value) -> Option<Color> {
    val.get("argb")
        .and_then(|v| v.as_str())
        .and_then(parse_argb_color)
}

fn border_from_style_str(style: &str) -> Option<FormatBorder> {
    match style.trim().to_lowercase().as_str() {
        "thin" => Some(FormatBorder::Thin),
        "medium" => Some(FormatBorder::Medium),
        "thick" => Some(FormatBorder::Thick),
        "dashed" => Some(FormatBorder::Dashed),
        "dotted" => Some(FormatBorder::Dotted),
        "double" => Some(FormatBorder::Double),
        "hair" => Some(FormatBorder::Hair),
        _ => None,
    }
}

fn apply_border_side(
    mut fmt: Format,
    side: &str,
    side_obj: &Value,
) -> Format {
    let border_style = side_obj
        .get("style")
        .and_then(|v| v.as_str())
        .and_then(border_from_style_str);
    let border_color = side_obj.get("color").and_then(parse_exceljs_color);

    if let Some(b) = border_style {
        fmt = match side {
            "top" => fmt.set_border_top(b),
            "bottom" => fmt.set_border_bottom(b),
            "left" => fmt.set_border_left(b),
            "right" => fmt.set_border_right(b),
            _ => fmt,
        };
    }

    if let Some(c) = border_color {
        fmt = match side {
            "top" => fmt.set_border_top_color(c),
            "bottom" => fmt.set_border_bottom_color(c),
            "left" => fmt.set_border_left_color(c),
            "right" => fmt.set_border_right_color(c),
            _ => fmt,
        };
    }

    fmt
}

pub fn apply_style_to_format(mut fmt: Format, style: &Value) -> Format {
    if !is_plain_object(style) {
        return fmt;
    }

    if let Some(font) = style.get("font") {
        if let Some(name) = font.get("name").and_then(|v| v.as_str()) {
            fmt = fmt.set_font_name(name);
        }
        if let Some(size) = font.get("size").and_then(|v| v.as_f64()) {
            fmt = fmt.set_font_size(size);
        }
        if font.get("bold").and_then(|v| v.as_bool()) == Some(true) {
            fmt = fmt.set_bold();
        }
        if font.get("italic").and_then(|v| v.as_bool()) == Some(true) {
            fmt = fmt.set_italic();
        }
        if let Some(color) = font.get("color").and_then(parse_exceljs_color) {
            fmt = fmt.set_font_color(color);
        }
    }

    if let Some(alignment) = style.get("alignment") {
        if alignment.get("wrapText").and_then(|v| v.as_bool()) == Some(true) {
            fmt = fmt.set_text_wrap();
        }

        if let Some(h) = alignment.get("horizontal").and_then(|v| v.as_str()) {
            fmt = match h {
                "center" => fmt.set_align(FormatAlign::Center),
                "left" => fmt.set_align(FormatAlign::Left),
                "right" => fmt.set_align(FormatAlign::Right),
                _ => fmt,
            };
        }
        if let Some(v) = alignment.get("vertical").and_then(|v| v.as_str()) {
            fmt = match v {
                "middle" => fmt.set_align(FormatAlign::VerticalCenter),
                "top" => fmt.set_align(FormatAlign::Top),
                "bottom" => fmt.set_align(FormatAlign::Bottom),
                _ => fmt,
            };
        }
    }

    if let Some(border) = style.get("border") {
        // Support ExcelJS border object:
        // { top: { style, color }, left: ..., bottom: ..., right: ... }
        // Also allow a shorthand { style: "thin" }.
        if let Some(border_style) = border
            .get("style")
            .and_then(|v| v.as_str())
            .and_then(border_from_style_str)
        {
            fmt = fmt.set_border(border_style);
        }

        for side in ["top", "bottom", "left", "right"] {
            if let Some(side_obj) = border.get(side) {
                fmt = apply_border_side(fmt, side, side_obj);
            }
        }
    }

    if let Some(num_fmt) = style.get("numFmt").and_then(|v| v.as_str()) {
        fmt = fmt.set_num_format(num_fmt);
    }

    if let Some(fill) = style.get("fill") {
        // ExcelJS pattern fill:
        // { type: 'pattern', pattern: 'solid', fgColor: { argb }, bgColor: { argb } }
        if let Some(pattern) = fill.get("pattern").and_then(|v| v.as_str()) {
            if pattern.eq_ignore_ascii_case("solid") {
                fmt = fmt.set_pattern(FormatPattern::Solid);
            }
        }
        if let Some(fg) = fill.get("fgColor").and_then(parse_exceljs_color) {
            fmt = fmt.set_foreground_color(fg);
        }
        if let Some(bg) = fill.get("bgColor").and_then(parse_exceljs_color) {
            fmt = fmt.set_background_color(bg);
        }

        // Backwards compatible with older configs that only used fgColor/argb.
        if let Some(fg) = fill.get("fgColor").and_then(|v| v.get("argb")).and_then(|v| v.as_str()) {
            if let Some(c) = parse_argb_color(fg) {
                fmt = fmt.set_pattern(FormatPattern::Solid).set_foreground_color(c);
            }
        }
    }

    fmt
}

pub fn format_from_style(style: &Value) -> Format {
    apply_style_to_format(Format::new(), style)
}
