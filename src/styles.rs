use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder};
use serde_json::Value;

use crate::utils::is_plain_object;

pub fn thin_border_format() -> Format {
    Format::new().set_border(FormatBorder::Thin)
}

pub fn format_from_style(style: &Value) -> Format {
    let mut fmt = Format::new();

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
        if let Some(bold) = font.get("bold").and_then(|v| v.as_bool()) {
            if bold {
                fmt = fmt.set_bold();
            }
        }
        if let Some(italic) = font.get("italic").and_then(|v| v.as_bool()) {
            if italic {
                fmt = fmt.set_italic();
            }
        }
    }

    if let Some(alignment) = style.get("alignment") {
        if let Some(wrap) = alignment.get("wrapText").and_then(|v| v.as_bool()) {
            if wrap {
                fmt = fmt.set_text_wrap();
            }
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

    // Default border behavior in Node: apply thin borders widely.
    // We keep it simple here.
    if style.get("border").is_some() {
        fmt = fmt.set_border(FormatBorder::Thin);
    }

    if let Some(num_fmt) = style.get("numFmt").and_then(|v| v.as_str()) {
        fmt = fmt.set_num_format(num_fmt);
    }

    if let Some(fill) = style.get("fill") {
        if let Some(fg) = fill.get("fgColor").and_then(|v| v.get("argb")).and_then(|v| v.as_str()) {
            if fg.len() == 8 {
                if let Ok(rgb) = u32::from_str_radix(&fg[2..], 16) {
                    fmt = fmt.set_background_color(Color::RGB(rgb));
                }
            }
        }
    }

    fmt
}
