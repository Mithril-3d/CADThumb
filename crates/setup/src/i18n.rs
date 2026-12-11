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

pub const ALL_LANGS: &[Lang] = &[Lang::Ja, Lang::En, Lang::Zh, Lang::Ko, Lang::De, Lang::Fr];

impl Lang {
    pub fn display_name(self) -> &'static str {
        match self {
            Lang::Ja => "日本語",
            Lang::En => "English",
            Lang::Zh => "中文 (简体)",
            Lang::Ko => "한국어",
            Lang::De => "Deutsch",
            Lang::Fr => "Français",
        }
    }

    pub fn index(self) -> usize {
        ALL_LANGS.iter().position(|&l| l == self).unwrap_or(1)
    }

    pub fn from_index(idx: usize) -> Self {
        ALL_LANGS.get(idx).copied().unwrap_or(Lang::En)
    }

    pub fn ui_font(self) -> &'static str {
        match self {
            Lang::Ja => "Yu Gothic UI",
            Lang::Zh => "Microsoft YaHei UI",
            Lang::Ko => "Malgun Gothic",
            Lang::En | Lang::De | Lang::Fr => "Segoe UI",
        }
    }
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
    /// CADThumb renders 3D geometry with a user-configurable color.
    RenderColor,
    /// CADThumb extracts an embedded image only (no 3D color setting).
    EmbeddedOnly,
}

pub struct Strings {
    pub window_title: &'static str,
    pub header_title: &'static str,
    pub header_desc: &'static str,
    pub col_ext: &'static str,
    pub col_handler: &'static str,
    pub col_color: &'static str,
    pub handler_none: &'static str,
    pub color_embedded: &'static str,
    pub bg_label: &'static str,
    pub bg_options: [&'static str; 5],
    pub select_all: &'static str,
    pub select_unassigned: &'static str,
    pub clear_all: &'static str,
    pub apply_btn: &'static str,
    pub uninstall_btn: &'static str,
    pub close_btn: &'static str,
    pub note: &'static str,
    pub status_ready: &'static str,
    pub status_applied: &'static str,
    pub status_uninstalled: &'static str,
    pub err_title: &'static str,
    pub ok_title: &'static str,
    pub dll_missing: &'static str,
}

pub fn strings(lang: Lang) -> Strings {
    match lang {
        Lang::Ja => Strings {
            window_title: "CADThumb 設定・セットアップ",
            header_title: "CADThumb v2.0",
            header_desc: "拡張子ごとの担当アプリを確認し、CADThumb で有効化する形式・色・背景を設定できます。",
            col_ext: "拡張子",
            col_handler: "現在の担当アプリ",
            col_color: "色",
            handler_none: "なし",
            color_embedded: "内蔵画像",
            bg_label: "背景:",
            bg_options: ["ライトグラデーション", "白", "ダーク", "透過", "カスタム色"],
            select_all: "すべて選択",
            select_unassigned: "未設定のみ選択",
            clear_all: "すべて解除",
            apply_btn: "適用 (インストール)",
            uninstall_btn: "アンインストール",
            close_btn: "閉じる",
            note: "チェック ON で CADThumb に切替、OFF で元の担当アプリへ復元します（管理者権限不要・常駐なし）。",
            status_ready: "準備完了。色ボタンをクリックするとカラーピッカーが開きます。",
            status_applied: "設定を適用しました。エクスプローラーのキャッシュを更新しました。",
            status_uninstalled: "アンインストールが完了し、以前の関連付けを復元しました。",
            err_title: "エラー",
            ok_title: "完了",
            dll_missing: "CADThumb.dll がセットアップと同じフォルダに見つかりません。",
        },
        Lang::En => Strings {
            window_title: "CADThumb Settings & Setup",
            header_title: "CADThumb v2.0",
            header_desc: "Inspect current thumbnail handlers per extension and configure CADThumb formats, colors, and background.",
            col_ext: "Extension",
            col_handler: "Current Handler",
            col_color: "Color",
            handler_none: "None",
            color_embedded: "Embedded",
            bg_label: "Background:",
            bg_options: ["Light Gradient", "White", "Dark", "Transparent", "Custom Color"],
            select_all: "Select All",
            select_unassigned: "Unassigned Only",
            clear_all: "Clear All",
            apply_btn: "Apply (Install)",
            uninstall_btn: "Uninstall",
            close_btn: "Close",
            note: "Checked formats use CADThumb; unchecked formats restore their previous handler (no admin, no background daemon).",
            status_ready: "Ready. Click any color swatch to open the color picker.",
            status_applied: "Settings applied. File Explorer thumbnail cache has been notified.",
            status_uninstalled: "Uninstallation complete. Previous associations have been restored.",
            err_title: "Error",
            ok_title: "Done",
            dll_missing: "CADThumb.dll was not found next to the setup executable.",
        },
        Lang::Zh => Strings {
            window_title: "CADThumb 设置与安装",
            header_title: "CADThumb v2.0",
            header_desc: "查看各扩展名当前的缩略图处理程序，并自定义 CADThumb 的格式、颜色与背景。",
            col_ext: "扩展名",
            col_handler: "当前处理程序",
            col_color: "颜色",
            handler_none: "无",
            color_embedded: "内置图像",
            bg_label: "背景:",
            bg_options: ["浅色渐变", "白色", "深色", "透明", "自定义颜色"],
            select_all: "全选",
            select_unassigned: "仅未分配",
            clear_all: "全部取消",
            apply_btn: "应用 (安装)",
            uninstall_btn: "卸载",
            close_btn: "关闭",
            note: "勾选即由 CADThumb 接管，取消勾选将还原原有处理程序（无需管理员权限，无后台常驻）。",
            status_ready: "准备就绪。点击颜色按钮可打开调色板。",
            status_applied: "设置已应用，已通知资源管理器刷新缩略图缓存。",
            status_uninstalled: "卸载完成，已还原先前的文件关联。",
            err_title: "错误",
            ok_title: "完成",
            dll_missing: "在安装程序同目录下未找到 CADThumb.dll。",
        },
        Lang::Ko => Strings {
            window_title: "CADThumb 설정 및 설치",
            header_title: "CADThumb v2.0",
            header_desc: "확장자별 현재 썸네일 담당 앱을 확인하고 CADThumb 형식, 색상 및 배경을 설정합니다.",
            col_ext: "확장자",
            col_handler: "현재 담당 앱",
            col_color: "색상",
            handler_none: "없음",
            color_embedded: "내장 이미지",
            bg_label: "배경:",
            bg_options: ["밝은 그라데이션", "흰색", "어두운 색", "투명", "사용자 지정"],
            select_all: "모두 선택",
            select_unassigned: "미지정만 선택",
            clear_all: "모두 해제",
            apply_btn: "적용 (설치)",
            uninstall_btn: "제거",
            close_btn: "닫기",
            note: "체크 시 CADThumb으로 전환되며 해제 시 기존 담당 앱으로 복원됩니다 (관리자 권한 및 상주 불필요).",
            status_ready: "준비 완료. 색상 버튼을 클릭하면 색상 선택기가 열립니다.",
            status_applied: "설정이 적용되었습니다. 탐색기 썸네일 캐시를 갱신했습니다.",
            status_uninstalled: "제거가 완료되었으며 이전 연결을 복원했습니다.",
            err_title: "오류",
            ok_title: "완료",
            dll_missing: "설치 파일과 같은 폴더에 CADThumb.dll이 없습니다.",
        },
        Lang::De => Strings {
            window_title: "CADThumb Einstellungen & Setup",
            header_title: "CADThumb v2.0",
            header_desc: "Aktuelle Vorschau-Handler pro Erweiterung prüfen und CADThumb-Formate, Farben und Hintergrund festlegen.",
            col_ext: "Endung",
            col_handler: "Aktueller Handler",
            col_color: "Farbe",
            handler_none: "Keine",
            color_embedded: "Eingebettet",
            bg_label: "Hintergrund:",
            bg_options: ["Heller Verlauf", "Weiß", "Dunkel", "Transparent", "Benutzerdefiniert"],
            select_all: "Alle auswählen",
            select_unassigned: "Nur unzugewiesen",
            clear_all: "Alle abwählen",
            apply_btn: "Anwenden (Installieren)",
            uninstall_btn: "Deinstallieren",
            close_btn: "Schließen",
            note: "Aktivierte Formate nutzen CADThumb; deaktivierte stellen den vorherigen Handler wieder her (ohne Admin/Daemon).",
            status_ready: "Bereit. Klicken Sie auf eine Farbe, um die Farbauswahl zu öffnen.",
            status_applied: "Einstellungen angewendet. Explorer-Vorschaucache wurde aktualisiert.",
            status_uninstalled: "Deinstallation abgeschlossen. Vorherige Zuordnungen wurden wiederhergestellt.",
            err_title: "Fehler",
            ok_title: "Fertig",
            dll_missing: "CADThumb.dll wurde neben dem Setup nicht gefunden.",
        },
        Lang::Fr => Strings {
            window_title: "Paramètres et installation de CADThumb",
            header_title: "CADThumb v2.0",
            header_desc: "Vérifiez le gestionnaire actuel par extension et configurez les formats, couleurs et arrière-plan de CADThumb.",
            col_ext: "Extension",
            col_handler: "Gestionnaire actuel",
            col_color: "Couleur",
            handler_none: "Aucun",
            color_embedded: "Intégrée",
            bg_label: "Fond :",
            bg_options: ["Dégradé clair", "Blanc", "Sombre", "Transparent", "Personnalisé"],
            select_all: "Tout sélectionner",
            select_unassigned: "Non attribués",
            clear_all: "Tout effacer",
            apply_btn: "Appliquer (Installer)",
            uninstall_btn: "Désinstaller",
            close_btn: "Fermer",
            note: "Les formats cochés utilisent CADThumb ; les formats décochés restaurent le gestionnaire précédent (sans admin/service).",
            status_ready: "Prêt. Cliquez sur une couleur pour ouvrir le sélecteur.",
            status_applied: "Paramètres appliqués. Le cache des miniatures de l'Explorateur a été notifié.",
            status_uninstalled: "Désinstallation terminée. Les associations précédentes ont été restaurées.",
            err_title: "Erreur",
            ok_title: "Terminé",
            dll_missing: "CADThumb.dll est introuvable à côté du programme d'installation.",
        },
    }
}

pub struct FormatItem {
    pub ext: &'static str,
    pub color_mode: ColorMode,
    pub default_color: [u8; 3],
    pub recommended: bool,
}

pub const FORMATS: &[FormatItem] = &[
    FormatItem { ext: ".stl",    color_mode: ColorMode::RenderColor,  default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".3mf",    color_mode: ColorMode::RenderColor,  default_color: [74, 134, 232],  recommended: true  },
    FormatItem { ext: ".step",   color_mode: ColorMode::RenderColor,  default_color: [46, 168, 128],  recommended: true  },
    FormatItem { ext: ".stp",    color_mode: ColorMode::RenderColor,  default_color: [46, 168, 128],  recommended: true  },
    FormatItem { ext: ".sc",     color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".gcode",  color_mode: ColorMode::RenderColor,  default_color: [217, 110, 62],  recommended: true  },
    FormatItem { ext: ".gco",    color_mode: ColorMode::RenderColor,  default_color: [217, 110, 62],  recommended: true  },
    FormatItem { ext: ".bgcode", color_mode: ColorMode::RenderColor,  default_color: [217, 110, 62],  recommended: true  },
    FormatItem { ext: ".obj",    color_mode: ColorMode::RenderColor,  default_color: [224, 122, 56],  recommended: true  },
    FormatItem { ext: ".ply",    color_mode: ColorMode::RenderColor,  default_color: [156, 102, 204], recommended: true  },
    FormatItem { ext: ".amf",    color_mode: ColorMode::RenderColor,  default_color: [62, 166, 184],  recommended: true  },
    FormatItem { ext: ".off",    color_mode: ColorMode::RenderColor,  default_color: [120, 144, 156], recommended: true  },
    FormatItem { ext: ".glb",    color_mode: ColorMode::RenderColor,  default_color: [94, 156, 211],  recommended: true  },
    FormatItem { ext: ".gltf",   color_mode: ColorMode::RenderColor,  default_color: [94, 156, 211],  recommended: true  },
    FormatItem { ext: ".vrm",    color_mode: ColorMode::RenderColor,  default_color: [194, 104, 168], recommended: true  },
    FormatItem { ext: ".fcstd",  color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".f3d",    color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".blend",  color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: true  },
    FormatItem { ext: ".dxf",    color_mode: ColorMode::RenderColor,  default_color: [52, 130, 196],  recommended: true  },
    FormatItem { ext: ".sldprt", color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: false },
    FormatItem { ext: ".sldasm", color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: false },
    FormatItem { ext: ".slddrw", color_mode: ColorMode::EmbeddedOnly, default_color: [58, 148, 204],  recommended: false },
];
