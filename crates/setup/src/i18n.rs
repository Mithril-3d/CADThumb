use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Ja,
    En,
    Zh,
    Ko,
    De,
    Fr,
}

pub fn detect_lang() -> Lang {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    match lang_id & 0x3FF {
        0x11 => Lang::Ja,
        0x04 => Lang::Zh,
        0x12 => Lang::Ko,
        0x07 => Lang::De,
        0x0C => Lang::Fr,
        _ => Lang::En,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    RenderColor,
    EmbeddedOrRender,
    EmbeddedOnly,
}

pub struct FormatItem {
    pub ext: &'static str,
    pub aliases: &'static [&'static str],
    pub color_mode: ColorMode,
    pub default_color: [u8; 3],
    pub recommended: bool,
}

pub const FORMATS: &[FormatItem] = &[
    FormatItem { ext: ".stl",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".3mf",    aliases: &[],        color_mode: ColorMode::EmbeddedOrRender, default_color: [74, 134, 232],  recommended: true  },
    FormatItem { ext: ".step",   aliases: &[],        color_mode: ColorMode::RenderColor,      default_color: [46, 168, 128],  recommended: true  },
    FormatItem { ext: ".stp",    aliases: &[],        color_mode: ColorMode::RenderColor,      default_color: [46, 168, 128],  recommended: true  },
    FormatItem { ext: ".sc",     aliases: &[],        color_mode: ColorMode::EmbeddedOnly,     default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".gcode",  aliases: &[".gco"],  color_mode: ColorMode::EmbeddedOrRender, default_color: [217, 110, 62],  recommended: true  },
    FormatItem { ext: ".bgcode", aliases: &[],        color_mode: ColorMode::EmbeddedOrRender, default_color: [217, 110, 62],  recommended: true  },
    FormatItem { ext: ".obj",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [224, 122, 56],  recommended: true  },
    FormatItem { ext: ".ply",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [156, 102, 204], recommended: true  },
    FormatItem { ext: ".amf",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [62, 166, 184],  recommended: true  },
    FormatItem { ext: ".off",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [120, 144, 156], recommended: true  },
    FormatItem { ext: ".glb",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [94, 156, 211],  recommended: true  },
    FormatItem { ext: ".gltf",   aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [94, 156, 211],  recommended: true  },
    FormatItem { ext: ".vrm",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [194, 104, 168], recommended: true  },
    FormatItem { ext: ".fcstd",  aliases: &[],        color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".f3d",    aliases: &[],        color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".blend",  aliases: &[],        color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".dxf",    aliases: &[],        color_mode: ColorMode::RenderColor,  default_color: [52, 130, 196],  recommended: true  },
    FormatItem { ext: ".sldprt", aliases: &[],        color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: false },
    FormatItem { ext: ".sldasm", aliases: &[],        color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: false },
    FormatItem { ext: ".slddrw", aliases: &[],        color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: false },
];
