#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    En,
    ZhHans,
}

impl Locale {
    pub fn resolve(setting: &str, system: &str) -> Self {
        let tag = if setting.eq_ignore_ascii_case("auto") {
            system
        } else {
            setting
        };
        if tag
            .split(['-', '_'])
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("zh"))
        {
            Self::ZhHans
        } else {
            Self::En
        }
    }

    fn translate(self, english: &'static str, chinese: Option<&'static str>) -> &'static str {
        match self {
            Self::En => english,
            Self::ZhHans => chinese.filter(|s| !s.trim().is_empty()).unwrap_or(english),
        }
    }

    pub fn text(self, message: Message) -> &'static str {
        let (en, zh) = message.translations();
        self.translate(en, Some(zh))
    }
}

macro_rules! messages {
    ($($id:ident: $en:literal, $zh:literal;)*) => {
        #[derive(Debug, Clone, Copy, Eq, PartialEq)]
        pub enum Message { $($id),* }
        impl Message {
            #[cfg(test)]
            const ALL: &'static [Self] = &[$(Self::$id),*];
            fn translations(self) -> (&'static str, &'static str) {
                match self { $(Self::$id => ($en, $zh)),* }
            }
        }
    }
}

messages! {
    Channels: "Subtitles", "字幕";
    Style: "Appearance", "样式";
    Keys: "Shortcuts", "快捷键";
    Interface: "Interface language", "界面语言";
    Language: "Subtitle language", "字幕语言";
    Auto: "System", "跟随系统";
    Toggle: "Show subtitles", "显示字幕";
    Music: "Lyrics", "歌词";
    Radio: "Car radio", "车载电台";
    Npc: "Pedestrians", "路人对话";
    Police: "Police dispatch", "警务频道";
    On: "On", "开启";
    Off: "Off", "关闭";
    Source: "Original", "原文";
    Target: "Translation", "译文";
    Dual: "Bilingual", "双语";
    Font: "Subtitle size", "字幕字号";
    Small: "Small", "小";
    Medium: "Medium", "中";
    Large: "Large", "大";
    Scale: "Scale", "整体缩放";
    Outline: "Text outline", "文字描边";
    Opacity: "Opacity", "不透明度";
    Distance: "Speaker distance", "路人最远距离";
    Count: "On-screen speakers", "同屏说话人数";
    Lines: "Lyric lines", "歌词行数";
    Panel: "Open settings", "开关面板";
    Bilingual: "Toggle bilingual", "切换双语";
    Cycle: "Next subtitle language", "切换字幕语言";
    Preview: "Layout preview", "布局预览";
    Dump: "Write diagnostics", "记录诊断信息";
    Reload: "Reload files", "重新加载配置和字幕库";
    Reset: "Restore defaults", "恢复默认设置";
    Capture: "Press shortcut", "请按快捷键";
    Conflict: "Shortcut unavailable", "按键被占用或保留";
    SaveError: "Could not save settings", "配置保存失败";
    Loaded: "Defaults restored", "已恢复默认设置";
    Back: "Back", "返回";
    Cancel: "Cancel", "取消";
    Clear: "Clear", "解绑";
    Move: "Select", "选择";
    Change: "Adjust", "调整";
    Assign: "Set", "设置";
    Page: "Page", "换页";
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_or_blank_messages_fall_back_to_english() {
        assert_eq!(Locale::resolve("auto", "zh-CN"), Locale::ZhHans);
        assert_eq!(Locale::resolve("en", "zh-CN"), Locale::En);
        assert_eq!(Locale::resolve("fr", "zh-CN"), Locale::En);
        assert_eq!(Locale::resolve("auto", "de-DE"), Locale::En);
        for missing in [None, Some("  ")] {
            assert_eq!(Locale::ZhHans.translate("Original", missing), "Original");
        }
        for &key in Message::ALL {
            let (en, zh) = key.translations();
            assert!(!en.is_empty() && !zh.is_empty(), "{key:?}");
            assert_eq!(Locale::ZhHans.text(key), zh);
            assert_eq!(Locale::En.text(key), en);
        }
    }
}
