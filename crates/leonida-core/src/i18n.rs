#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Locale {
    En,
    ZhHans,
    ZhHant,
    Ja,
    Ko,
    Ru,
    Fr,
    De,
    It,
    Pl,
    PtBr,
    Es,
    Es419,
    Th,
    Tr,
}

impl Locale {
    pub const ALL: [Self; 15] = [
        Self::En,
        Self::ZhHans,
        Self::ZhHant,
        Self::Ja,
        Self::Ko,
        Self::Ru,
        Self::Fr,
        Self::De,
        Self::It,
        Self::Pl,
        Self::PtBr,
        Self::Es,
        Self::Es419,
        Self::Th,
        Self::Tr,
    ];

    pub const fn bcp47(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::ZhHans => "zh-Hans",
            Self::ZhHant => "zh-Hant",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::Ru => "ru",
            Self::Fr => "fr",
            Self::De => "de",
            Self::It => "it",
            Self::Pl => "pl",
            Self::PtBr => "pt-BR",
            Self::Es => "es",
            Self::Es419 => "es-419",
            Self::Th => "th",
            Self::Tr => "tr",
        }
    }

    pub const fn native_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::ZhHans => "简体中文",
            Self::ZhHant => "繁體中文",
            Self::Ja => "日本語",
            Self::Ko => "한국어",
            Self::Ru => "Русский",
            Self::Fr => "Français",
            Self::De => "Deutsch",
            Self::It => "Italiano",
            Self::Pl => "Polski",
            Self::PtBr => "Português (BR)",
            Self::Es => "Español",
            Self::Es419 => "Español (LatAm)",
            Self::Th => "ไทย",
            Self::Tr => "Türkçe",
        }
    }

    pub const fn is_chinese(self) -> bool {
        matches!(self, Self::ZhHans | Self::ZhHant)
    }

    const fn index(self) -> usize {
        match self {
            Self::En => 0,
            Self::ZhHans => 1,
            Self::ZhHant => 2,
            Self::Ja => 3,
            Self::Ko => 4,
            Self::Ru => 5,
            Self::Fr => 6,
            Self::De => 7,
            Self::It => 8,
            Self::Pl => 9,
            Self::PtBr => 10,
            Self::Es => 11,
            Self::Es419 => 12,
            Self::Th => 13,
            Self::Tr => 14,
        }
    }

    pub fn resolve(setting: &str, system: &str) -> Self {
        let raw = if setting.trim().is_empty() || setting.eq_ignore_ascii_case("auto") {
            system
        } else {
            setting
        };
        let norm = raw.trim().replace('_', "-").to_ascii_lowercase();
        let mut parts = norm.split('-');
        let primary = parts.next().unwrap_or("");
        let rest: Vec<&str> = parts.collect();

        match primary {
            "zh" => {
                if rest
                    .iter()
                    .any(|p| matches!(*p, "hant" | "tw" | "hk" | "mo" | "cht"))
                {
                    Self::ZhHant
                } else {
                    Self::ZhHans
                }
            }
            "es" => {
                if rest.iter().any(|p| {
                    matches!(
                        *p,
                        "419"
                            | "mx"
                            | "ar"
                            | "cl"
                            | "co"
                            | "pe"
                            | "ve"
                            | "ec"
                            | "gt"
                            | "cu"
                            | "bo"
                            | "do"
                            | "hn"
                            | "py"
                            | "sv"
                            | "ni"
                            | "cr"
                            | "pa"
                            | "uy"
                            | "pr"
                    )
                }) {
                    Self::Es419
                } else {
                    Self::Es
                }
            }
            "pt" => Self::PtBr,
            "ja" => Self::Ja,
            "ko" => Self::Ko,
            "ru" => Self::Ru,
            "fr" => Self::Fr,
            "de" => Self::De,
            "it" => Self::It,
            "pl" => Self::Pl,
            "th" => Self::Th,
            "tr" => Self::Tr,
            _ => Self::En,
        }
    }

    fn translate(self, english: &'static str, localized: Option<&'static str>) -> &'static str {
        match self {
            Self::En => english,
            _ => localized
                .filter(|s| !s.trim().is_empty())
                .unwrap_or(english),
        }
    }

    pub fn text(self, message: Message) -> &'static str {
        let table = message.translations();
        self.translate(table[0], Some(table[self.index()]))
    }
}

macro_rules! messages {
    (
        $(
            $id:ident: [
                $en:literal, $zh_hans:literal, $zh_hant:literal, $ja:literal, $ko:literal,
                $ru:literal, $fr:literal, $de:literal, $it:literal, $pl:literal,
                $pt_br:literal, $es:literal, $es_419:literal, $th:literal, $tr:literal $(,)?
            ];
        )*
    ) => {
        #[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
        pub enum Message { $($id),* }
        impl Message {
            #[cfg(test)]
            pub const ALL: &'static [Self] = &[$(Self::$id),*];
            fn translations(self) -> [&'static str; 15] {
                match self {
                    $(
                        Self::$id => [
                            $en, $zh_hans, $zh_hant, $ja, $ko,
                            $ru, $fr, $de, $it, $pl,
                            $pt_br, $es, $es_419, $th, $tr
                        ]
                    ),*
                }
            }
        }
    }
}

// Column order: en, zh-Hans, zh-Hant, ja, ko, ru, fr, de, it, pl, pt-BR, es, es-419, th, tr
messages! {
    Channels: ["Subtitles", "字幕", "字幕", "字幕", "자막", "Субтитры", "Sous-titres", "Untertitel", "Sottotitoli", "Napisy", "Legendas", "Subtítulos", "Subtítulos", "คำบรรยาย", "Altyazı"];
    Style: ["Appearance", "样式", "樣式", "外観", "스타일", "Вид", "Style", "Optik", "Aspetto", "Wygląd", "Aparência", "Estilo", "Estilo", "รูปแบบ", "Görünüm"];
    Dispatch: ["Police", "警务", "警務", "警察", "경찰", "Полиция", "Police", "Polizei", "Polizia", "Policja", "Polícia", "Policía", "Policía", "ตำรวจ", "Polis"];
    Advanced: ["Advanced", "高级", "進階", "詳細", "고급", "Дополн.", "Avancé", "Erweitert", "Avanzate", "Zaawans.", "Avançado", "Avanzado", "Avanzado", "ขั้นสูง", "Gelişmiş"];
    Keys: ["Shortcuts", "快捷键", "快速鍵", "キー", "단축키", "Клавиши", "Touches", "Tasten", "Tasti", "Klawisze", "Atalhos", "Atajos", "Atajos", "ปุ่มลัด", "Kısayol"];
    Interface: ["Interface language", "界面语言", "介面語言", "UI言語", "UI 언어", "Язык интерфейса", "Langue UI", "UI-Sprache", "Lingua UI", "Język UI", "Idioma da UI", "Idioma UI", "Idioma UI", "ภาษา UI", "Arayüz dili"];
    Language: ["Subtitle language", "字幕语言", "字幕語言", "字幕言語", "자막 언어", "Язык субтитров", "Langue sous-t.", "Untertitelspr.", "Lingua sott.", "Język napisów", "Idioma legendas", "Idioma subt.", "Idioma subt.", "ภาษาคำบรรยาย", "Altyazı dili"];
    Auto: ["System", "跟随系统", "跟隨系統", "システム", "시스템", "Система", "Système", "System", "Sistema", "System", "Sistema", "Sistema", "Sistema", "ตามระบบ", "Sistem"];
    Toggle: ["Show subtitles", "显示字幕", "顯示字幕", "字幕を表示", "자막 표시", "Показывать субт.", "Afficher sous-t.", "Untertitel an", "Mostra sott.", "Pokaż napisy", "Mostrar leg.", "Mostrar subt.", "Mostrar subt.", "แสดงคำบรรยาย", "Altyazı göster"];
    Music: ["Lyrics", "歌词", "歌詞", "歌詞", "가사", "Тексты песен", "Paroles", "Liedtexte", "Testi", "Teksty", "Letras", "Letras", "Letras", "เนื้อเพลง", "Şarkı sözü"];
    Radio: ["Car radio", "车载电台", "車載電台", "カーラジオ", "차량 라디오", "Радио в авто", "Radio auto", "Autoradio", "Radio auto", "Radio w aucie", "Rádio do carro", "Radio coche", "Radio auto", "วิทยุในรถ", "Araç radyosu"];
    Npc: ["Pedestrians", "路人对话", "路人對話", "歩行者", "행인 대화", "Пешеходы", "Piétons", "Passanten", "Pedoni", "Przechodnie", "Pedestres", "Peatones", "Peatones", "คนเดินเท้า", "Yayalar"];
    Police: ["Police dispatch", "警务频道", "警務頻道", "警察無線", "경찰 무전", "Диспетчер", "Dispatch", "Funk", "Centrale", "Dyspozytor", "Central", "Central", "Central", "ศูนย์วิทยุ", "Polis telsizi"];
    On: ["On", "开启", "開啟", "オン", "켜짐", "Вкл", "Oui", "Ein", "On", "Wł", "Ligado", "Sí", "Sí", "เปิด", "Açık"];
    Off: ["Off", "关闭", "關閉", "オフ", "꺼짐", "Выкл", "Non", "Aus", "Off", "Wył", "Desl.", "No", "No", "ปิด", "Kapalı"];
    Source: ["Original", "原文", "原文", "原文", "원문", "Оригинал", "Original", "Original", "Originale", "Oryginał", "Original", "Original", "Original", "ต้นฉบับ", "Orijinal"];
    Target: ["Translation", "译文", "譯文", "翻訳", "번역", "Перевод", "Traduction", "Übersetz.", "Traduzione", "Tłumacz.", "Tradução", "Traducción", "Traducción", "คำแปล", "Çeviri"];
    Dual: ["Bilingual", "双语", "雙語", "二言語", "이중 자막", "Двуязычно", "Bilingue", "Zweispr.", "Bilingue", "Dwujęz.", "Bilíngue", "Bilingüe", "Bilingüe", "สองภาษา", "Çift dil"];
    Font: ["Subtitle size", "字幕字号", "字幕字號", "文字サイズ", "글꼴 크기", "Размер текста", "Taille texte", "Schriftgröße", "Dimensione", "Rozmiar", "Tamanho", "Tamaño", "Tamaño", "ขนาดตัวอักษร", "Yazı boyutu"];
    Small: ["Small", "小", "小", "小", "작게", "Мелкий", "Petit", "Klein", "Piccolo", "Mały", "Pequeno", "Pequeño", "Pequeño", "เล็ก", "Küçük"];
    Medium: ["Medium", "中", "中", "中", "보통", "Средний", "Moyen", "Mittel", "Medio", "Średni", "Médio", "Medio", "Medio", "กลาง", "Orta"];
    Large: ["Large", "大", "大", "大", "크게", "Крупный", "Grand", "Groß", "Grande", "Duży", "Grande", "Grande", "Grande", "ใหญ่", "Büyük"];
    Scale: ["Scale", "整体缩放", "整體縮放", "全体倍率", "전체 배율", "Масштаб", "Échelle", "Skalierung", "Scala", "Skala", "Escala", "Escala", "Escala", "อัตราส่วน", "Ölçek"];
    FollowSize: ["Apply to pedestrians", "路人字幕沿用字号", "路人字幕沿用字號", "歩行者にも適用", "행인에 적용", "И для пешеходов", "Pour piétons", "Für Passanten", "Per pedoni", "Dla pieszych", "Aplicar pedest.", "Para peatones", "Para peatones", "ใช้กับคนเดินเท้า", "Yayalara uygula"];
    NpcScale: ["Pedestrian scale", "路人字幕缩放", "路人字幕縮放", "歩行者倍率", "행인 배율", "Масштаб пешех.", "Éch. piétons", "Passanten-Sk.", "Scala pedoni", "Skala pieszych", "Esc. pedest.", "Esc. peatones", "Esc. peatones", "ขนาดคนเดินเท้า", "Yaya ölçeği"];
    Outline: ["Text outline", "文字描边", "文字描邊", "文字縁取り", "외곽선", "Обводка", "Contour", "Kontur", "Contorno", "Obrys", "Contorno", "Contorno", "Contorno", "เส้นขอบ", "Kenarlık"];
    Opacity: ["Opacity", "不透明度", "不透明度", "不透明度", "불투명도", "Непрозрачн.", "Opacité", "Deckkraft", "Opacità", "Krycie", "Opacidade", "Opacidad", "Opacidad", "ความทึบ", "Opaklık"];
    Distance: ["Speaker distance", "路人最远距离", "路人最遠距離", "最大距離", "최대 거리", "Макс. дистанция", "Distance max", "Max. Distanz", "Distanza max", "Maks. dystans", "Dist. máxima", "Dist. máxima", "Dist. máxima", "ระยะสูงสุด", "Maks. mesafe"];
    Count: ["On-screen speakers", "同屏说话人数", "同屏說話人數", "同時表示数", "동시 표시 수", "Макс. на экране", "Simultanés", "Gleichzeitig", "Simultanei", "Jednocześnie", "Simultâneos", "Simultáneos", "Simultáneos", "จำนวนพร้อมกัน", "Eşzamanlı"];
    Lines: ["Lyric lines", "歌词行数", "歌詞行數", "歌詞行数", "가사 줄 수", "Строк текста", "Lignes paroles", "Liedzeilen", "Righe testo", "Wiersze tekstu", "Linhas letra", "Líneas letra", "Líneas letra", "จำนวนบรรทัด", "Satır sayısı"];
    SongInfo: ["Song and artist", "歌名与歌手", "歌名與歌手", "曲名・歌手", "곡명/가수", "Трек и автор", "Titre/artiste", "Titel/Artist", "Brano/artista", "Tytuł/autor", "Música/artista", "Canción/autor", "Canción/autor", "ชื่อเพลง/ศิลปิน", "Şarkı/sanatçı"];
    Caption: ["Dispatch captions", "警务字幕", "警務字幕", "無線字幕", "무전 자막", "Субт. полиции", "Sous-t. police", "Polizeisubt.", "Sott. polizia", "Napisy policji", "Leg. polícia", "Subt. policía", "Subt. policía", "คำบรรยายตำรวจ", "Polis altyazısı"];
    Trigger: ["Caption trigger", "触发模式", "觸發模式", "表示条件", "표시 조건", "Условие", "Déclencheur", "Auslöser", "Attivazione", "Wyzwalacz", "Gatilho", "Activación", "Activación", "เงื่อนไข", "Tetikleyici"];
    Automatic: ["Auto", "自动", "自動", "自動", "자동", "Авто", "Auto", "Auto", "Auto", "Auto", "Auto", "Auto", "Auto", "อัตโนมัติ", "Oto"];
    WantedOnly: ["When wanted", "仅通缉时", "僅通緝時", "手配中のみ", "수배 시만", "При розыске", "Si recherché", "Bei Fahndung", "Se ricercato", "W pościgu", "Se procurado", "Si buscado", "Si buscado", "ขณะถูกจับ", "Aranırken"];
    Always: ["Always", "始终", "始終", "常時", "항상", "Всегда", "Toujours", "Immer", "Sempre", "Zawsze", "Sempre", "Siempre", "Siempre", "ตลอดเวลา", "Her zaman"];
    Board: ["Tactical board", "战术板", "戰術板", "戦術ボード", "전술 보드", "Такт. доска", "Tableau tact.", "Taktiktafel", "Scheda tatt.", "Tablica takt.", "Painel tático", "Panel táctico", "Panel táctico", "บอร์ดยุทธวิธี", "Taktik pano"];
    Banner: ["Event banner", "事件横幅", "事件橫幅", "イベント帯", "이벤트 배너", "Баннер событ.", "Bannière", "Ereignisband", "Banner eventi", "Baner zdarzeń", "Faixa evento", "Aviso evento", "Aviso evento", "แบนเนอร์", "Olay bandı"];
    KeepIntel: ["Keep until pursuit ends", "保留情报至追捕结束", "保留情報至追捕結束", "追跡終了まで保持", "추격 종료까지", "До конца погони", "Jusqu'à fin", "Bis Ende halten", "Fino a fine", "Do końca pośc.", "Até fim fuga", "Hasta fin huida", "Hasta fin huida", "เก็บจนจบไล่ล่า", "Takip bitene dek"];
    Anchor: ["Board position", "战术板位置", "戰術板位置", "ボード位置", "보드 위치", "Позиция доски", "Position", "Position", "Posizione", "Pozycja", "Posição", "Posición", "Posición", "ตำแหน่งบอร์ด", "Pano konumu"];
    TopLeft: ["Top left", "左上", "左上", "左上", "좌상", "Сверху слева", "Haut gauche", "Oben links", "Alto sx", "Góra lewo", "Sup. esq.", "Arr. izq.", "Arr. izq.", "บนซ้าย", "Üst sol"];
    TopRight: ["Top right", "右上", "右上", "右上", "우상", "Сверху справа", "Haut droite", "Oben rechts", "Alto dx", "Góra prawo", "Sup. dir.", "Arr. der.", "Arr. der.", "บนขวา", "Üst sağ"];
    BottomLeft: ["Bottom left", "左下", "左下", "左下", "좌하", "Снизу слева", "Bas gauche", "Unten links", "Basso sx", "Dół lewo", "Inf. esq.", "Ab. izq.", "Ab. izq.", "ล่างซ้าย", "Alt sol"];
    BottomRight: ["Bottom right", "右下", "右下", "右下", "우하", "Снизу справа", "Bas droite", "Unten rechts", "Basso dx", "Dół prawo", "Inf. dir.", "Ab. der.", "Ab. der.", "ล่างขวา", "Alt sağ"];
    AboveMinimap: ["Above minimap", "小地图上方", "小地圖上方", "ミニマップ上", "미니맵 위", "Над миникартой", "Sur minicarte", "Über Minimap", "Sopra mappa", "Nad minimapą", "Acima do mapa", "Sobre minimapa", "Sobre minimapa", "เหนือมินิแมป", "Harita üstü"];
    BelowWanted: ["Below wanted stars", "通缉星下方", "通緝星下方", "手配度下", "수배 별 아래", "Под звёздами", "Sous étoiles", "Unter Sternen", "Sotto stelle", "Pod gwiazd.", "Abaixo estrelas", "Bajo estrellas", "Bajo estrellas", "ใต้ดาวจับ", "Yıldız altı"];
    EventTime: ["Banner duration", "横幅时长", "橫幅時長", "帯表示時間", "배너 시간", "Время баннера", "Durée ban.", "Bannerdauer", "Durata banner", "Czas banera", "Dur. faixa", "Dur. aviso", "Dur. aviso", "เวลาแบนเนอร์", "Bant süresi"];
    IntelTime: ["Intel lifetime", "情报时效", "情報時效", "情報保持時間", "정보 유지", "Срок данных", "Durée infos", "Info-Dauer", "Durata dati", "Czas danych", "Dur. dados", "Dur. datos", "Dur. datos", "อายุข้อมูล", "Bilgi süresi"];
    Backend: ["Renderer", "渲染后端", "渲染後端", "描画方式", "렌더러", "Рендерер", "Rendu", "Renderer", "Renderer", "Renderer", "Renderizador", "Render", "Render", "เรนเดอร์", "İşleyici"];
    BackendAuto: ["Auto", "自动", "自動", "自動", "자동", "Авто", "Auto", "Auto", "Auto", "Auto", "Auto", "Auto", "Auto", "อัตโนมัติ", "Oto"];
    BackendVicehook: ["ViceHook texture", "ViceHook 纹理", "ViceHook 紋理", "ViceHook描画", "ViceHook 텍스처", "Текстура VH", "Texture VH", "VH-Textur", "Texture VH", "Tekstura VH", "Textura VH", "Textura VH", "Textura VH", "เทกซ์เจอร์ VH", "VH doku"];
    SingleSwapchain: ["Single swap chain", "单交换链", "單交換鏈", "単一スワップ", "단일 스왑체인", "Один буфер", "Swap simple", "Einzel-Swap", "Swap singolo", "Pojed. bufor", "Swap único", "Swap único", "Swap único", "สวอปเดี่ยว", "Tek swap"];
    Layered: ["Layered window", "分层窗口", "分層視窗", "レイヤー窓", "레이어드 창", "Слой-окно", "Fenêtre calq.", "Ebenenfenster", "Finestra liv.", "Okno warstw.", "Janela camada", "Vent. capas", "Vent. capas", "หน้าต่างซ้อน", "Katman penc."];
    HideUnfocused: ["Hide when unfocused", "切出游戏时隐藏", "切出遊戲時隱藏", "非選択時隠す", "비활성 시 숨김", "Скрывать вне окна", "Masquer inact.", "Bei Fokusverl.", "Nascondi inatt.", "Ukryj w tle", "Ocultar inat.", "Ocultar inact.", "Ocultar inact.", "ซ่อนเมื่อพับจอ", "Odak dışı gizle"];
    PauseEntry: ["Pause menu entry", "暂停菜单入口", "暫停選單入口", "ポーズ項目", "일시정지 메뉴", "Пункт в паузе", "Menu pause", "Pausenmenü", "Menu pausa", "Menu pauzy", "Menu pausa", "Menú pausa", "Menú pausa", "เมนูหยุดเกม", "Duraklatma men."];
    Sight: ["Require line of sight", "检查路人可见性", "檢查路人可見性", "視線判定", "시야 확인", "Проверка видимости", "Ligne de vue", "Sichtlinie", "Linea visiva", "Linia wzroku", "Linha visão", "Línea visión", "Línea visión", "ตรวจสายตา", "Görüş hattı"];
    FadeDistance: ["Start fading at", "路人淡出起点", "路人淡出起點", "フェード開始", "페이드 시작", "Начало затух.", "Début fondu", "Ausblend-Start", "Inizio dissolv.", "Start zanik.", "Início fade", "Inicio fade", "Inicio fade", "เริ่มจาง", "Solma başl."];
    RequireAlt: ["Require Alt", "快捷键需按 Alt", "快速鍵需按 Alt", "Alt併用必須", "Alt 키 필요", "Нужен Alt", "Alt requis", "Alt nötig", "Richiedi Alt", "Wymagaj Alt", "Exigir Alt", "Requiere Alt", "Requiere Alt", "ต้องกด Alt", "Alt gerekli"];
    Probe: ["Diagnostic logging", "诊断日志", "診斷日誌", "診断ログ", "진단 로그", "Лог отладки", "Journal diag.", "Diagnose-Log", "Log diagn.", "Log diagn.", "Log diagn.", "Log diagn.", "Log diagn.", "บันทึกระบบ", "Tanı günlüğü"];
    ExportDiag: ["Export diagnostics", "导出诊断信息", "匯出診斷資訊", "診断出力", "진단 내보내기", "Экспорт диагн.", "Exporter diag.", "Diagn. export.", "Esporta diagn.", "Eksport diagn.", "Exportar diagn.", "Exportar diagn.", "Exportar diagn.", "ส่งออกวินิจฉัย", "Tanı dışa aktar"];
    DiagSaved: ["Diagnostics saved", "诊断文件已保存", "診斷檔已儲存", "診断を保存", "진단 저장됨", "Отчёт сохранён", "Diag. enregistré", "Gespeichert", "Salvato", "Zapisano", "Diagn. salvo", "Guardado", "Guardado", "บันทึกแล้ว", "Kaydedildi"];
    DiagError: ["Export failed", "导出失败", "匯出失敗", "出力失敗", "내보내기 실패", "Ошибка экспорта", "Échec export", "Exportfehler", "Errore export", "Błąd eksportu", "Falha export.", "Error export.", "Error export.", "ส่งออกล้มเหลว", "Dışa akt. hata"];
    Panel: ["Open settings", "开关面板", "開關面板", "設定パネル", "설정 열기", "Панель настроек", "Ouvrir réglage", "Einstellungen", "Apri imp.", "Ustawienia", "Abrir config.", "Ajustes", "Ajustes", "เปิดตั้งค่า", "Ayarlar"];
    Bilingual: ["Toggle bilingual", "切换双语", "切換雙語", "二言語切替", "이중 자막 전환", "Двуязычный реж.", "Basculer bil.", "Zweispr. umsch.", "Attiva biling.", "Przeł. dwujęz.", "Alt. bilíngue", "Alt. bilingüe", "Alt. bilingüe", "สลับสองภาษา", "Çift dil değiştir"];
    Cycle: ["Next subtitle language", "切换字幕语言", "切換字幕語言", "次の字幕言語", "다음 자막 언어", "След. язык", "Langue suiv.", "Nächste Spr.", "Lingua succ.", "Nast. język", "Próx. idioma", "Sig. idioma", "Sig. idioma", "ภาษาถัดไป", "Sonraki dil"];
    Preview: ["Layout preview", "布局预览", "版面預覽", "配置プレビュー", "레이아웃 미리보기", "Предпросмотр", "Aperçu", "Vorschau", "Anteprima", "Podgląd", "Prévia", "Vista previa", "Vista previa", "ตัวอย่าง", "Önizleme"];
    Dump: ["Write diagnostics", "记录诊断信息", "記錄診斷資訊", "診断記録", "진단 기록", "Записать отчёт", "Écrire diag.", "Diagnose schr.", "Scrivi diagn.", "Zapisz diagn.", "Gravar diagn.", "Escribir diagn.", "Escribir diagn.", "เขียนวินิจฉัย", "Tanı yaz"];
    Reload: ["Reload files", "重新加载配置和字幕库", "重新載入設定與字幕庫", "設定再読込", "파일 다시 읽기", "Перезагрузить", "Recharger", "Neu laden", "Ricarica", "Przeładuj", "Recarregar", "Recargar", "Recargar", "โหลดใหม่", "Yeniden yükle"];
    Reset: ["Restore defaults", "恢复默认设置", "恢復預設設定", "初期化", "기본값 복원", "Сбросить", "Réinitialiser", "Zurücksetzen", "Ripristina", "Resetuj", "Restaurar", "Restablecer", "Restablecer", "คืนค่าเริ่มต้น", "Sıfırla"];
    Capture: ["Press shortcut", "请按快捷键", "請按快速鍵", "キーを入力", "키 입력", "Нажмите клавишу", "Appuyez touche", "Taste drücken", "Premi tasto", "Wciśnij klaw.", "Pressione tecla", "Pulsa tecla", "Presiona tecla", "กดปุ่ม", "Tuşa basın"];
    Conflict: ["Shortcut unavailable", "按键被占用或保留", "按鍵被佔用或保留", "使用不可キー", "사용 불가 키", "Клавиша занята", "Touche indispo.", "Taste belegt", "Tasto non disp.", "Klawisz zajęty", "Tecla indisp.", "Tecla ocupada", "Tecla ocupada", "ปุ่มไม่ว่าง", "Tuş kullanılamaz"];
    SaveError: ["Could not save settings", "配置保存失败", "設定儲存失敗", "保存失敗", "저장 실패", "Ошибка сохранения", "Échec sauv.", "Speicherfehler", "Errore salv.", "Błąd zapisu", "Erro ao salvar", "Error guardar", "Error guardar", "บันทึกไม่สำเร็จ", "Kaydetme hatası"];
    Loaded: ["Defaults restored", "已恢复默认设置", "已恢復預設設定", "初期化完了", "복원 완료", "Сброшено", "Réinitialisé", "Zurückgesetzt", "Ripristinato", "Zresetowano", "Restaurado", "Restablecido", "Restablecido", "คืนค่าแล้ว", "Sıfırlandı"];
    Back: ["Back", "返回", "返回", "戻る", "뒤로", "Назад", "Retour", "Zurück", "Indietro", "Wstecz", "Voltar", "Atrás", "Atrás", "กลับ", "Geri"];
    Cancel: ["Cancel", "取消", "取消", "中止", "취소", "Отмена", "Annuler", "Abbrechen", "Annulla", "Anuluj", "Cancelar", "Cancelar", "Cancelar", "ยกเลิก", "İptal"];
    Clear: ["Clear", "解绑", "解除", "解除", "해제", "Снять", "Effacer", "Löschen", "Cancella", "Wyczyść", "Limpar", "Borrar", "Borrar", "ล้าง", "Temizle"];
    Move: ["Select", "选择", "選擇", "選択", "선택", "Выбор", "Choisir", "Wählen", "Scegli", "Wybierz", "Selec.", "Elegir", "Elegir", "เลือก", "Seç"];
    Change: ["Adjust", "调整", "調整", "変更", "조절", "Измен.", "Régler", "Ändern", "Regola", "Zmień", "Ajustar", "Ajustar", "Ajustar", "ปรับ", "Ayarla"];
    Assign: ["Set", "设置", "設定", "設定", "설정", "Назн.", "Définir", "Setzen", "Imposta", "Ustaw", "Definir", "Fijar", "Fijar", "ตั้ง", "Ata"];
    Page: ["Page", "换页", "換頁", "頁", "페이지", "Стр.", "Page", "Seite", "Pagina", "Strona", "Página", "Página", "Página", "หน้า", "Sayfa"];

    // Police tactical card states, travel modes, colors, tags, and reinforcements
    PoliceSightConfirmed: ["Visual confirmed", "确认目击", "確認目擊", "視認確認", "목격 확인", "Визуальный контакт", "Visuel confirmé", "Sichtkontakt", "Contatto visivo", "Kontakt wzrok.", "Visual confirm.", "Visual confirm.", "Visual confirm.", "ยืนยันการพบตัว", "Görsel temas"];
    PoliceSightLost: ["Visual lost", "失去目击", "失去目擊", "視認喪失", "시야 상실", "Контакт потерян", "Visuel perdu", "Sicht verloren", "Contatto perso", "Kontakt utrac.", "Visual perdido", "Visual perdido", "Visual perdido", "คลาดสายตา", "Temas kaybı"];
    PoliceSearching: ["Searching", "搜索中", "搜尋中", "捜索中", "수색 중", "Поиск", "Recherche", "Suche läuft", "Ricerca", "Poszukiwania", "Buscando", "Buscando", "Buscando", "กำลังค้นหา", "Aranıyor"];

    ModeDriving: ["Driving", "驾车", "駕車", "車", "운전", "На авто", "En voiture", "Fährt", "In auto", "Autem", "Dirigindo", "En coche", "En auto", "ขับรถ", "Araçla"];
    ModeCycling: ["Cycling", "骑行", "騎行", "自転車", "자전거", "На велосипеде", "À vélo", "Radelt", "In bici", "Rowerem", "De bike", "En bici", "En bici", "ปั่นจักรยาน", "Bisikletle"];
    ModeFoot: ["On foot", "徒步", "徒步", "徒歩", "도보", "Пешком", "À pied", "Zu Fuß", "A piedi", "Pieszo", "A pé", "A pie", "A pie", "เดินเท้า", "Yaya"];
    ModeWater: ["Watercraft", "水路", "水路", "水上", "수상", "На воде", "En bateau", "Boot", "In barca", "Wodą", "Barco", "Por agua", "Por agua", "ทางน้ำ", "Denizden"];
    ModeSwimming: ["Swimming", "游泳", "游泳", "泳ぎ", "수영", "Вплавь", "À la nage", "Schwimmt", "Nuota", "Płynie", "Nadando", "Nadando", "Nadando", "ว่ายน้ำ", "Yüzüyor"];
    ModeTrain: ["On train", "乘火车", "乘火車", "列車", "열차", "В поезде", "En train", "Im Zug", "In treno", "Pociągiem", "De trem", "En tren", "En tren", "รถไฟ", "Trende"];
    ModeAir: ["Airborne", "空中", "空中", "空中", "공중", "В воздухе", "Dans les airs", "In der Luft", "In aria", "W powietrzu", "No ar", "En el aire", "En el aire", "ทางอากาศ", "Havada"];
    ModeParachute: ["Parachuting", "跳伞", "跳傘", "降下", "낙하산", "С парашютом", "Parachute", "Fallschirm", "Paracadute", "Spadochron", "Paraquedas", "Paracaídas", "Paracaídas", "ร่มชูชีพ", "Paraşüt"];

    ColorBlack: ["Black", "黑", "黑", "黒", "검정", "Чёрный", "Noir", "Schwarz", "Nero", "Czarny", "Preto", "Negro", "Negro", "ดำ", "Siyah"];
    ColorWhite: ["White", "白", "白", "白", "흰색", "Белый", "Blanc", "Weiß", "Bianco", "Biały", "Branco", "Blanco", "Blanco", "ขาว", "Beyaz"];
    ColorGray: ["Gray", "灰", "灰", "灰", "회색", "Серый", "Gris", "Grau", "Grigio", "Szary", "Cinza", "Gris", "Gris", "เทา", "Gri"];
    ColorSilver: ["Silver", "银", "銀", "銀", "은색", "Серебр.", "Argent", "Silber", "Argento", "Srebrny", "Prata", "Plateado", "Plateado", "เงิน", "Gümüş"];
    ColorRed: ["Red", "红", "紅", "赤", "빨강", "Красный", "Rouge", "Rot", "Rosso", "Czerwony", "Vermelho", "Rojo", "Rojo", "แดง", "Kırmızı"];
    ColorBlue: ["Blue", "蓝", "藍", "青", "파랑", "Синий", "Bleu", "Blau", "Blu", "Niebieski", "Azul", "Azul", "Azul", "น้ำเงิน", "Mavi"];
    ColorGreen: ["Green", "绿", "綠", "緑", "초록", "Зелёный", "Vert", "Grün", "Verde", "Zielony", "Verde", "Verde", "Verde", "เขียว", "Yeşil"];
    ColorYellow: ["Yellow", "黄", "黃", "黄", "노랑", "Жёлтый", "Jaune", "Gelb", "Giallo", "Żółty", "Amarelo", "Amarillo", "Amarillo", "เหลือง", "Sarı"];
    ColorOrange: ["Orange", "橙", "橙", "橙", "주황", "Оранж.", "Orange", "Orange", "Arancio", "Pomar.", "Laranja", "Naranja", "Naranja", "ส้ม", "Turuncu"];
    ColorBrown: ["Brown", "棕", "棕", "茶", "갈색", "Коричн.", "Marron", "Braun", "Marrone", "Brązowy", "Marrom", "Marrón", "Café", "น้ำตาล", "Kahverengi"];
    ColorPurple: ["Purple", "紫", "紫", "紫", "보라", "Фиолет.", "Violet", "Lila", "Viola", "Fiolet.", "Roxo", "Morado", "Morado", "ม่วง", "Mor"];
    ColorPink: ["Pink", "粉", "粉", "桃", "분홍", "Розовый", "Rose", "Rosa", "Rosa", "Różowy", "Rosa", "Rosa", "Rosa", "ชมพู", "Pembe"];
    ColorGold: ["Gold", "金", "金", "金", "금색", "Золотой", "Or", "Gold", "Oro", "Złoty", "Dourado", "Dorado", "Dorado", "ทอง", "Altın"];
    ColorBeige: ["Beige", "米", "米", "ベージュ", "베이지", "Бежевый", "Beige", "Beige", "Beige", "Beżowy", "Bege", "Beige", "Beige", "เบจ", "Bej"];

    TagSuspect: ["Suspect", "嫌疑人", "嫌疑人", "容疑者", "용의자", "Подозреваемый", "Suspect", "Verdächt.", "Sospetto", "Podejrzany", "Suspeito", "Sospechoso", "Sospechoso", "ผู้ต้องสงสัย", "Şüpheli"];
    TagMultiple: ["Multiple", "多人", "多人", "複数", "다수", "Группа", "Plusieurs", "Mehrere", "Multipli", "Wiele osób", "Múltiplos", "Varios", "Varios", "หลายคน", "Çoklu"];
    TagArmed: ["Armed", "武装", "武裝", "武装", "무장", "Вооружён", "Armé", "Bewaffnet", "Armato", "Uzbrojony", "Armado", "Armado", "Armado", "ติดอาวุธ", "Silahlı"];
    TagDangerous: ["Dangerous", "危险", "危險", "危険", "위험", "Опасен", "Dangereux", "Gefährl.", "Pericoloso", "Groźny", "Perigoso", "Peligroso", "Peligroso", "อันตราย", "Tehlikeli"];
    TagGun: ["Firearm", "持枪", "持槍", "銃器", "총기", "Оружие", "Arme à feu", "Schussw.", "Arma", "Broń", "Arma", "Arma fuego", "Arma fuego", "มีปืน", "Ateşli silah"];
    TagCarjack: ["Carjacking", "劫车", "劫車", "車強奪", "차량 탈취", "Угон", "Vol auto", "Autodiebst.", "Furto auto", "Kradz. auta", "Roubo carro", "Robo coche", "Robo auto", "ปล้นรถ", "Araç gaspı"];

    UnitApproaching: ["Approaching", "接近中", "接近中", "接近中", "접근 중", "Прибывает", "En approche", "Nähert sich", "In arrivo", "Zbliża się", "A caminho", "En camino", "En camino", "กำลังมา", "Yaklaşıyor"];
    UnitOnScene: ["On scene", "已就位", "已就位", "展開済", "배치됨", "На месте", "Sur place", "Vor Ort", "Sul posto", "Na miejscu", "No local", "En lugar", "En lugar", "ถึงที่หมาย", "Olay yerinde"];
    UnitWithdrawing: ["Withdrawing", "撤离", "撤離", "撤収", "철수", "Отходит", "Retrait", "Rückzug", "Ritiro", "Odwrót", "Recuando", "Retirada", "Retirada", "ถอนกำลัง", "Çekiliyor"];
    UnitStandby: ["Standby", "待命", "待命", "待機", "대기", "Резерв", "En attente", "Bereitschaft", "Attesa", "Gotowość", "Espera", "En espera", "En espera", "สแตนด์บาย", "Beklemede"];

    UnitPatrol: ["Patrol car", "巡逻车", "巡邏車", "パトカー", "순찰차", "Патруль", "Patrouille", "Streife", "Volante", "Patrol", "Viatura", "Patrulla", "Patrulla", "รถสายตรวจ", "Devriye"];
    UnitHeli: ["Helicopter", "直升机", "直升機", "ヘリ", "헬기", "Вертолёт", "Hélico", "Heli", "Elicottero", "Śmigłowiec", "Helicópt.", "Helicópt.", "Helicópt.", "เฮลิคอปเตอร์", "Helikopter"];
    UnitSwat: ["SWAT", "特警", "特警", "特殊部隊", "특공대", "Спецназ", "SWAT", "SEK", "SWAT", "SWAT", "SWAT", "SWAT", "SWAT", "หน่วยสวาท", "Özel harekat"];
    UnitRoadblock: ["Roadblock", "路障", "路障", "封鎖", "바리케이드", "Блокпост", "Barrage", "Sperre", "Blocco", "Blokada", "Bloqueio", "Control", "Retén", "ด่านสกัด", "Barikat"];
    UnitSpikes: ["Spike strip", "刺钉带", "刺釘帶", "スパイク", "스파이크", "Шипы", "Herse", "Nagelband", "Chiodi", "Kolczatka", "Pregos", "Clavos", "Clavos", "เหล็กแหลม", "Çivi şeridi"];
    UnitK9: ["K-9", "警犬", "警犬", "警察犬", "경찰견", "Кинолог", "Chien", "Diensthund", "Cinofilo", "Pies", "K-9", "K-9", "K-9", "สุนัขตำรวจ", "K-9"];

    // Installer & CLI core strings
    InstallerInstall: ["Install or upgrade", "安装或升级", "安裝或升級", "導入・更新", "설치/업그레이드", "Установить / обновить", "Installer / maj", "Installieren", "Installa / agg.", "Zainstaluj", "Instalar", "Instalar", "Instalar", "ติดตั้ง/อัปเกรด", "Kur / güncelle"];
    InstallerRepair: ["Offline repair", "离线修复", "離線修復", "オフライン修復", "오프라인 복구", "Офлайн ремонт", "Réparer hors ligne", "Offline rep.", "Ripara offline", "Napraw offline", "Reparo offline", "Reparar offline", "Reparar offline", "ซ่อมแซมออฟไลน์", "Çevrimdışı onar"];
    InstallerUninstall: ["Uninstall", "卸载", "解除安裝", "アンインストール", "제거", "Удалить", "Désinstaller", "Deinstallieren", "Disinstalla", "Odinstaluj", "Desinstalar", "Desinstalar", "Desinstalar", "ถอนการติดตั้ง", "Kaldır"];
    InstallerExportDiag: ["Export diagnostics", "导出诊断", "匯出診斷", "診断出力", "진단 내보내기", "Экспорт диагн.", "Exporter diag.", "Diagn. export.", "Esporta diagn.", "Eksport diagn.", "Exportar diagn.", "Exportar diagn.", "Exportar diagn.", "ส่งออกวินิจฉัย", "Tanı dışa aktar"];
    StatusVerifying: ["Verifying...", "正在校验...", "正在校驗...", "検証中...", "확인 중...", "Проверка...", "Vérification...", "Prüfung...", "Verifica...", "Weryfikacja...", "Verificando...", "Verificando...", "Verificando...", "กำลังตรวจสอบ...", "Doğrulanıyor..."];
    StatusExtracting: ["Extracting...", "正在解压...", "正在解壓...", "展開中...", "압축 해제 중...", "Распаковка...", "Extraction...", "Entpacken...", "Estrazione...", "Wypakowywanie...", "Extraindo...", "Extrayendo...", "Extrayendo...", "กำลังแตกไฟล์...", "Çıkarılıyor..."];
    StatusDownloading: ["Downloading...", "正在下载...", "正在下載...", "ダウンロード中...", "다운로드 중...", "Загрузка...", "Téléchargement...", "Download...", "Download...", "Pobieranie...", "Baixando...", "Descargando...", "Descargando...", "กำลังดาวน์โหลด...", "İndiriliyor..."];
    GameRunningCloseFirst: ["Game is running. Please exit first.", "游戏运行中，请先退出", "遊戲執行中，請先結束", "ゲームを終了してください", "게임을 먼저 종료하세요", "Игра запущена. Выйдите.", "Jeu en cours. Quittez.", "Spiel läuft. Bitte beenden.", "Gioco attivo. Esci prima.", "Gra działa. Wyjdź najpierw.", "Jogo aberto. Feche antes.", "Juego activo. Sal primero.", "Juego activo. Sal primero.", "เกมกำลังทำงาน กรุณาปิดก่อน", "Oyun açık. Önce çıkın."];
    InstallerDone: ["Done", "完成", "完成", "完了", "완료", "Готово", "Terminé", "Fertig", "Fatto", "Gotowe", "Concluído", "Hecho", "Listo", "เสร็จสิ้น", "Tamamlandı"];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_distinguishes_all_15_locales_and_variants() {
        assert_eq!(Locale::resolve("auto", "zh-CN"), Locale::ZhHans);
        assert_eq!(Locale::resolve("auto", "zh_CHS"), Locale::ZhHans);
        assert_eq!(Locale::resolve("auto", "zh-TW"), Locale::ZhHant);
        assert_eq!(Locale::resolve("auto", "zh-HK"), Locale::ZhHant);
        assert_eq!(Locale::resolve("auto", "zh-MO"), Locale::ZhHant);
        assert_eq!(Locale::resolve("zh-Hant", "en-US"), Locale::ZhHant);
        assert_eq!(Locale::resolve("auto", "es-ES"), Locale::Es);
        assert_eq!(Locale::resolve("auto", "es-419"), Locale::Es419);
        assert_eq!(Locale::resolve("auto", "es-MX"), Locale::Es419);
        assert_eq!(Locale::resolve("auto", "es-AR"), Locale::Es419);
        assert_eq!(Locale::resolve("auto", "es-CL"), Locale::Es419);
        assert_eq!(Locale::resolve("auto", "es-CO"), Locale::Es419);
        assert_eq!(Locale::resolve("auto", "pt-BR"), Locale::PtBr);
        assert_eq!(Locale::resolve("auto", "pt-PT"), Locale::PtBr);
        assert_eq!(Locale::resolve("auto", "ja-JP"), Locale::Ja);
        assert_eq!(Locale::resolve("auto", "ko-KR"), Locale::Ko);
        assert_eq!(Locale::resolve("auto", "ru-RU"), Locale::Ru);
        assert_eq!(Locale::resolve("auto", "fr-FR"), Locale::Fr);
        assert_eq!(Locale::resolve("auto", "de-DE"), Locale::De);
        assert_eq!(Locale::resolve("auto", "it-IT"), Locale::It);
        assert_eq!(Locale::resolve("auto", "pl-PL"), Locale::Pl);
        assert_eq!(Locale::resolve("auto", "th-TH"), Locale::Th);
        assert_eq!(Locale::resolve("auto", "tr-TR"), Locale::Tr);
        assert_eq!(Locale::resolve("auto", "sv-SE"), Locale::En);
        assert_eq!(Locale::resolve("unknown", "ja-JP"), Locale::En);
        assert!(Locale::ZhHans.is_chinese());
        assert!(Locale::ZhHant.is_chinese());
        assert!(!Locale::Ja.is_chinese());
        assert!(!Locale::En.is_chinese());
    }

    #[test]
    fn all_15_locales_have_non_empty_messages_and_roundtrip_bcp47() {
        assert_eq!(Locale::ALL.len(), 15);
        for &locale in &Locale::ALL {
            assert_eq!(Locale::resolve(locale.bcp47(), "en"), locale);
            assert!(!locale.native_name().is_empty());
            for &key in Message::ALL {
                assert!(!locale.text(key).trim().is_empty(), "{locale:?}::{key:?}");
            }
        }
        assert_eq!(Locale::ZhHans.translate("Original", None), "Original");
        assert_eq!(Locale::ZhHans.translate("Original", Some("  ")), "Original");
    }
}
