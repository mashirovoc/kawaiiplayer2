use serde::{Deserialize, Serialize};

/// RGBA (0xRRGGBBAA)。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    pub fn parse(s: &str) -> Result<Color, String> {
        let h = s.trim().strip_prefix('#').ok_or_else(|| crate::tf!("色は #RRGGBB 形式で指定してください: {}", s))?;
        if !h.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(crate::tf!("色に16進数以外の文字が含まれています: {}", s));
        }
        match h.len() {
            6 => Ok(Color((u32::from_str_radix(h, 16).unwrap() << 8) | 0xFF)),
            8 => Ok(Color(u32::from_str_radix(h, 16).unwrap())),
            _ => Err(crate::tf!("色は #RRGGBB または #RRGGBBAA 形式です: {}", s)),
        }
    }
    pub fn to_hex(self) -> String {
        if self.0 & 0xFF == 0xFF {
            format!("#{:06X}", self.0 >> 8)
        } else {
            format!("#{:08X}", self.0)
        }
    }
    fn luminance(self) -> f32 {
        let c = |v: u32| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * c((self.0 >> 24) & 0xFF) + 0.7152 * c((self.0 >> 16) & 0xFF) + 0.0722 * c((self.0 >> 8) & 0xFF)
    }
    /// 背景色の上に載せる文字色 (白 or 黒系)。
    pub fn readable_on(self) -> Color {
        if self.luminance() > 0.35 { Color(0x1A1014FF) } else { Color(0xFFFFFFFF) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub accent: Color,
    pub accent_foreground: Color,
    pub background: Color,
    pub surface: Color,
    pub text: Color,
    pub text_muted: Color,
    pub border: Color,
}

impl Palette {
    /// 空色 (ポップちゃんの青いリボンの色) を基調にした配色
    pub fn sky(dark: bool) -> Palette {
        if dark {
            Palette {
                accent: Color(0x6CCBF6FF),
                accent_foreground: Color(0x0B2230FF),
                background: Color(0x0F1419FF),
                surface: Color(0x161D25FF),
                text: Color(0xE8F1F8FF),
                text_muted: Color(0x93A4B3FF),
                border: Color(0x26323DFF),
            }
        } else {
            Palette {
                accent: Color(0x1B99D9FF),
                accent_foreground: Color(0xFFFFFFFF),
                background: Color(0xF6FBFFFF),
                surface: Color(0xEAF5FDFF),
                text: Color(0x16212BFF),
                text_muted: Color(0x5C6E7CFF),
                border: Color(0xCFE3F0FF),
            }
        }
    }

    pub fn default_for(dark: bool) -> Palette {
        if dark {
            Palette {
                accent: Color(0xF783ACFF),
                accent_foreground: Color(0x1A1014FF),
                background: Color(0x141013FF),
                surface: Color(0x1F181CFF),
                text: Color(0xF1ECEEFF),
                text_muted: Color(0xA89DA2FF),
                border: Color(0x382C32FF),
            }
        } else {
            Palette {
                accent: Color(0xD6336CFF),
                accent_foreground: Color(0xFFFFFFFF),
                background: Color(0xFFFAFCFF),
                surface: Color(0xFFF0F6FF),
                text: Color(0x212529FF),
                text_muted: Color(0x6C757DFF),
                border: Color(0xF1D5E0FF),
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
    #[default]
    System,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Accent {
    /// ポップちゃんの空色 (既定)
    #[default]
    Sky,
    Pink,
    Blue,
    Green,
    /// themes ディレクトリ内のファイル名 (拡張子なし) またはアプリ内に貼り付けたJSON
    Custom,
}

impl Accent {
    pub fn preset(&self, dark: bool) -> Option<Color> {
        Some(Color(match (self, dark) {
            (Accent::Sky, false) => 0x1B99D9FF,
            (Accent::Sky, true) => 0x6CCBF6FF,
            (Accent::Pink, false) => 0xD6336CFF,
            (Accent::Pink, true) => 0xF783ACFF,
            (Accent::Blue, false) => 0x1C6FD6FF,
            (Accent::Blue, true) => 0x6CB0FFFF,
            (Accent::Green, false) => 0x237A35FF,
            (Accent::Green, true) => 0x69DB7CFF,
            (Accent::Custom, _) => return None,
        }))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct PaletteJson {
    pub accent: Option<String>,
    pub accent_foreground: Option<String>,
    pub background: Option<String>,
    pub surface: Option<String>,
    pub text: Option<String>,
    pub text_muted: Option<String>,
    pub border: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct CustomTheme {
    pub name: String,
    pub version: u32,
    pub light: PaletteJson,
    pub dark: PaletteJson,
}

impl Default for CustomTheme {
    fn default() -> Self {
        CustomTheme { name: "Custom".into(), version: 1, light: PaletteJson::default(), dark: PaletteJson::default() }
    }
}

impl CustomTheme {
    /// 不正なJSONや色はエラー文字列を返す (呼び出し側は直前のテーマを維持する)。
    pub fn parse(json: &str) -> Result<CustomTheme, String> {
        let t: CustomTheme = serde_json::from_str(json).map_err(|e| crate::tf!("JSONエラー: {}", e))?;
        // 色の検証
        t.palette(true)?;
        t.palette(false)?;
        Ok(t)
    }

    pub fn palette(&self, dark: bool) -> Result<Palette, String> {
        let src = if dark { &self.dark } else { &self.light };
        let mut p = Palette::default_for(dark);
        let pick = |v: &Option<String>, dst: &mut Color| -> Result<(), String> {
            if let Some(s) = v {
                *dst = Color::parse(s)?;
            }
            Ok(())
        };
        pick(&src.accent, &mut p.accent)?;
        pick(&src.background, &mut p.background)?;
        pick(&src.surface, &mut p.surface)?;
        pick(&src.text, &mut p.text)?;
        pick(&src.text_muted, &mut p.text_muted)?;
        pick(&src.border, &mut p.border)?;
        if src.accent_foreground.is_some() {
            pick(&src.accent_foreground, &mut p.accent_foreground)?;
        } else if src.accent.is_some() {
            p.accent_foreground = p.accent.readable_on();
        }
        Ok(p)
    }

    pub fn from_palettes(name: &str, light: Palette, dark: Palette) -> CustomTheme {
        let conv = |p: Palette| PaletteJson {
            accent: Some(p.accent.to_hex()),
            accent_foreground: Some(p.accent_foreground.to_hex()),
            background: Some(p.background.to_hex()),
            surface: Some(p.surface.to_hex()),
            text: Some(p.text.to_hex()),
            text_muted: Some(p.text_muted.to_hex()),
            border: Some(p.border.to_hex()),
        };
        CustomTheme { name: name.into(), version: 1, light: conv(light), dark: conv(dark) }
    }
}

/// 設定から実際のパレットを決める。
pub fn resolve(dark: bool, accent: &Accent, custom: Option<&CustomTheme>) -> Palette {
    if let (Accent::Custom, Some(c)) = (accent, custom) {
        if let Ok(p) = c.palette(dark) {
            return p;
        }
    }
    if *accent == Accent::Sky {
        return Palette::sky(dark);
    }
    let mut p = Palette::default_for(dark);
    if let Some(a) = accent.preset(dark) {
        p.accent = a;
        p.accent_foreground = a.readable_on();
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn colors() {
        assert_eq!(Color::parse("#D6336C").unwrap(), Color(0xD6336CFF));
        assert_eq!(Color::parse("#D6336C80").unwrap(), Color(0xD6336C80));
        assert!(Color::parse("D6336C").is_err());
        assert!(Color::parse("#12345").is_err());
        assert!(Color::parse("#GGGGGG").is_err());
    }
    #[test]
    fn partial_theme_uses_defaults() {
        let t = CustomTheme::parse(r##"{"name":"x","dark":{"accent":"#112233"}}"##).unwrap();
        let p = t.palette(true).unwrap();
        assert_eq!(p.accent, Color(0x112233FF));
        assert_eq!(p.background, Palette::default_for(true).background);
    }
    #[test]
    fn bad_theme() {
        assert!(CustomTheme::parse("{ nope").is_err());
        assert!(CustomTheme::parse(r##"{"light":{"accent":"red"}}"##).is_err());
    }
}
