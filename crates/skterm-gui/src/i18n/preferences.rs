//! Preferences labels use stable keys, never English text as a lookup key.
//! Entries are ordered zh-TW, zh-CN, en, ja, ko, es, fr, de.

use super::{current_locale, Locale};

pub(crate) struct Label([&'static str; 8]);

impl Label {
    pub(crate) fn get(&self) -> &'static str {
        self.for_locale(current_locale())
    }

    fn for_locale(&self, locale: Locale) -> &'static str {
        self.0[match locale {
            Locale::ZhTw => 0,
            Locale::ZhCn => 1,
            Locale::En => 2,
            Locale::Ja => 3,
            Locale::Ko => 4,
            Locale::Es => 5,
            Locale::Fr => 6,
            Locale::De => 7,
        }]
    }
}

pub(crate) const RESET_DEFAULT: Label = Label([
    "重設為預設值",
    "重置为默认值",
    "Reset to default",
    "デフォルトに戻す",
    "기본값으로 재설정",
    "Restablecer al valor predeterminado",
    "Réinitialiser par défaut",
    "Auf Standard zurücksetzen",
]);
pub(crate) const INHERIT_THEME: Label = Label([
    "預設 (主題繼承)",
    "默认 (主题继承)",
    "Default (Theme)",
    "デフォルト (テーマ)",
    "기본값 (테마)",
    "Predeterminado (Tema)",
    "Par défaut (Thème)",
    "Standard (Thema)",
]);
pub(crate) const PICK_COLOR: Label = Label([
    "點擊開啟調色盤",
    "点击打开调色板",
    "Click to open color picker",
    "クリックしてカラーピッカーを開く",
    "클릭하여 색상 선택기 열기",
    "Haz clic para abrir el selector de color",
    "Cliquer pour ouvrir le sélecteur de couleur",
    "Klicken, um Farbwähler zu öffnen",
]);
pub(crate) const CLEAR_OVERRIDE: Label = Label([
    "清除自訂值，重設為主題預設顏色",
    "清除自定义值，重置为主题默认颜色",
    "Clear custom override and reset to theme default",
    "カスタム設定を解除し、テーマのデフォルトに戻す",
    "사용자 지정 색상을 지우고 테마 기본값으로 재설정",
    "Borrar color personalizado y volver al tema",
    "Effacer la couleur personnalisée et rétablir le thème",
    "Benutzerdefinierte Farbe löschen und Thema wiederherstellen",
]);
pub(crate) const PREFERENCES_TITLE: Label = Label([
    "skTerm 偏好設定 (Preferences)",
    "skTerm 偏好设置 (Preferences)",
    "skTerm Settings (Preferences)",
    "skTerm 設定 (Preferences)",
    "skTerm 설정 (Preferences)",
    "Ajustes de skTerm (Preferences)",
    "Réglages de skTerm (Preferences)",
    "skTerm Einstellungen (Preferences)",
]);
pub(crate) const SETTINGS_TITLE: Label = Label([
    "skTerm 偏好設定",
    "skTerm 偏好设置",
    "skTerm Settings",
    "skTerm 設定",
    "skTerm 설정",
    "Ajustes de skTerm",
    "Réglages skTerm",
    "skTerm Einstellungen",
]);
pub(crate) const SYNC_ACTIVE: Label = Label([
    "即時熱重載同步中 (Live Sync)",
    "实时热重载同步中 (Live Sync)",
    "Live Hot-Reload Sync Active",
    "リアルタイム同期中 (Live Sync)",
    "실시간 핫 리로드 동기화 중 (Live Sync)",
    "Sincronización en vivo activa (Live Sync)",
    "Synchronisation en direct active (Live Sync)",
    "Live-Synchronisierung aktiv (Live Sync)",
]);
pub(crate) const APPEARANCE: Label = Label([
    "🔤 外觀與字型",
    "🔤 外观与字体",
    "🔤 Appearance",
    "🔤 外観とフォント",
    "🔤 모양 및 글꼴",
    "🔤 Apariencia",
    "🔤 Apparence",
    "🔤 Darstellung",
]);
pub(crate) const COLORS: Label = Label([
    "🎨 色彩與主題",
    "🎨 色彩与主题",
    "🎨 Colors",
    "🎨 カラーとテーマ",
    "🎨 색상 및 테마",
    "🎨 Colores",
    "🎨 Couleurs",
    "🎨 Farben",
]);
pub(crate) const TERMINAL: Label = Label([
    "🖥️ 終端與 Shell",
    "🖥️ 终端与 Shell",
    "🖥️ Terminal",
    "🖥️ ターミナルとシェル",
    "🖥️ 터미널 및 셸",
    "🖥️ Terminal",
    "🖥️ Terminal",
    "🖥️ Terminal",
]);
pub(crate) const CURSOR: Label = Label([
    "🖱️ 游標與動態",
    "🖱️ 光标与动画",
    "🖱️ Cursor",
    "🖱️ カーソル",
    "🖱️ 커서",
    "🖱️ Cursor",
    "🖱️ Curseur",
    "🖱️ Cursor",
]);
pub(crate) const KEYBINDINGS: Label = Label([
    "⌨️ 快捷鍵指南",
    "⌨️ 快捷键指南",
    "⌨️ Keybindings",
    "⌨️ ショートカット",
    "⌨️ 단축키",
    "⌨️ Atajos",
    "⌨️ Raccourcis",
    "⌨️ Kurzbefehle",
]);
pub(crate) const CLOSE_WINDOW: Label = Label([
    "✕ 關閉視窗 (Esc)",
    "✕ 关闭窗口 (Esc)",
    "✕ Close Window (Esc)",
    "✕ ウインドウを閉じる (Esc)",
    "✕ 창 닫기 (Esc)",
    "✕ Cerrar ventana (Esc)",
    "✕ Fermer la fenêtre (Esc)",
    "✕ Fenster schließen (Esc)",
]);
pub(crate) const CLOSE_HINT: Label = Label([
    "關閉偏好設定視窗 (快速鍵: Esc 或 Ctrl/⌘+W)",
    "关闭偏好设置窗口 (快捷键: Esc 或 Ctrl/⌘+W)",
    "Close preferences window (Esc or Ctrl/⌘+W)",
    "設定ウインドウを閉じる (Esc または Ctrl/⌘+W)",
    "설정 창 닫기 (Esc 또는 Ctrl/⌘+W)",
    "Cerrar ventana de ajustes (Esc o Ctrl/⌘+W)",
    "Fermer la fenêtre des réglages (Esc ou Ctrl/⌘+W)",
    "Einstellungsfenster schließen (Esc oder Ctrl/⌘+W)",
]);
pub(crate) const EDIT_CONFIG: Label = Label([
    "📝 編輯 config.toml",
    "📝 编辑 config.toml",
    "📝 Edit config.toml",
    "📝 config.toml を編集",
    "📝 config.toml 편집",
    "📝 Editar config.toml",
    "📝 Modifier config.toml",
    "📝 config.toml bearbeiten",
]);
pub(crate) const EDIT_HINT: Label = Label([
    "在系統文字編輯器開啟 TOML 設定檔",
    "在系统文本编辑器中打开 TOML 配置文件",
    "Open TOML config file in default text editor",
    "標準のテキストエディタで TOML 設定ファイルを開く",
    "기본 텍스트 편집기에서 TOML 설정 파일 열기",
    "Abrir archivo TOML en el editor de texto predeterminado",
    "Ouvrir le fichier TOML dans l’éditeur de texte par défaut",
    "TOML-Konfigurationsdatei im Standardeditor öffnen",
]);
pub(crate) const RESET_ALL: Label = Label([
    "🔄 重設為預設值",
    "🔄 重置为默认值",
    "🔄 Reset to Defaults",
    "🔄 初期設定に戻す",
    "🔄 기본값으로 재설정",
    "🔄 Restablecer valores",
    "🔄 Réinitialiser",
    "🔄 Zurücksetzen",
]);
pub(crate) const RESET_HINT: Label = Label([
    "還原所有偏好設定至出廠預設值",
    "还原所有偏好设置至出厂默认值",
    "Restore all settings to factory defaults",
    "すべての設定を初期状態に戻す",
    "모든 설정을 초기 기본값으로 복원",
    "Restaurar todos los ajustes a los valores de fábrica",
    "Rétablir tous les réglages aux valeurs d’usine",
    "Alle Einstellungen auf Werkseinstellungen zurücksetzen",
]);
pub(crate) const CHECK_UPDATES: Label = Label([
    "🔄 檢查更新",
    "🔄 检查更新",
    "🔄 Check Updates",
    "🔄 アップデート確認",
    "🔄 업데이트 확인",
    "🔄 Buscar actualizaciones",
    "🔄 Mises à jour",
    "🔄 Updates prüfen",
]);
pub(crate) const CHECKING: Label = Label([
    "⏳ 正在檢查更新...",
    "⏳ 正在检查更新...",
    "⏳ Checking for updates...",
    "⏳ アップデートを確認中...",
    "⏳ 업데이트 확인 중...",
    "⏳ Buscando actualizaciones...",
    "⏳ Recherche de mises à jour...",
    "⏳ Suche nach Updates...",
]);
pub(crate) const UP_TO_DATE: Label = Label([
    "✓ 已是最新版本",
    "✓ 已是最新版本",
    "✓ Up to date",
    "✓ 最新バージョンです",
    "✓ 최신 버전입니다",
    "✓ Actualizado",
    "✓ À jour",
    "✓ Aktuell",
]);
pub(crate) const CHECK_AGAIN: Label = Label([
    "重新檢查",
    "重新检查",
    "Check again",
    "再確認",
    "다시 확인",
    "Comprobar de nuevo",
    "Vérifier à nouveau",
    "Erneut prüfen",
]);
pub(crate) const NEW_VERSION: Label = Label([
    "發現新版",
    "发现新版",
    "New:",
    "新着:",
    "새 버전:",
    "Nuevo:",
    "Nouveau :",
    "Neu:",
]);
pub(crate) const INSTALL_UPDATE: Label = Label([
    "⬇ 下載並安裝更新",
    "⬇ 下载并安装更新",
    "⬇ Install Update",
    "⬇ 更新をインストール",
    "⬇ 업데이트 설치",
    "⬇ Instalar actualización",
    "⬇ Installer la mise à jour",
    "⬇ Update installieren",
]);
pub(crate) const DOWNLOADING: Label = Label([
    "下載中",
    "下载中",
    "Downloading",
    "ダウンロード中",
    "다운로드 중",
    "Descargando",
    "Téléchargement",
    "Wird geladen",
]);
pub(crate) const READY: Label = Label([
    "已安裝就緒",
    "已安装就绪",
    "Ready",
    "準備完了",
    "설치 완료",
    "Listo",
    "Prêt",
    "Bereit",
]);
pub(crate) const RESTART_NOW: Label = Label([
    "🚀 立即重啟套用",
    "🚀 立即重启应用",
    "🚀 Restart Now",
    "🚀 今すぐ再起動",
    "🚀 지금 다시 시작",
    "🚀 Reiniciar ahora",
    "🚀 Redémarrer",
    "🚀 Jetzt neu starten",
]);
pub(crate) const UPDATE_FAILED: Label = Label([
    "⚠ 檢查或更新失敗",
    "⚠ 检查或更新失败",
    "⚠ Update check failed",
    "⚠ 更新の確認に失敗しました",
    "⚠ 업데이트 확인 실패",
    "⚠ Error al buscar actualizaciones",
    "⚠ Échec de la vérification",
    "⚠ Update-Prüfung fehlgeschlagen",
]);
pub(crate) const RETRY: Label = Label([
    "重試",
    "重试",
    "Retry",
    "再試行",
    "재시도",
    "Reintentar",
    "Réessayer",
    "Wiederholen",
]);
pub(crate) const SYSTEM_MONOSPACE: Label = Label([
    "系統預設等寬字型",
    "系统默认等宽字体",
    "System Default Monospace",
    "システム標準等幅フォント",
    "시스템 기본 고정폭 글꼴",
    "Monoespaciada del sistema",
    "Monospace système par défaut",
    "System-Standard-Monospace",
]);
pub(crate) const DEFAULT_VALUE: Label = Label([
    "預設",
    "默认",
    "Default",
    "デフォルト",
    "기본값",
    "Predeterminado",
    "Par défaut",
    "Standard",
]);
pub(crate) const SELECTION_PREVIEW: Label = Label([
    "skterm-gui v0.1.0 (選取反白預覽)",
    "skterm-gui v0.1.0 (选中高亮预览)",
    "skterm-gui v0.1.0 (Selection Preview)",
    "skterm-gui v0.1.0 (選択範囲プレビュー)",
    "skterm-gui v0.1.0 (선택 영역 미리보기)",
    "skterm-gui v0.1.0 (Vista previa de selección)",
    "skterm-gui v0.1.0 (Aperçu de la sélection)",
    "skterm-gui v0.1.0 (Auswahl-Vorschau)",
]);
pub(crate) const SEARCH_FONTS: Label = Label([
    "🔍 搜尋字型名稱...",
    "🔍 搜索字体名称...",
    "🔍 Search font family...",
    "🔍 フォント名を検索...",
    "🔍 글꼴 이름 검색...",
    "🔍 Buscar familia de fuente...",
    "🔍 Rechercher une police...",
    "🔍 Schriftfamilie suchen...",
]);
pub(crate) const FILTER_FONTS: Label = Label([
    "僅顯示終端機推薦字型 (等寬 / Nerd / CJK)",
    "仅显示终端推荐字体 (等宽 / Nerd / CJK)",
    "Show terminal-friendly fonts only (Monospace / Nerd / CJK)",
    "ターミナル向けフォントのみ表示 (等幅 / Nerd / CJK)",
    "터미널 권장 글꼴만 표시 (고정폭 / Nerd / CJK)",
    "Mostrar solo fuentes para terminal (Monoespaciada / Nerd / CJK)",
    "Afficher uniquement les polices adaptées au terminal (Monospace / Nerd / CJK)",
    "Nur terminalfreundliche Schriften anzeigen (Monospace / Nerd / CJK)",
]);
pub(crate) const TYPOGRAPHY: Label = Label([
    "字型與備援鏈 (Typography & Fallback Chain)",
    "字体与后备链 (Typography & Fallback Chain)",
    "Typography & Fallback Chain",
    "タイポグラフィとフォールバック順序 (Typography & Fallback Chain)",
    "타이포그래피 및 대체 글꼴 체인 (Typography & Fallback Chain)",
    "Tipografía y cadena de respaldo",
    "Typographie et chaîne de polices de secours",
    "Typografie & Fallback-Reihenfolge",
]);
pub(crate) const FONT_ORDER: Label = Label([
    "字型家族與優先順序 (Font Family & Fallback Order)",
    "字体家族与优先级 (Font Family & Fallback Order)",
    "Font Family & Fallback Order",
    "フォントファミリーと優先順位",
    "글꼴 패밀리 및 우선순위",
    "Familia de fuente y orden de respaldo",
    "Famille de polices et ordre de priorité",
    "Schriftfamilie & Fallback-Reihenfolge",
]);
pub(crate) const FALLBACK_HINT: Label = Label([
    "排在第一順位的為主字型，遇到缺字（如 Nerd 圖示或中文）時自動依序往後遞補。",
    "排在第一顺位的为主字体，遇到缺字（如 Nerd 图标或中文）时自动依序向后递补。",
    "First font is primary; missing glyphs (Nerd icons or CJK) fall back in order.",
    "先頭がメインフォントになり、不足する文字（Nerd アイコンや CJK など）は順番に補完されます。",
    "첫 번째 글꼴이 기본 글꼴이며, 누락된 글리프(Nerd 아이콘 및 CJK)는 순서대로 대체됩니다.",
    "La primera fuente es la principal; los glifos faltantes (iconos Nerd o CJK) usan las siguientes en orden.",
    "La première police est principale ; les glyphes manquants (icônes Nerd ou CJK) utilisent les suivantes dans l’ordre.",
    "Die erste Schrift ist primär; fehlende Glyphen (Nerd-Icons oder CJK) werden der Reihe nach ersetzt.",
]);
pub(crate) const NO_CUSTOM_FONT: Label = Label([
    "目前未指定自訂字型，使用系統預設等寬字型。",
    "当前未指定自定义字体，使用系统默认等宽字体。",
    "No custom font configured; using system default monospace font.",
    "カスタムフォント未設定。システム標準の等幅フォントを使用中です。",
    "사용자 지정 글꼴이 설정되지 않아 시스템 기본 고정폭 글꼴을 사용합니다.",
    "No se ha configurado ninguna fuente personalizada; usando la fuente monoespaciada del sistema.",
    "Aucune police personnalisée configurée ; utilisation de la police monospace système.",
    "Keine benutzerdefinierte Schrift konfiguriert; System-Monospace-Schrift wird verwendet.",
]);
pub(crate) const PRIMARY: Label = Label([
    "主字型",
    "主字体",
    "Primary",
    "メイン",
    "주 글꼴",
    "Principal",
    "Principale",
    "Primär",
]);
pub(crate) const FALLBACK: Label = Label([
    "備援", "后备", "Fallback", "代替", "대체", "Respaldo", "Secours", "Fallback",
]);
pub(crate) const MISSING_FONT: Label = Label([
    "→ 找不到此字型，將自動略過",
    "→ 找不到此字体，将自动跳过",
    "→ Font not found, will be skipped",
    "→ フォントが見つかりません（自動的にスキップされます）",
    "→ 글꼴을 찾을 수 없음 (자동으로 건너뜀)",
    "→ Fuente no encontrada, se omitirá",
    "→ Police introuvable, sera ignorée",
    "→ Schrift nicht gefunden, wird übersprungen",
]);
pub(crate) const REMOVE_FONT: Label = Label([
    "從字型鏈移除",
    "从字体链移除",
    "Remove from font chain",
    "フォントチェーンから削除",
    "글꼴 체인에서 제거",
    "Quitar de la cadena de fuentes",
    "Retirer de la chaîne de polices",
    "Aus der Schriftkette entfernen",
]);
pub(crate) const MOVE_DOWN: Label = Label([
    "往後移（降低優先順序）",
    "向后移（降低优先级）",
    "Move down (lower priority)",
    "下へ移動（優先度を下げる）",
    "아래로 이동 (우선순위 낮춤)",
    "Bajar (menor prioridad)",
    "Descendre (priorité moindre)",
    "Nach unten (niedrigere Priorität)",
]);
pub(crate) const MOVE_UP: Label = Label([
    "往前移（提高優先順序）",
    "向前移（提高优先级）",
    "Move up (higher priority)",
    "上へ移動（優先度を上げる）",
    "위로 이동 (우선순위 높임)",
    "Subir (mayor prioridad)",
    "Monter (priorité supérieure)",
    "Nach oben (höhere Priorität)",
]);
pub(crate) const PRIMARY_FONT: Label = Label([
    "🎯 變更主字型",
    "🎯 变更主字体",
    "🎯 Primary Font",
    "🎯 メインフォント変更",
    "🎯 주 글꼴 변경",
    "🎯 Fuente principal",
    "🎯 Police principale",
    "🎯 Primärschrift",
]);
pub(crate) const ADD_FALLBACK: Label = Label([
    "＋ 新增備援字型",
    "＋ 新增后备字体",
    "＋ Add Fallback",
    "＋ 代替フォント追加",
    "＋ 대체 글꼴 추가",
    "＋ Añadir respaldo",
    "＋ Police de secours",
    "＋ Fallback hinzufügen",
]);
pub(crate) const FONT_PRESETS: Label = Label([
    "✨ 套用組合範本",
    "✨ 套用组合模板",
    "✨ Font Presets",
    "✨ プリセット適用",
    "✨ 글꼴 프리셋",
    "✨ Preajustes de fuente",
    "✨ Préréglages",
    "✨ Schrift-Presets",
]);
#[cfg(target_os = "linux")]
pub(crate) const NOTO_LINUX_TC: Label = Label([
    "NotoSansM Nerd + 思源黑體 TC (推薦 🚀)",
    "NotoSansM Nerd + 思源黑体 TC",
    "NotoSansM Nerd + Noto CJK TC (Recommended 🚀)",
    "NotoSansM Nerd + Noto CJK (推奨 🚀)",
    "NotoSansM Nerd + Noto CJK (추천 🚀)",
    "NotoSansM Nerd + Noto CJK TC (Recomendado 🚀)",
    "NotoSansM Nerd + Noto CJK TC (Recommandé 🚀)",
    "NotoSansM Nerd + Noto CJK TC (Empfohlen 🚀)",
]);
#[cfg(target_os = "linux")]
pub(crate) const NOTO_LINUX_SC: Label = Label([
    "NotoSansM Nerd + 思源黑體 SC (簡中)",
    "NotoSansM Nerd + 思源黑体 SC (推荐 🚀)",
    "NotoSansM Nerd + Noto CJK SC",
    "NotoSansM Nerd + Noto CJK SC",
    "NotoSansM Nerd + Noto CJK SC",
    "NotoSansM Nerd + Noto CJK SC",
    "NotoSansM Nerd + Noto CJK SC",
    "NotoSansM Nerd + Noto CJK SC",
]);
#[cfg(target_os = "linux")]
pub(crate) const JETBRAINS_LINUX: Label = Label([
    "JetBrainsMono Nerd + 思源黑體",
    "JetBrainsMono Nerd + 思源黑体",
    "JetBrainsMono Nerd + Noto CJK",
    "JetBrainsMono Nerd + Noto CJK",
    "JetBrainsMono Nerd + Noto CJK",
    "JetBrainsMono Nerd + Noto CJK",
    "JetBrainsMono Nerd + Noto CJK",
    "JetBrainsMono Nerd + Noto CJK",
]);
#[cfg(target_os = "linux")]
pub(crate) const JETBRAINS_LINUX_FONTS: Label = Label([
    "JetBrainsMono Nerd Font, Noto Sans CJK TC, DejaVu Sans Mono",
    "JetBrainsMono Nerd Font, Noto Sans CJK SC, DejaVu Sans Mono",
    "JetBrainsMono Nerd Font, Noto Sans CJK TC, DejaVu Sans Mono",
    "JetBrainsMono Nerd Font, Noto Sans CJK JP, DejaVu Sans Mono",
    "JetBrainsMono Nerd Font, Noto Sans CJK KR, DejaVu Sans Mono",
    "JetBrainsMono Nerd Font, Noto Sans CJK TC, DejaVu Sans Mono",
    "JetBrainsMono Nerd Font, Noto Sans CJK TC, DejaVu Sans Mono",
    "JetBrainsMono Nerd Font, Noto Sans CJK TC, DejaVu Sans Mono",
]);
#[cfg(target_os = "linux")]
pub(crate) const FIRA_LINUX: Label = Label([
    "FiraCode Nerd + 思源黑體",
    "FiraCode Nerd + 思源黑体",
    "FiraCode Nerd + Noto CJK",
    "FiraCode Nerd + Noto CJK",
    "FiraCode Nerd + Noto CJK",
    "FiraCode Nerd + Noto CJK",
    "FiraCode Nerd + Noto CJK",
    "FiraCode Nerd + Noto CJK",
]);
#[cfg(target_os = "linux")]
pub(crate) const FIRA_LINUX_FONTS: Label = Label([
    "FiraCode Nerd Font, Noto Sans CJK TC, Ubuntu Mono",
    "FiraCode Nerd Font, Noto Sans CJK SC, Ubuntu Mono",
    "FiraCode Nerd Font, Noto Sans CJK TC, Ubuntu Mono",
    "FiraCode Nerd Font, Noto Sans CJK JP, Ubuntu Mono",
    "FiraCode Nerd Font, Noto Sans CJK KR, Ubuntu Mono",
    "FiraCode Nerd Font, Noto Sans CJK TC, Ubuntu Mono",
    "FiraCode Nerd Font, Noto Sans CJK TC, Ubuntu Mono",
    "FiraCode Nerd Font, Noto Sans CJK TC, Ubuntu Mono",
]);
#[cfg(target_os = "linux")]
pub(crate) const UBUNTU_LINUX: Label = Label([
    "Ubuntu / DejaVu (Linux 經典)",
    "Ubuntu / DejaVu (Linux 经典)",
    "Ubuntu / DejaVu (Linux Classic)",
    "Ubuntu / DejaVu (Linux 定番)",
    "Ubuntu / DejaVu (Linux 기본)",
    "Ubuntu / DejaVu (Clásico de Linux)",
    "Ubuntu / DejaVu (Classique Linux)",
    "Ubuntu / DejaVu (Linux-Klassiker)",
]);
#[cfg(target_os = "linux")]
pub(crate) const UBUNTU_LINUX_FONTS: Label = Label([
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK TC",
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK SC",
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK TC",
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK JP",
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK KR",
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK TC",
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK TC",
    "Ubuntu Mono, DejaVu Sans Mono, Noto Sans CJK TC",
]);
#[cfg(target_os = "macos")]
pub(crate) const NOTO_MAC_TC: Label = Label([
    "NotoSansM Nerd Font + 繁中 (推薦 🚀)",
    "NotoSansM Nerd Font + 繁中",
    "NotoSansM Nerd Font + TC (Recommended 🚀)",
    "NotoSansM Nerd Font + CJK (推奨 🚀)",
    "NotoSansM Nerd Font + CJK (추천 🚀)",
    "NotoSansM Nerd Font + TC (Recomendado 🚀)",
    "NotoSansM Nerd Font + TC (Recommandé 🚀)",
    "NotoSansM Nerd Font + TC (Empfohlen 🚀)",
]);
#[cfg(target_os = "macos")]
pub(crate) const NOTO_MAC_SC: Label = Label([
    "NotoSansM Nerd Font + 簡中",
    "NotoSansM Nerd Font + 简中 (推荐 🚀)",
    "NotoSansM Nerd Font + SC",
    "NotoSansM Nerd Font + SC",
    "NotoSansM Nerd Font + SC",
    "NotoSansM Nerd Font + SC",
    "NotoSansM Nerd Font + SC",
    "NotoSansM Nerd Font + SC",
]);
#[cfg(target_os = "macos")]
pub(crate) const JETBRAINS_MAC_FONTS: Label = Label([
    "JetBrainsMono Nerd Font, PingFang TC",
    "JetBrainsMono Nerd Font, PingFang SC",
    "JetBrainsMono Nerd Font, PingFang TC",
    "JetBrainsMono Nerd Font, Hiragino Sans, PingFang TC",
    "JetBrainsMono Nerd Font, Apple SD Gothic Neo, PingFang TC",
    "JetBrainsMono Nerd Font, PingFang TC",
    "JetBrainsMono Nerd Font, PingFang TC",
    "JetBrainsMono Nerd Font, PingFang TC",
]);
#[cfg(target_os = "macos")]
pub(crate) const FIRA_MAC_FONTS: Label = Label([
    "FiraCode Nerd Font, PingFang TC",
    "FiraCode Nerd Font, PingFang SC",
    "FiraCode Nerd Font, PingFang TC",
    "FiraCode Nerd Font, Hiragino Sans, PingFang TC",
    "FiraCode Nerd Font, Apple SD Gothic Neo, PingFang TC",
    "FiraCode Nerd Font, PingFang TC",
    "FiraCode Nerd Font, PingFang TC",
    "FiraCode Nerd Font, PingFang TC",
]);
#[cfg(target_os = "macos")]
pub(crate) const SF_MONO: Label = Label([
    "SF Mono + 蘋方",
    "SF Mono + 苹方",
    "SF Mono + PingFang",
    "SF Mono + ヒラギノ角ゴ",
    "SF Mono + Apple SD 산돌고딕 Neo",
    "SF Mono + PingFang",
    "SF Mono + PingFang",
    "SF Mono + PingFang",
]);
#[cfg(target_os = "macos")]
pub(crate) const SF_MONO_FONTS: Label = Label([
    "SF Mono, PingFang TC",
    "SF Mono, PingFang SC",
    "SF Mono, PingFang TC",
    "SF Mono, Hiragino Sans, PingFang TC",
    "SF Mono, Apple SD Gothic Neo, PingFang TC",
    "SF Mono, PingFang TC",
    "SF Mono, PingFang TC",
    "SF Mono, PingFang TC",
]);
#[cfg(target_os = "macos")]
pub(crate) const MENLO: Label = Label([
    "Menlo (macOS 預設)",
    "Menlo (macOS 默认)",
    "Menlo (macOS Default)",
    "Menlo (macOS デフォルト)",
    "Menlo (macOS 기본값)",
    "Menlo (Predeterminado de macOS)",
    "Menlo (Par défaut sur macOS)",
    "Menlo (macOS-Standard)",
]);
#[cfg(target_os = "macos")]
pub(crate) const MENLO_FONTS: Label = Label([
    "Menlo, PingFang TC",
    "Menlo, PingFang SC",
    "Menlo, PingFang TC",
    "Menlo, Hiragino Sans, PingFang TC",
    "Menlo, Apple SD Gothic Neo, PingFang TC",
    "Menlo, PingFang TC",
    "Menlo, PingFang TC",
    "Menlo, PingFang TC",
]);
#[cfg(target_os = "windows")]
pub(crate) const CASCADIA_TC: Label = Label([
    "Cascadia Mono + 微軟正黑體 (推薦 🚀)",
    "Cascadia Mono + 微软正黑体",
    "Cascadia Mono + JhengHei (Recommended 🚀)",
    "Cascadia Mono + JhengHei (推奨 🚀)",
    "Cascadia Mono + JhengHei (추천 🚀)",
    "Cascadia Mono + JhengHei (Recomendado 🚀)",
    "Cascadia Mono + JhengHei (Recommandé 🚀)",
    "Cascadia Mono + JhengHei (Empfohlen 🚀)",
]);
#[cfg(target_os = "windows")]
pub(crate) const CASCADIA_SC: Label = Label([
    "Cascadia Mono + 微軟雅黑 (簡中)",
    "Cascadia Mono + 微软雅黑 (推荐 🚀)",
    "Cascadia Mono + YaHei",
    "Cascadia Mono + YaHei",
    "Cascadia Mono + YaHei",
    "Cascadia Mono + YaHei",
    "Cascadia Mono + YaHei",
    "Cascadia Mono + YaHei",
]);
#[cfg(target_os = "windows")]
pub(crate) const JETBRAINS_WIN_FONTS: Label = Label([
    "JetBrainsMono Nerd Font, Microsoft JhengHei UI",
    "JetBrainsMono Nerd Font, Microsoft YaHei UI",
    "JetBrainsMono Nerd Font, Microsoft JhengHei UI",
    "JetBrainsMono Nerd Font, Microsoft JhengHei UI",
    "JetBrainsMono Nerd Font, Malgun Gothic, Microsoft JhengHei UI",
    "JetBrainsMono Nerd Font, Microsoft JhengHei UI",
    "JetBrainsMono Nerd Font, Microsoft JhengHei UI",
    "JetBrainsMono Nerd Font, Microsoft JhengHei UI",
]);
#[cfg(target_os = "windows")]
pub(crate) const CONSOLAS: Label = Label([
    "Consolas (Windows 預設)",
    "Consolas (Windows 默认)",
    "Consolas (Windows Default)",
    "Consolas (Windows デフォルト)",
    "Consolas (Windows 기본값)",
    "Consolas (Predeterminado de Windows)",
    "Consolas (Par défaut sur Windows)",
    "Consolas (Windows-Standard)",
]);
#[cfg(target_os = "windows")]
pub(crate) const CONSOLAS_FONTS: Label = Label([
    "Consolas, Microsoft JhengHei UI",
    "Consolas, Microsoft YaHei UI",
    "Consolas, Microsoft JhengHei UI",
    "Consolas, Microsoft JhengHei UI",
    "Consolas, Malgun Gothic, Microsoft JhengHei UI",
    "Consolas, Microsoft JhengHei UI",
    "Consolas, Microsoft JhengHei UI",
    "Consolas, Microsoft JhengHei UI",
]);
pub(crate) const HIDE_MANUAL: Label = Label([
    "▲ 收合手動編輯",
    "▲ 收起手动编辑",
    "▲ Hide Manual Input",
    "▲ 手動編集を隠す",
    "▲ 직접 입력 숨기기",
    "▲ Ocultar edición manual",
    "▲ Masquer la saisie manuelle",
    "▲ Manuelle Eingabe ausblenden",
]);
pub(crate) const MANUAL_EDIT: Label = Label([
    "✎ 手動編輯字串",
    "✎ 手动编辑字符串",
    "✎ Manual Edit",
    "✎ 手動で編集",
    "✎ 직접 편집",
    "✎ Edición manual",
    "✎ Édition manuelle",
    "✎ Manuell bearbeiten",
]);
pub(crate) const CLEAR: Label = Label([
    "清除",
    "清除",
    "Clear",
    "クリア",
    "지우기",
    "Limpiar",
    "Effacer",
    "Löschen",
]);
pub(crate) const CLEAR_FONTS_HINT: Label = Label([
    "清空自訂字型，回復系統預設",
    "清空自定义字体，恢复系统默认",
    "Clear custom fonts and use system default",
    "カスタムフォントを消去し、システム標準に戻す",
    "사용자 지정 글꼴을 지우고 시스템 기본값 사용",
    "Borrar fuentes personalizadas y usar la predeterminada del sistema",
    "Effacer les polices personnalisées et utiliser la police système",
    "Benutzerdefinierte Schriften löschen und Systemstandard verwenden",
]);
pub(crate) const FONT_LIST_HINT: Label = Label([
    "以逗號分隔，例如：JetBrainsMono Nerd Font, Noto Sans CJK TC",
    "以逗号分隔，例如：JetBrainsMono Nerd Font, Noto Sans CJK SC",
    "Comma-separated, e.g.: JetBrainsMono Nerd Font, Noto Sans CJK TC",
    "カンマ区切り、例: JetBrainsMono Nerd Font, Noto Sans CJK JP",
    "쉼표로 구분, 예: JetBrainsMono Nerd Font, Noto Sans CJK KR",
    "Separado por comas, ej.: JetBrainsMono Nerd Font, Noto Sans CJK TC",
    "Séparées par des virgules, ex. : JetBrainsMono Nerd Font, Noto Sans CJK TC",
    "Kommagetrennt, z. B.: JetBrainsMono Nerd Font, Noto Sans CJK TC",
]);
pub(crate) const APPLY: Label = Label([
    "✔ 套用",
    "✔ 套用",
    "✔ Apply",
    "✔ 適用",
    "✔ 적용",
    "✔ Aplicar",
    "✔ Appliquer",
    "✔ Anwenden",
]);
pub(crate) const FONT_SIZE: Label = Label([
    "字型大小 (Font Size)",
    "字体大小 (Font Size)",
    "Font Size",
    "フォントサイズ (Font Size)",
    "글꼴 크기 (Font Size)",
    "Tamaño de fuente",
    "Taille de la police",
    "Schriftgröße",
]);
pub(crate) const FONT_SIZE_HINT: Label = Label([
    "終端文字大小 (pt)",
    "终端文字大小 (pt)",
    "Terminal text size (pt)",
    "ターミナルの文字サイズ (pt)",
    "터미널 텍스트 크기 (pt)",
    "Tamaño del texto de la terminal (pt)",
    "Taille du texte du terminal (pt)",
    "Textgröße im Terminal (pt)",
]);
pub(crate) const LINE_HEIGHT: Label = Label([
    "行高倍率 (Line Height)",
    "行高倍率 (Line Height)",
    "Line Height",
    "行の高さ (Line Height)",
    "줄 높이 (Line Height)",
    "Altura de línea",
    "Hauteur de ligne",
    "Zeilenhöhe",
]);
pub(crate) const LINE_HEIGHT_HINT: Label = Label([
    "1.0 為緊湊，1.2 為標準舒適（即時套用）",
    "1.0 为紧凑，1.2 为标准舒适（实时应用）",
    "1.0 is compact, 1.2 is comfortable (applied live)",
    "1.0 はコンパクト、1.2 は標準（即時反映）",
    "1.0은 좁게, 1.2는 표준 간격 (즉시 적용)",
    "1.0 es compacto, 1.2 es cómodo (se aplica en vivo)",
    "1.0 est compact, 1.2 est confortable (appliqué en direct)",
    "1.0 ist kompakt, 1.2 ist komfortabel (sofort wirksam)",
]);
pub(crate) const WINDOW_LAYOUT: Label = Label([
    "視窗幾何與邊距 (Window & Layout)",
    "窗口几何与边距 (Window & Layout)",
    "Window & Layout",
    "ウインドウとレイアウト (Window & Layout)",
    "창 및 레이아웃 (Window & Layout)",
    "Ventana y diseño",
    "Fenêtre et disposition",
    "Fenster & Layout",
]);
pub(crate) const TERMINAL_SIZE: Label = Label([
    "預設終端大小 (Columns × Rows)",
    "默认终端大小 (Columns × Rows)",
    "Default Terminal Size (Columns × Rows)",
    "初期ターミナルサイズ (列 × 行)",
    "기본 터미널 크기 (열 × 행)",
    "Tamaño inicial de la terminal (Columnas × Filas)",
    "Taille initiale du terminal (Colonnes × Lignes)",
    "Standard-Terminalgröße (Spalten × Zeilen)",
]);
pub(crate) const TERMINAL_SIZE_HINT: Label = Label([
    "啟動時初始網格欄列數 (寬 × 高)",
    "启动时初始网格行列数 (宽 × 高)",
    "Initial grid columns and rows on startup",
    "起動時の初期グリッドサイズ（列数 × 行数）",
    "시작 시 초기 그리드 열 및 행 수",
    "Columnas y filas iniciales al iniciar",
    "Nombre initial de colonnes et de lignes au démarrage",
    "Anfängliche Spalten- und Zeilenanzahl beim Start",
]);
pub(crate) const COLUMNS: Label = Label([
    "寬 (Cols): ",
    "宽 (Cols): ",
    "Cols: ",
    "列: ",
    "열: ",
    "Cols.: ",
    "Col. : ",
    "Spalten: ",
]);
pub(crate) const ROWS: Label = Label([
    "高 (Rows): ",
    "高 (Rows): ",
    "Rows: ",
    "行: ",
    "행: ",
    "Filas: ",
    "Lig. : ",
    "Zeilen: ",
]);
pub(crate) const PADDING: Label = Label([
    "水平與垂直內距 (Padding X / Y)",
    "水平与垂直内边距 (Padding X / Y)",
    "Padding X / Y",
    "水平・垂直パディング (Padding X / Y)",
    "가로 / 세로 여백 (Padding X / Y)",
    "Relleno X / Y (Padding)",
    "Marge interne X / Y (Padding)",
    "Innenabstand X / Y (Padding)",
]);
pub(crate) const PADDING_HINT: Label = Label([
    "終端文字四周保留的留白像素",
    "终端文字四周保留的留白像素",
    "Inner margin around terminal cells in pixels",
    "ターミナル画面周囲の余白ピクセル数",
    "터미널 텍스트 주위의 내부 여백 픽셀",
    "Margen interior alrededor del texto en píxeles",
    "Marge intérieure autour des cellules en pixels",
    "Innerer Rand um die Terminalzellen in Pixeln",
]);
pub(crate) const PADDING_X: Label = Label([
    "左右 X: ",
    "左右 X: ",
    "X: ",
    "左右 X: ",
    "가로 X: ",
    "X: ",
    "X : ",
    "X: ",
]);
pub(crate) const PADDING_Y: Label = Label([
    "上下 Y: ",
    "上下 Y: ",
    "Y: ",
    "上下 Y: ",
    "세로 Y: ",
    "Y: ",
    "Y : ",
    "Y: ",
]);
pub(crate) const OPACITY: Label = Label([
    "背景不透明度 (Opacity)",
    "背景不透明度 (Opacity)",
    "Background Opacity",
    "背景の不透明度 (Opacity)",
    "배경 불투명도 (Opacity)",
    "Opacidad del fondo",
    "Opacité de l’arrière-plan",
    "Hintergrund-Deckkraft",
]);
pub(crate) const OPACITY_HINT: Label = Label([
    "1.0 為完全不透明，調低可搭配桌面透明效果",
    "1.0 为完全不透明，调低可搭配桌面透明效果",
    "1.0 is fully opaque; lower values enable window transparency",
    "1.0 で完全不透明。下げると背景が透過します",
    "1.0은 완전 불투명하며, 낮추면 창 투명 효과가 적용됩니다",
    "1.0 es totalmente opaco; valores menores activan la transparencia",
    "1.0 est totalement opaque ; des valeurs plus basses activent la transparence",
    "1.0 ist vollständig deckend; kleinere Werte aktivieren Transparenz",
]);
pub(crate) const DECORATIONS: Label = Label([
    "視窗邊框樣式 (Decorations)",
    "窗口边框样式 (Decorations)",
    "Window Decorations",
    "ウインドウ枠のスタイル (Decorations)",
    "창 테두리 스타일 (Decorations)",
    "Decoración de la ventana",
    "Décorations de la fenêtre",
    "Fensterdekoration",
]);
pub(crate) const DECORATIONS_HINT: Label = Label([
    "控制系統標題列與視窗外框顯示",
    "控制系统标题栏与窗口外框显示",
    "Control native title bar and window frame style",
    "システムタイトルバーとウインドウ枠の表示方法",
    "시스템 제목 표시줄 및 창 테두리 표시 방식 제어",
    "Controla la barra de título nativa y el marco de la ventana",
    "Contrôler la barre de titre native et le style de cadre",
    "Titelleiste und Fensterrahmen-Stil steuern",
]);
pub(crate) const FULL: Label = Label([
    "完整標題列",
    "完整标题栏",
    "Full",
    "標準枠",
    "전체 표시",
    "Completo",
    "Complète",
    "Voll",
]);
pub(crate) const TRANSPARENT: Label = Label([
    "透明融合",
    "透明融合",
    "Transparent",
    "透明統合",
    "투명 통합",
    "Transparente",
    "Transparente",
    "Transparent",
]);
pub(crate) const BORDERLESS: Label = Label([
    "無邊框",
    "无边框",
    "None",
    "枠なし",
    "테두리 없음",
    "Ninguno",
    "Aucune",
    "Keine",
]);
pub(crate) const STARTUP_MODE: Label = Label([
    "啟動模式 (Startup Mode)",
    "启动模式 (Startup Mode)",
    "Startup Mode",
    "起動モード (Startup Mode)",
    "시작 모드 (Startup Mode)",
    "Modo de inicio",
    "Mode de démarrage",
    "Startmodus",
]);
pub(crate) const STARTUP_HINT: Label = Label([
    "應用程式啟動時的初始視窗狀態",
    "应用程序启动时的初始窗口状态",
    "Initial window state when launching the application",
    "アプリケーション起動時のウインドウ状態",
    "애플리케이션 시작 시 초기 창 상태",
    "Estado inicial de la ventana al abrir la aplicación",
    "État initial de la fenêtre au lancement de l’application",
    "Anfänglicher Fensterzustand beim Starten der Anwendung",
]);
pub(crate) const NORMAL: Label = Label([
    "標準視窗",
    "标准窗口",
    "Normal",
    "標準",
    "일반 창",
    "Normal",
    "Normal",
    "Normal",
]);
pub(crate) const MAXIMIZED: Label = Label([
    "最大化",
    "最大化",
    "Maximized",
    "最大化",
    "최대화",
    "Maximizado",
    "Maximisé",
    "Maximiert",
]);
pub(crate) const FULLSCREEN: Label = Label([
    "全螢幕",
    "全屏幕",
    "Fullscreen",
    "フルスクリーン",
    "전체 화면",
    "Pantalla completa",
    "Plein écran",
    "Vollbild",
]);
pub(crate) const TAB_BAR: Label = Label([
    "分頁列顯示策略 (Tab Bar)",
    "标签栏显示策略 (Tab Bar)",
    "Tab Bar Visibility",
    "タブバーの表示ポリシー (Tab Bar)",
    "탭 막대 표시 정책 (Tab Bar)",
    "Visibilidad de la barra de pestañas",
    "Affichage de la barre d’onglets",
    "Tab-Leiste anzeigen",
]);
pub(crate) const TAB_BAR_HINT: Label = Label([
    "隱藏分頁列時，滑鼠移至視窗右上角仍會浮現 [AI] 與 [⚙] 快捷膠囊",
    "隐藏标签栏时，鼠标移至窗口右上角仍会浮现 [AI] 与 [⚙] 快捷胶囊",
    "When hidden, hovering top-right still reveals the [AI] and [⚙] quick buttons",
    "非表示時も右上にカーソルを合わせると [AI] と [⚙] ボタンが表示されます",
    "숨겨진 상태에서도 오른쪽 상단에 마우스를 올리면 [AI] 및 [⚙] 빠른 버튼이 표시됩니다",
    "Al ocultarse, pasar el cursor arriba a la derecha muestra los botones [AI] y [⚙]",
    "Même masquée, survoler le coin supérieur droit révèle les boutons [AI] et [⚙]",
    "Wenn ausgeblendet, erscheinen oben rechts beim Überfahren weiterhin [AI] und [⚙]",
]);
pub(crate) const ALWAYS: Label = Label([
    "恆常顯示",
    "始终显示",
    "Always",
    "常に表示",
    "항상 표시",
    "Siempre",
    "Toujours",
    "Immer",
]);
pub(crate) const AUTO_HIDE: Label = Label([
    "單頁自動隱藏",
    "单页自动隐藏",
    "Auto-hide",
    "1タブ時は隠す",
    "단일 탭 자동 숨김",
    "Ocultar auto.",
    "Auto",
    "Automatisch",
]);
pub(crate) const NEVER: Label = Label([
    "永不顯示",
    "从不显示",
    "Never",
    "非表示",
    "표시 안 함",
    "Nunca",
    "Jamais",
    "Nie",
]);
pub(crate) const AUTO_UPDATES: Label = Label([
    "啟動時自動檢查更新 (Auto-Check Updates)",
    "启动时自动检查更新 (Auto-Check Updates)",
    "Auto-Check for Updates on Startup",
    "起動時にアップデートを自動確認",
    "시작 시 자동으로 업데이트 확인",
    "Buscar actualizaciones automáticamente al iniciar",
    "Vérifier automatiquement les mises à jour au démarrage",
    "Beim Start automatisch nach Updates suchen",
]);
pub(crate) const AUTO_UPDATES_HINT: Label = Label([
    "啟動時於背景非阻塞檢查 GitHub Releases 是否有新版可 OTA 升級",
    "启动时于后台非阻塞检查 GitHub Releases 是否有新版可 OTA 升级",
    "Check GitHub Releases in the background on startup for OTA updates",
    "起動時にバックグラウンドで GitHub Releases の新バージョンを確認します",
    "시작 시 백그라운드에서 GitHub Releases의 새 OTA 업데이트를 확인합니다",
    "Comprobar GitHub Releases en segundo plano al iniciar para actualizaciones OTA",
    "Vérifier les nouvelles versions GitHub Releases en arrière-plan au démarrage",
    "Beim Start im Hintergrund auf GitHub Releases nach OTA-Updates suchen",
]);
pub(crate) const PRESET_THEMES: Label = Label([
    "色彩主題 (Preset Themes)",
    "色彩主题 (Preset Themes)",
    "Preset Themes",
    "プリセットテーマ (Preset Themes)",
    "프리셋 테마 (Preset Themes)",
    "Temas predefinidos",
    "Thèmes prédéfinis",
    "Vordefinierte Themen",
]);
pub(crate) const THEME_GALLERY: Label = Label([
    "一鍵主題卡片畫廊 (Theme Gallery)",
    "一键主题卡片画廊 (Theme Gallery)",
    "Theme Gallery",
    "テーマギャラリー (Theme Gallery)",
    "테마 갤러리 (Theme Gallery)",
    "Galería de temas",
    "Galerie de thèmes",
    "Themen-Galerie",
]);
pub(crate) const GALLERY_HINT: Label = Label([
    "點擊卡片立即套用主題底色與 ANSI 16 色調色盤（並重設自訂覆寫色）",
    "点击卡片立即套用主题底色与 ANSI 16 色调色板（并重置自定义覆盖色）",
    "Click a card to apply its colors and ANSI 16-color palette (resets custom overrides)",
    "カードをクリックするとテーマ配色と ANSI 16 色パレットを即座に適用します（カスタム色はリセット）",
    "카드를 클릭하면 테마 색상과 ANSI 16색 팔레트가 즉시 적용됩니다 (사용자 지정 색상 초기화)",
    "Haz clic en una tarjeta para aplicar sus colores y paleta ANSI de 16 colores",
    "Cliquez sur une carte pour appliquer ses couleurs et sa palette ANSI 16 couleurs",
    "Auf eine Karte klicken, um deren Farben und ANSI-16-Farbpalette anzuwenden",
]);
pub(crate) const PURE_BLACK: Label = Label([
    "Pure Black 經典黑 🖤",
    "Pure Black 经典黑 🖤",
    "Pure Black 🖤",
    "Pure Black 漆黒 🖤",
    "Pure Black 퓨어 블랙 🖤",
    "Pure Black Negro puro 🖤",
    "Pure Black Noir pur 🖤",
    "Pure Black Tiefschwarz 🖤",
]);
pub(crate) const COLOR_OVERRIDES: Label = Label([
    "自訂背景與文字顏色 (Custom Overrides)",
    "自定义背景与文字颜色 (Custom Overrides)",
    "Custom Color Overrides",
    "カスタム配色の上書き (Custom Overrides)",
    "사용자 지정 색상 덮어쓰기 (Custom Overrides)",
    "Colores personalizados",
    "Couleurs personnalisées",
    "Benutzerdefinierte Farben",
]);
pub(crate) const BACKGROUND: Label = Label([
    "背景底色 (Background)",
    "背景底色 (Background)",
    "Background",
    "背景色 (Background)",
    "배경색 (Background)",
    "Fondo (Background)",
    "Arrière-plan (Background)",
    "Hintergrund (Background)",
]);
pub(crate) const BACKGROUND_HINT: Label = Label([
    "留空則繼承主題預設背景色",
    "留空则继承主题默认背景色",
    "Leave empty to inherit theme background",
    "空欄の場合はテーマのデフォルト背景色を継承します",
    "비워 두면 테마의 기본 배경색을 상속합니다",
    "Dejar vacío para heredar el color de fondo del tema",
    "Laisser vide pour hériter de l’arrière-plan du thème",
    "Leer lassen, um die Hintergrundfarbe des Themas zu übernehmen",
]);
pub(crate) const OLED_BLACK: Label = Label([
    "OLED 純黑",
    "OLED 纯黑",
    "OLED Black",
    "OLED 純黒",
    "OLED 순수 검정",
    "Negro OLED",
    "Noir OLED",
    "OLED-Schwarz",
]);
pub(crate) const INK_BLACK: Label = Label([
    "深墨黑",
    "深墨黑",
    "Ink Black",
    "墨黒",
    "먹색 검정",
    "Negro tinta",
    "Noir d’encre",
    "Tintenschwarz",
]);
pub(crate) const MIDNIGHT: Label = Label([
    "藏青黑",
    "藏青黑",
    "Midnight",
    "ミッドナイト",
    "미드나잇",
    "Medianoche",
    "Minuit",
    "Mitternacht",
]);
pub(crate) const FOREGROUND: Label = Label([
    "前景文字色 (Foreground)",
    "前景文字色 (Foreground)",
    "Foreground",
    "文字色 (Foreground)",
    "전경 텍스트 색상 (Foreground)",
    "Texto (Foreground)",
    "Premier plan (Foreground)",
    "Vordergrund (Foreground)",
]);
pub(crate) const FOREGROUND_HINT: Label = Label([
    "留空則繼承主題預設文字色",
    "留空则继承主题默认文字色",
    "Leave empty to inherit theme foreground",
    "空欄の場合はテーマのデフォルト文字色を継承します",
    "비워 두면 테마의 기본 텍스트 색상을 상속합니다",
    "Dejar vacío para heredar el color de texto del tema",
    "Laisser vide pour hériter de la couleur de texte du thème",
    "Leer lassen, um die Textfarbe des Themas zu übernehmen",
]);
pub(crate) const BRIGHT_WHITE: Label = Label([
    "亮白",
    "亮白",
    "Bright White",
    "ブライトホワイト",
    "밝은 흰색",
    "Blanco brillante",
    "Blanc vif",
    "Hellweiß",
]);
pub(crate) const MATRIX_GREEN: Label = Label([
    "駭客綠",
    "黑客绿",
    "Matrix Green",
    "マトリックスグリーン",
    "매트릭스 그린",
    "Verde Matrix",
    "Vert Matrix",
    "Matrix-Grün",
]);
pub(crate) const AMBER: Label = Label([
    "琥珀黃",
    "琥珀黄",
    "Amber",
    "アンバー",
    "앰버 (호박색)",
    "Ámbar",
    "Ambre",
    "Bernstein",
]);
pub(crate) const CURSOR_COLOR: Label = Label([
    "游標顏色 (Cursor)",
    "光标颜色 (Cursor)",
    "Cursor Color",
    "カーソル色 (Cursor)",
    "커서 색상 (Cursor)",
    "Color del cursor",
    "Couleur du curseur",
    "Cursorfarbe",
]);
pub(crate) const CURSOR_COLOR_HINT: Label = Label([
    "留空則繼承主題預設游標色",
    "留空则继承主题默认光标色",
    "Leave empty to inherit theme cursor color",
    "空欄の場合はテーマのデフォルトカーソル色を継承します",
    "비워 두면 테마의 기본 커서 색상을 상속합니다",
    "Dejar vacío para heredar el color de cursor del tema",
    "Laisser vide pour hériter de la couleur du curseur du thème",
    "Leer lassen, um die Cursorfarbe des Themas zu übernehmen",
]);
pub(crate) const MAC_BLUE: Label = Label([
    "macOS 藍",
    "macOS 蓝",
    "macOS Blue",
    "macOS ブルー",
    "macOS 블루",
    "Azul macOS",
    "Bleu macOS",
    "macOS-Blau",
]);
pub(crate) const GREEN: Label = Label([
    "翠綠",
    "翠绿",
    "Green",
    "グリーン",
    "초록",
    "Verde",
    "Vert",
    "Grün",
]);
pub(crate) const RED: Label = Label([
    "鮮紅",
    "鲜红",
    "Red",
    "レッド",
    "빨강",
    "Rojo",
    "Rouge",
    "Rot",
]);
pub(crate) const SELECTION_BG: Label = Label([
    "選取文字底色 (Selection)",
    "选中文字底色 (Selection)",
    "Selection Background",
    "選択範囲の背景色 (Selection)",
    "선택 영역 배경색 (Selection)",
    "Fondo de selección",
    "Fond de sélection",
    "Auswahl-Hintergrund",
]);
pub(crate) const SELECTION_HINT: Label = Label([
    "滑鼠反白選取範圍的背景色",
    "鼠标高亮选中范围的背景色",
    "Highlight background color for selected text",
    "マウスで選択したテキスト範囲のハイライト背景色",
    "마우스로 선택한 텍스트의 강조 배경색",
    "Color de fondo al resaltar texto seleccionado",
    "Couleur de surbrillance du texte sélectionné",
    "Hervorhebungsfarbe für ausgewählten Text",
]);
pub(crate) const CLASSIC_BLUE: Label = Label([
    "經典藍選取",
    "经典蓝选中",
    "Classic Blue",
    "クラシックブルー",
    "클래식 블루",
    "Azul clásico",
    "Bleu classique",
    "Klassisches Blau",
]);
pub(crate) const SOFT_GRAY: Label = Label([
    "柔和灰選取",
    "柔和灰选中",
    "Soft Gray",
    "ソフトグレー",
    "소프트 그레이",
    "Gris suave",
    "Gris doux",
    "Sanftes Grau",
]);
pub(crate) const ANSI_PALETTE: Label = Label([
    "進階 ANSI 16 色調色盤 (ANSI 16-Color Palette)",
    "高级 ANSI 16 色调色板 (ANSI 16-Color Palette)",
    "ANSI 16-Color Palette",
    "詳細 ANSI 16 色パレット (ANSI 16-Color Palette)",
    "고급 ANSI 16색 팔레트 (ANSI 16-Color Palette)",
    "Paleta ANSI de 16 colores",
    "Palette ANSI 16 couleurs",
    "ANSI-16-Farbpalette",
]);
pub(crate) const ANSI_OVERRIDE: Label = Label([
    "個別覆寫終端機 ANSI 16 色 (color0 ~ color15)",
    "单独覆盖终端 ANSI 16 色 (color0 ~ color15)",
    "Override Individual ANSI 16 Colors (color0 ~ color15)",
    "ANSI 16 色の個別カスタマイズ (color0 ~ color15)",
    "개별 ANSI 16색 덮어쓰기 (color0 ~ color15)",
    "Personalizar los 16 colores ANSI individuales (color0 ~ color15)",
    "Personnaliser individuellement les 16 couleurs ANSI (color0 ~ color15)",
    "Einzelne ANSI-16-Farben überschreiben (color0 ~ color15)",
]);
pub(crate) const ANSI_HINT: Label = Label([
    "可微調標準 8 色與高亮 8 色；留空代表使用當前主題預設值。",
    "可微调标准 8 色与高亮 8 色；留空代表使用当前主题默认值。",
    "Fine-tune normal and bright ANSI colors; leave empty to use theme defaults.",
    "標準 8 色と高輝度 8 色を微調整できます。空欄でテーマのデフォルト値を使用します。",
    "표준 8색과 밝은 8색을 미세 조정합니다. 비워 두면 테마 기본값을 사용합니다.",
    "Ajusta los colores ANSI normales y brillantes; déjalo vacío para usar el tema.",
    "Ajustez les couleurs ANSI normales et vives ; laissez vide pour les valeurs du thème.",
    "Normale und helle ANSI-Farben anpassen; leer lassen für Themen-Standard.",
]);
pub(crate) const HIDE_ANSI: Label = Label([
    "▼ 收合 ANSI 16 色設定表",
    "▼ 收起 ANSI 16 色设置表",
    "▼ Hide ANSI 16-Color Table",
    "▼ ANSI 16 色テーブルを隠す",
    "▼ ANSI 16색 설정표 접기",
    "▼ Ocultar tabla ANSI de 16 colores",
    "▼ Masquer la table ANSI 16 couleurs",
    "▼ ANSI-16-Farbtabelle ausblenden",
]);
pub(crate) const SHOW_ANSI: Label = Label([
    "▶ 展開 ANSI 16 色設定表 (0~15)",
    "▶ 展开 ANSI 16 色设置表 (0~15)",
    "▶ Show ANSI 16-Color Table (0~15)",
    "▶ ANSI 16 色テーブルを展開 (0~15)",
    "▶ ANSI 16색 설정표 펼치기 (0~15)",
    "▶ Mostrar tabla ANSI de 16 colores (0~15)",
    "▶ Afficher la table ANSI 16 couleurs (0~15)",
    "▶ ANSI-16-Farbtabelle anzeigen (0~15)",
]);
pub(crate) const RESET_PALETTE: Label = Label([
    "🔄 全部重設為主題預設",
    "🔄 全部重置为主题默认",
    "🔄 Reset All to Theme Default",
    "🔄 すべてテーマのデフォルトに戻す",
    "🔄 모두 테마 기본값으로 재설정",
    "🔄 Restablecer todo al tema",
    "🔄 Tout réinitialiser au thème",
    "🔄 Alle auf Themen-Standard zurücksetzen",
]);
pub(crate) const RESET_PALETTE_HINT: Label = Label([
    "清除所有 color0 ~ color15 自訂覆寫",
    "清除所有 color0 ~ color15 自定义覆盖",
    "Clear all color0 ~ color15 overrides",
    "color0 〜 color15 のすべてのカスタム設定をクリア",
    "모든 color0 ~ color15 사용자 지정 색상 지우기",
    "Borrar todas las personalizaciones de color0 ~ color15",
    "Effacer toutes les couleurs personnalisées color0 ~ color15",
    "Alle Überschreibungen für color0 ~ color15 löschen",
]);
pub(crate) const ANSI_BLACK: Label = Label([
    "0 黑 (Black)",
    "0 黑 (Black)",
    "0 Black",
    "0 黒 (Black)",
    "0 검정 (Black)",
    "0 Negro",
    "0 Noir",
    "0 Schwarz",
]);
pub(crate) const ANSI_RED: Label = Label([
    "1 紅 (Red)",
    "1 红 (Red)",
    "1 Red",
    "1 赤 (Red)",
    "1 빨강 (Red)",
    "1 Rojo",
    "1 Rouge",
    "1 Rot",
]);
pub(crate) const ANSI_GREEN: Label = Label([
    "2 綠 (Green)",
    "2 绿 (Green)",
    "2 Green",
    "2 緑 (Green)",
    "2 초록 (Green)",
    "2 Verde",
    "2 Vert",
    "2 Grün",
]);
pub(crate) const ANSI_YELLOW: Label = Label([
    "3 黃 (Yellow)",
    "3 黄 (Yellow)",
    "3 Yellow",
    "3 黄 (Yellow)",
    "3 노랑 (Yellow)",
    "3 Amarillo",
    "3 Jaune",
    "3 Gelb",
]);
pub(crate) const ANSI_BLUE: Label = Label([
    "4 藍 (Blue)",
    "4 蓝 (Blue)",
    "4 Blue",
    "4 青 (Blue)",
    "4 파랑 (Blue)",
    "4 Azul",
    "4 Bleu",
    "4 Blau",
]);
pub(crate) const ANSI_MAGENTA: Label = Label([
    "5 洋紅 (Magenta)",
    "5 洋红 (Magenta)",
    "5 Magenta",
    "5 マゼンタ (Magenta)",
    "5 마젠타 (Magenta)",
    "5 Magenta",
    "5 Magenta",
    "5 Magenta",
]);
pub(crate) const ANSI_CYAN: Label = Label([
    "6 青 (Cyan)",
    "6 青 (Cyan)",
    "6 Cyan",
    "6 シアン (Cyan)",
    "6 시안 (Cyan)",
    "6 Cian",
    "6 Cyan",
    "6 Cyan",
]);
pub(crate) const ANSI_WHITE: Label = Label([
    "7 白 (White)",
    "7 白 (White)",
    "7 White",
    "7 白 (White)",
    "7 흰색 (White)",
    "7 Blanco",
    "7 Blanc",
    "7 Weiß",
]);
pub(crate) const ANSI_BRIGHT_BLACK: Label = Label([
    "8 亮黑 (BrBlack)",
    "8 亮黑 (BrBlack)",
    "8 BrBlack",
    "8 明るい黒 (BrBlack)",
    "8 밝은 검정 (BrBlack)",
    "8 Negro br.",
    "8 Noir vif",
    "8 Hellschwarz",
]);
pub(crate) const ANSI_BRIGHT_RED: Label = Label([
    "9 亮紅 (BrRed)",
    "9 亮红 (BrRed)",
    "9 BrRed",
    "9 明るい赤 (BrRed)",
    "9 밝은 빨강 (BrRed)",
    "9 Rojo br.",
    "9 Rouge vif",
    "9 Hellrot",
]);
pub(crate) const ANSI_BRIGHT_GREEN: Label = Label([
    "10 亮綠 (BrGreen)",
    "10 亮绿 (BrGreen)",
    "10 BrGreen",
    "10 明るい緑 (BrGreen)",
    "10 밝은 초록 (BrGreen)",
    "10 Verde br.",
    "10 Vert vif",
    "10 Hellgrün",
]);
pub(crate) const ANSI_BRIGHT_YELLOW: Label = Label([
    "11 亮黃 (BrYellow)",
    "11 亮黄 (BrYellow)",
    "11 BrYellow",
    "11 明るい黄 (BrYellow)",
    "11 밝은 노랑 (BrYellow)",
    "11 Amarillo br.",
    "11 Jaune vif",
    "11 Hellgelb",
]);
pub(crate) const ANSI_BRIGHT_BLUE: Label = Label([
    "12 亮藍 (BrBlue)",
    "12 亮蓝 (BrBlue)",
    "12 BrBlue",
    "12 明るい青 (BrBlue)",
    "12 밝은 파랑 (BrBlue)",
    "12 Azul br.",
    "12 Bleu vif",
    "12 Hellblau",
]);
pub(crate) const ANSI_BRIGHT_MAGENTA: Label = Label([
    "13 亮洋紅 (BrMag)",
    "13 亮洋红 (BrMag)",
    "13 BrMag",
    "13 明るいマゼンタ (BrMag)",
    "13 밝은 마젠타 (BrMag)",
    "13 Magenta br.",
    "13 Magenta vif",
    "13 Hellmagenta",
]);
pub(crate) const ANSI_BRIGHT_CYAN: Label = Label([
    "14 亮青 (BrCyan)",
    "14 亮青 (BrCyan)",
    "14 BrCyan",
    "14 明るいシアン (BrCyan)",
    "14 밝은 시안 (BrCyan)",
    "14 Cian br.",
    "14 Cyan vif",
    "14 Hellcyan",
]);
pub(crate) const ANSI_BRIGHT_WHITE: Label = Label([
    "15 亮白 (BrWhite)",
    "15 亮白 (BrWhite)",
    "15 BrWhite",
    "15 明るい白 (BrWhite)",
    "15 밝은 흰색 (BrWhite)",
    "15 Blanco br.",
    "15 Blanc vif",
    "15 Hellweiß",
]);
pub(crate) const RESET_THEME: Label = Label([
    "重設為主題預設",
    "重置为主题默认",
    "Reset to theme default",
    "テーマのデフォルトに戻す",
    "테마 기본값으로 재설정",
    "Restablecer al color del tema",
    "Rétablir la couleur du thème",
    "Auf Themen-Standard zurücksetzen",
]);
pub(crate) const SHELL_ENVIRONMENT: Label = Label([
    "Shell 與啟動環境 (Shell & Environment)",
    "Shell 与启动环境 (Shell & Environment)",
    "Shell & Environment",
    "シェルと起動環境 (Shell & Environment)",
    "셸 및 시작 환경 (Shell & Environment)",
    "Shell y entorno",
    "Shell et environnement",
    "Shell & Umgebung",
]);
pub(crate) const TERM_VARIABLE: Label = Label([
    "TERM 模擬器代碼",
    "TERM 模拟器代码",
    "TERM Variable",
    "TERM 環境変数",
    "TERM 환경 변수",
    "Variable TERM",
    "Variable TERM",
    "TERM-Variable",
]);
pub(crate) const TERM_HINT: Label = Label([
    "環境變數 $TERM 預設值",
    "环境变量 $TERM 默认值",
    "Default value for $TERM environment variable",
    "環境変数 $TERM のデフォルト値",
    "$TERM 환경 변수의 기본값",
    "Valor predeterminado para la variable de entorno $TERM",
    "Valeur par défaut de la variable d’environnement $TERM",
    "Standardwert für die Umgebungsvariable $TERM",
]);
#[cfg(not(target_os = "windows"))]
pub(crate) const DEFAULT_SHELL_UNIX: Label = Label([
    "系統預設",
    "系统默认",
    "System Default",
    "システム標準",
    "시스템 기본값",
    "Predeterminado del sistema",
    "Par défaut du système",
    "Systemstandard",
]);
#[cfg(target_os = "windows")]
pub(crate) const DEFAULT_SHELL_WINDOWS: Label = Label([
    "系統預設 (System Default)",
    "系统默认 (System Default)",
    "System Default",
    "システム標準",
    "시스템 기본값",
    "Predeterminado del sistema",
    "Par défaut du système",
    "Systemstandard",
]);
pub(crate) const CUSTOM: Label = Label([
    "自訂",
    "自定义",
    "Custom",
    "カスタム",
    "사용자 지정",
    "Personalizado",
    "Personnalisé",
    "Benutzerdefiniert",
]);
#[cfg(target_os = "windows")]
pub(crate) const SHELL_HINT_WINDOWS: Label = Label([
    "自由切換命令提示字元、Windows PowerShell 或 PowerShell 7",
    "自由切换命令提示符、Windows PowerShell 或 PowerShell 7",
    "Switch between Command Prompt, Windows PowerShell, or PowerShell 7",
    "コマンド プロンプト、Windows PowerShell、PowerShell 7 を切り替え",
    "명령 프롬프트, Windows PowerShell 또는 PowerShell 7 간 전환",
    "Cambiar entre Símbolo del sistema, Windows PowerShell o PowerShell 7",
    "Basculer entre Invite de commandes, Windows PowerShell ou PowerShell 7",
    "Zwischen Eingabeaufforderung, Windows PowerShell und PowerShell 7 wechseln",
]);
#[cfg(not(target_os = "windows"))]
pub(crate) const SHELL_HINT_UNIX: Label = Label([
    "自動偵測系統已安裝的 Shell（如 Bash、Zsh、Fish 等）並去除重複連結",
    "自动检测系统已安装的 Shell（如 Bash、Zsh、Fish 等）并去除重复链接",
    "Automatically detects installed system shells (Bash, Zsh, Fish, etc.)",
    "インストール済みのシステムシェル（Bash、Zsh、Fish など）を自動検出します",
    "시스템에 설치된 셸(Bash, Zsh, Fish 등)을 자동으로 감지합니다",
    "Detecta automáticamente los shells instalados (Bash, Zsh, Fish, etc.)",
    "Détecte automatiquement les shells installés (Bash, Zsh, Fish, etc.)",
    "Erkennt automatisch installierte System-Shells (Bash, Zsh, Fish usw.)",
]);
pub(crate) const DEFAULT_SHELL: Label = Label([
    "預設 Shell 核心",
    "默认 Shell 核心",
    "Default Shell",
    "デフォルトシェル",
    "기본 셸",
    "Shell predeterminado",
    "Shell par défaut",
    "Standard-Shell",
]);
pub(crate) const USE_SYSTEM_SHELL: Label = Label([
    "系統預設 ($SHELL / System Default)",
    "系统默认 ($SHELL / System Default)",
    "System Default ($SHELL)",
    "システム標準 ($SHELL)",
    "시스템 기본값 ($SHELL)",
    "Predeterminado del sistema ($SHELL)",
    "Système par défaut ($SHELL)",
    "Systemstandard ($SHELL)",
]);
pub(crate) const NOT_INSTALLED: Label = Label([
    "未安裝",
    "未安装",
    "Not Installed",
    "未インストール",
    "설치되지 않음",
    "No instalado",
    "Non installé",
    "Nicht installiert",
]);
pub(crate) const CUSTOM_SHELL: Label = Label([
    "自訂 Shell 路徑 (Custom...)",
    "自定义 Shell 路径 (Custom...)",
    "Custom Shell Path (Custom...)",
    "カスタムシェルパス (Custom...)",
    "사용자 지정 셸 경로 (Custom...)",
    "Ruta de shell personalizada (Custom...)",
    "Chemin de shell personnalisé (Custom...)",
    "Benutzerdefinierter Shell-Pfad (Custom...)",
]);
pub(crate) const QUICK_SHELL: Label = Label([
    "快速切換常用 Shell",
    "快速切换常用 Shell",
    "Quick Shell Switch",
    "シェルのクイック切り替え",
    "빠른 셸 전환",
    "Cambio rápido de shell",
    "Changement rapide de shell",
    "Schneller Shell-Wechsel",
]);
pub(crate) const QUICK_SHELL_HINT: Label = Label([
    "點擊按鈕一鍵切換新分頁預設啟動的 Shell",
    "点击按钮一键切换新标签页默认启动的 Shell",
    "One-click switch for the default shell of new tabs",
    "ワンクリックで新規タブのデフォルトシェルを切り替えます",
    "버튼 클릭 한 번으로 새 탭의 기본 셸을 전환합니다",
    "Cambia con un clic el shell predeterminado para nuevas pestañas",
    "Changez en un clic le shell par défaut des nouveaux onglets",
    "Standard-Shell für neue Tabs mit einem Klick wechseln",
]);
pub(crate) const SYSTEM_SHELL: Label = Label([
    "🌟 系統預設",
    "🌟 系统默认",
    "🌟 System Default",
    "🌟 システム標準",
    "🌟 시스템 기본값",
    "🌟 Sistema",
    "🌟 Système",
    "🌟 Systemstandard",
]);
pub(crate) const CUSTOM_PROGRAM: Label = Label([
    "手動指定執行檔路徑與參數",
    "手动指定可执行文件路径与参数",
    "Custom Executable Path & Arguments",
    "実行ファイルパスと引数を手動指定",
    "실행 파일 경로 및 인수 직접 지정",
    "Ruta de ejecutable y argumentos personalizados",
    "Chemin d’exécutable et arguments personnalisés",
    "Benutzerdefinierter Programm-Pfad & Argumente",
]);
pub(crate) const CUSTOM_PROGRAM_HINT: Label = Label([
    "需要傳遞特殊啟動 flag 時開啟",
    "需要传递特殊启动 flag 时开启",
    "Enable when custom startup flags are needed",
    "特別な起動フラグを渡す必要がある場合に有効化します",
    "특별한 시작 플래그를 전달해야 할 때 활성화합니다",
    "Actívalo cuando necesites indicadores de inicio personalizados",
    "Activer lorsque des options de lancement spécifiques sont nécessaires",
    "Aktivieren, wenn spezielle Startparameter benötigt werden",
]);
#[cfg(not(target_os = "windows"))]
pub(crate) const SHELL_PATH_HINT: Label = Label([
    "/bin/zsh 或 /usr/bin/fish",
    "/bin/zsh 或 /usr/bin/fish",
    "/bin/zsh or /usr/bin/fish",
    "/bin/zsh または /usr/bin/fish",
    "/bin/zsh 또는 /usr/bin/fish",
    "/bin/zsh o /usr/bin/fish",
    "/bin/zsh ou /usr/bin/fish",
    "/bin/zsh oder /usr/bin/fish",
]);
pub(crate) const PROGRAM: Label = Label([
    "執行檔路徑 (Program)",
    "可执行文件路径 (Program)",
    "Program",
    "実行ファイルパス (Program)",
    "실행 파일 경로 (Program)",
    "Programa (Program)",
    "Programme (Program)",
    "Programm (Program)",
]);
pub(crate) const ARGUMENTS: Label = Label([
    "啟動參數 (Arguments)",
    "启动参数 (Arguments)",
    "Arguments",
    "起動引数 (Arguments)",
    "시작 인수 (Arguments)",
    "Argumentos (Arguments)",
    "Arguments",
    "Argumente (Arguments)",
]);
pub(crate) const WORKING_DIRECTORY: Label = Label([
    "初始工作目錄 (Working Directory)",
    "初始工作目录 (Working Directory)",
    "Working Directory",
    "初期作業ディレクトリ (Working Directory)",
    "초기 작업 디렉터리 (Working Directory)",
    "Directorio de trabajo",
    "Répertoire de travail",
    "Arbeitsverzeichnis",
]);
pub(crate) const WORKING_DIRECTORY_HINT: Label = Label([
    "終端啟動時的預設路徑（留空則為家目錄 ~/）",
    "终端启动时的默认路径（留空则为主目录 ~/）",
    "Default directory on startup (leave empty for home ~/)",
    "起動時のデフォルトパス（空欄でホームディレクトリ ~/）",
    "시작 시 기본 경로 (비워 두면 홈 디렉터리 ~/ 사용)",
    "Directorio predeterminado al iniciar (vacío para usar ~/)",
    "Répertoire par défaut au démarrage (vide pour le dossier personnel ~/ )",
    "Standardverzeichnis beim Start (leer lassen für Home ~/)",
]);
pub(crate) const HOME_DIRECTORY: Label = Label([
    "預設使用者家目錄 (~/)",
    "默认用户主目录 (~/)",
    "Default user home (~/)",
    "ユーザーのホームディレクトリ (~/)",
    "기본 사용자 홈 디렉터리 (~/)",
    "Carpeta personal del usuario (~/)",
    "Dossier personnel par défaut (~/)",
    "Standard-Benutzerordner (~/)",
]);
pub(crate) const BUFFER_INTERACTION: Label = Label([
    "緩衝區與操作行為 (Buffer & Interaction)",
    "缓冲区与操作行为 (Buffer & Interaction)",
    "Buffer & Interaction",
    "バッファと操作動作 (Buffer & Interaction)",
    "버퍼 및 상호작용 동작 (Buffer & Interaction)",
    "Búfer e interacción",
    "Tampon et interaction",
    "Puffer & Interaktion",
]);
pub(crate) const RIGHT_CLICK_ACTION: Label = Label([
    "滑鼠右鍵行為 (Right-Click Action)",
    "鼠标右键行为 (Right-Click Action)",
    "Right-Click Action",
    "右クリックの動作 (Right-Click Action)",
    "마우스 오른쪽 클릭 동작 (Right-Click Action)",
    "Acción de clic derecho",
    "Action du clic droit",
    "Rechtsklick-Aktion",
]);
pub(crate) const RIGHT_CLICK_HINT: Label = Label([
    "按住 Shift + 右鍵 可隨時執行另一種行為",
    "按住 Shift + 右键 可随时执行另一种行为",
    "Hold Shift + Right-Click to perform the alternate action",
    "Shift + 右クリックでもう一方の動作を実行できます",
    "Shift + 오른쪽 클릭으로 다른 동작을 언제든 실행할 수 있습니다",
    "Mantén Shift + clic derecho para realizar la acción alternativa",
    "Maintenez Maj + clic droit pour effectuer l’action alternative",
    "Umschalt + Rechtsklick gedrückt halten, um die alternative Aktion auszuführen",
]);
pub(crate) const CONTEXT_MENU: Label = Label([
    "開啟快捷選單 (預設)",
    "打开快捷菜单 (默认)",
    "Context Menu",
    "コンテキストメニュー (標準)",
    "컨텍스트 메뉴 열기 (기본값)",
    "Menú contextual",
    "Menu contextuel",
    "Kontextmenü",
]);
pub(crate) const PASTE_CLIPBOARD: Label = Label([
    "直接貼上剪貼簿",
    "直接粘贴剪贴板",
    "Paste Clipboard",
    "クリップボードを貼り付け",
    "클립보드 붙여넣기",
    "Pegar portapapeles",
    "Coller le presse-papiers",
    "Zwischenablage einfügen",
]);
pub(crate) const OSC52: Label = Label([
    "OSC 52 剪貼簿權限 (OSC 52 Clipboard)",
    "OSC 52 剪贴板权限 (OSC 52 Clipboard)",
    "OSC 52 Clipboard Access",
    "OSC 52 Clipboard Access",
    "OSC 52 Clipboard Access",
    "OSC 52 Clipboard Access",
    "OSC 52 Clipboard Access",
    "OSC 52 Clipboard Access",
]);
pub(crate) const OSC52_HINT: Label = Label([
    "控制遠端 SSH 或 TUI 程式讀寫系統剪貼簿的權限",
    "控制远程 SSH 或 TUI 程序读写系统剪贴板的权限",
    "Control terminal programs reading or writing the system clipboard",
    "Control terminal programs reading or writing the system clipboard",
    "Control terminal programs reading or writing the system clipboard",
    "Control terminal programs reading or writing the system clipboard",
    "Control terminal programs reading or writing the system clipboard",
    "Control terminal programs reading or writing the system clipboard",
]);
pub(crate) const WRITE_ONLY: Label = Label([
    "僅允許寫入 (預設)",
    "仅允许写入 (默认)",
    "Write Only",
    "Write Only",
    "Write Only",
    "Write Only",
    "Write Only",
    "Write Only",
]);
pub(crate) const READ_WRITE: Label = Label([
    "允許讀寫",
    "允许读写",
    "Read & Write",
    "Read & Write",
    "Read & Write",
    "Read & Write",
    "Read & Write",
    "Read & Write",
]);
pub(crate) const DISABLED: Label = Label([
    "停用", "禁用", "Disabled", "Disabled", "Disabled", "Disabled", "Disabled", "Disabled",
]);
pub(crate) const SHELL_INTEGRATION: Label = Label([
    "自動 Shell 整合 (Shell Integration)",
    "自动 Shell 整合 (Shell Integration)",
    "Shell Integration (OSC 133 / OSC 7)",
    "Shell Integration (OSC 133 / OSC 7)",
    "Shell Integration (OSC 133 / OSC 7)",
    "Shell Integration (OSC 133 / OSC 7)",
    "Shell Integration (OSC 133 / OSC 7)",
    "Shell Integration (OSC 133 / OSC 7)",
]);
pub(crate) const SHELL_INTEGRATION_HINT: Label = Label([
    "為 zsh / bash / fish 自動注入提示符跳轉與目錄同步鉤子",
    "为 zsh / bash / fish 自动注入提示符跳转与目录同步钩子",
    "Auto-inject prompt navigation and CWD hooks for new shells",
    "Auto-inject prompt navigation and CWD hooks for new shells",
    "Auto-inject prompt navigation and CWD hooks for new shells",
    "Auto-inject prompt navigation and CWD hooks for new shells",
    "Auto-inject prompt navigation and CWD hooks for new shells",
    "Auto-inject prompt navigation and CWD hooks for new shells",
]);
pub(crate) const PROMPT_MARKS: Label = Label([
    "提示符狀態標記 (Prompt Gutter Marks)",
    "提示符状态标记 (Prompt Gutter Marks)",
    "Semantic Prompt Gutter Marks",
    "Semantic Prompt Gutter Marks",
    "Semantic Prompt Gutter Marks",
    "Semantic Prompt Gutter Marks",
    "Semantic Prompt Gutter Marks",
    "Semantic Prompt Gutter Marks",
]);
pub(crate) const PROMPT_MARKS_HINT: Label = Label([
    "在左側邊距顯示指令執行狀態細線（成功淡綠 / 失敗紅色）",
    "在左侧边距显示命令执行状态细线（成功淡绿 / 失败红色）",
    "Show command exit status indicators in the left margin",
    "Show command exit status indicators in the left margin",
    "Show command exit status indicators in the left margin",
    "Show command exit status indicators in the left margin",
    "Show command exit status indicators in the left margin",
    "Show command exit status indicators in the left margin",
]);
pub(crate) const SCROLLBACK: Label = Label([
    "滾動歷史行數 (Scrollback)",
    "滚动历史行数 (Scrollback)",
    "Scrollback Lines",
    "スクロールバック行数 (Scrollback)",
    "스크롤백 줄 수 (Scrollback)",
    "Líneas de historial (Scrollback)",
    "Lignes d’historique (Scrollback)",
    "Scrollback-Zeilen",
]);
pub(crate) const SCROLLBACK_HINT: Label = Label([
    "保留向上捲動緩衝行數",
    "保留向上滚动缓冲行数",
    "Number of scrollback history lines retained",
    "上スクロール用に保持する履歴行数",
    "위로 스크롤할 때 유지되는 기록 줄 수",
    "Número de líneas de historial conservadas al desplazar",
    "Nombre de lignes conservées dans l’historique de défilement",
    "Anzahl der gespeicherten Zeilen im Scrollback-Verlauf",
]);
pub(crate) const LINES: Label = Label([
    " 行", " 行", " lines", " 行", " 줄", " líneas", " lignes", " Zeilen",
]);
pub(crate) const OPTION_AS_META: Label = Label([
    "Alt / Option 鍵 Meta 模式",
    "Alt / Option 键 Meta 模式",
    "Alt / Option as Meta",
    "Alt / Option キーの Meta モード",
    "Alt / Option 키 Meta 모드",
    "Tecla Alt / Option como Meta",
    "Touche Alt / Option comme Meta",
    "Alt / Option als Meta-Taste",
]);
pub(crate) const META_HINT: Label = Label([
    "控制 Alt / Option 鍵是否發送終端機 Meta (Esc+) 序列",
    "控制 Alt / Option 键是否发送终端 Meta (Esc+) 序列",
    "Control whether Alt / Option keys send terminal Meta (Esc+) sequences",
    "Alt / Option キーがターミナルの Meta (Esc+) シーケンスを送信するか制御します",
    "Alt / Option 키가 터미널 Meta (Esc+) 시퀀스를 보낼지 제어합니다",
    "Controla si las teclas Alt / Option envían secuencias Meta (Esc+)",
    "Contrôle si les touches Alt / Option envoient des séquences Meta (Esc+)",
    "Steuert, ob Alt / Option-Tasten Terminal-Meta-Sequenzen (Esc+) senden",
]);
pub(crate) const BOTH_META: Label = Label([
    "左右均作 Meta",
    "左右均作 Meta",
    "Both",
    "両方とも Meta",
    "양쪽 모두",
    "Ambos",
    "Les deux",
    "Beide",
]);
pub(crate) const LEFT_ONLY: Label = Label([
    "僅左側",
    "仅左侧",
    "Left Only",
    "左のみ",
    "왼쪽만",
    "Solo izquierda",
    "Gauche seule",
    "Nur links",
]);
pub(crate) const RIGHT_ONLY: Label = Label([
    "僅右側",
    "仅右侧",
    "Right Only",
    "右のみ",
    "오른쪽만",
    "Solo derecha",
    "Droite seule",
    "Nur rechts",
]);
pub(crate) const NO_META: Label = Label([
    "關閉",
    "关闭",
    "None",
    "無効",
    "사용 안 함",
    "Desactivado",
    "Désactivé",
    "Aus",
]);
pub(crate) const TERMINAL_BELL: Label = Label([
    "終端鈴聲模式 (Bell)",
    "终端响铃模式 (Bell)",
    "Terminal Bell",
    "ターミナルベル (Bell)",
    "터미널 벨 모드 (Bell)",
    "Campana de la terminal (Bell)",
    "Cloche du terminal (Bell)",
    "Terminal-Glocke (Bell)",
]);
pub(crate) const BELL_HINT: Label = Label([
    "收到 BEL 警示訊號時的回饋方式",
    "收到 BEL 警示信号时的反馈方式",
    "Feedback style when BEL character is received",
    "BEL 制御文字を受信した際の通知方法",
    "BEL 경고 신호를 받았을 때의 피드백 방식",
    "Tipo de aviso al recibir el carácter BEL",
    "Type de retour lors de la réception du caractère BEL",
    "Rückmeldung beim Empfang des BEL-Zeichens",
]);
pub(crate) const VISUAL: Label = Label([
    "視覺閃爍",
    "视觉闪烁",
    "Visual",
    "視覚点滅",
    "시각적 깜빡임",
    "Visual",
    "Visuel",
    "Visuell",
]);
pub(crate) const SOUND: Label = Label([
    "系統聲音",
    "系统声音",
    "Sound",
    "システム音",
    "시스템 소리",
    "Sonido",
    "Son",
    "Ton",
]);
pub(crate) const MUTED: Label = Label([
    "靜音",
    "静音",
    "Muted",
    "ミュート",
    "무음",
    "Silenciado",
    "Muet",
    "Stumm",
]);
pub(crate) const CURSOR_STYLE: Label = Label([
    "游標樣式與動態 (Cursor Style)",
    "光标样式与动态 (Cursor Style)",
    "Cursor Style & Animation",
    "カーソル形状とアニメーション (Cursor Style)",
    "커서 스타일 및 애니메이션 (Cursor Style)",
    "Estilo y animación del cursor",
    "Style et animation du curseur",
    "Cursor-Stil & Animation",
]);
pub(crate) const CURSOR_SHAPE: Label = Label([
    "游標形狀 (Shape)",
    "光标形状 (Shape)",
    "Cursor Shape",
    "カーソル形状 (Shape)",
    "커서 모양 (Shape)",
    "Forma del cursor",
    "Forme du curseur",
    "Cursorform",
]);
pub(crate) const CURSOR_HINT: Label = Label([
    "終端游標幾何外觀（上方預覽盒可即時檢視）",
    "终端光标几何外观（上方预览框可实时查看）",
    "Terminal cursor geometry (previewed live above)",
    "ターミナルカーソルの形状（上部プレビューに即時反映）",
    "터미널 커서 모양 (위 미리보기에서 실시간 확인 가능)",
    "Geometría del cursor en la terminal (vista previa arriba)",
    "Géométrie du curseur du terminal (aperçu en direct ci-dessus)",
    "Geometrie des Terminal-Cursors (Live-Vorschau oben)",
]);
pub(crate) const BLOCK: Label = Label([
    "方塊 (Block █)",
    "方块 (Block █)",
    "Block █",
    "ブロック (Block █)",
    "블록 (Block █)",
    "Bloque █",
    "Bloc █",
    "Block █",
]);
pub(crate) const BEAM: Label = Label([
    "直條 (Beam ❘)",
    "竖线 (Beam ❘)",
    "Beam ❘",
    "縦線 (Beam ❘)",
    "세로선 (Beam ❘)",
    "Barra ❘",
    "Barre ❘",
    "Strich ❘",
]);
pub(crate) const UNDERLINE: Label = Label([
    "底線 (Underline _)",
    "下划线 (Underline _)",
    "Underline _",
    "下線 (Underline _)",
    "밑줄 (Underline _)",
    "Subrayado _",
    "Souligné _",
    "Unterstrich _",
]);
pub(crate) const CURSOR_BLINK: Label = Label([
    "游標閃爍 (Blinking)",
    "光标闪烁 (Blinking)",
    "Cursor Blink",
    "カーソル点滅 (Blinking)",
    "커서 깜빡임 (Blinking)",
    "Parpadeo del cursor",
    "Clignotement du curseur",
    "Cursor-Blinken",
]);
pub(crate) const BLINK_HINT: Label = Label([
    "開啟游標平滑呼吸動畫",
    "开启光标平滑呼吸动画",
    "Enable smooth cursor blink animation",
    "カーソルの滑らかな点滅アニメーションを有効化",
    "부드러운 커서 깜빡임 애니메이션 활성화",
    "Activar animación suave de parpadeo del cursor",
    "Activer l’animation fluide de clignotement du curseur",
    "Sanfte Blink-Animation des Cursors aktivieren",
]);
pub(crate) const BLINK_INTERVAL: Label = Label([
    "閃爍週期 (Interval)",
    "闪烁周期 (Interval)",
    "Blink Interval",
    "点滅間隔 (Interval)",
    "깜빡임 주기 (Interval)",
    "Intervalo de parpadeo",
    "Intervalle de clignotement",
    "Blink-Intervall",
]);
pub(crate) const BLINK_INTERVAL_HINT: Label = Label([
    "游標閃爍頻率毫秒",
    "光标闪烁频率毫秒",
    "Cursor blink interval in milliseconds",
    "カーソル点滅周期（ミリ秒）",
    "커서 깜빡임 주기 (밀리초)",
    "Intervalo de parpadeo del cursor en milisegundos",
    "Intervalle de clignotement du curseur en millisecondes",
    "Blink-Intervall des Cursors in Millisekunden",
]);
pub(crate) const SHORTCUT_SEARCH: Label = Label([
    "🔍 搜尋快捷鍵或功能名稱 (例如：分割、搜尋、AI、偏好設定)...",
    "🔍 搜索快捷键或功能名称 (例如：分屏、搜索、AI、偏好设置)...",
    "🔍 Search shortcuts or actions (e.g. split, find, AI, preferences)...",
    "🔍 ショートカットや機能名を検索（例: 分割、検索、AI、設定）...",
    "🔍 단축키 또는 기능 검색 (예: 분할, 찾기, AI, 설정)...",
    "🔍 Buscar atajos o acciones (ej.: dividir, buscar, IA, ajustes)...",
    "🔍 Rechercher des raccourcis ou actions (ex. : scinder, rechercher, IA)...",
    "🔍 Kurzbefehle oder Aktionen suchen (z. B. teilen, suchen, KI)...",
]);
pub(crate) const CURRENT_OS: Label = Label([
    "當前系統",
    "当前系统",
    "Current OS",
    "現在の OS",
    "현재 OS",
    "SO actual",
    "OS actuel",
    "Aktuelles OS",
]);
pub(crate) const BOTH_PLATFORMS: Label = Label([
    "雙平台對照",
    "双平台对照",
    "Both",
    "両方表示",
    "모두 표시",
    "Ambos",
    "Les deux",
    "Beide",
]);
pub(crate) const WINDOWS_TABS: Label = Label([
    "視窗與分頁管理 (Window & Tabs)",
    "窗口与标签页管理 (Window & Tabs)",
    "Window & Tabs",
    "ウインドウとタブ管理 (Window & Tabs)",
    "창 및 탭 관리 (Window & Tabs)",
    "Ventanas y pestañas",
    "Fenêtres et onglets",
    "Fenster & Tabs",
]);
pub(crate) const PREFERENCES: Label = Label([
    "開啟偏好設定視窗",
    "打开偏好设置窗口",
    "Open Preferences Window",
    "設定ウインドウを開く",
    "설정 창 열기",
    "Abrir ventana de ajustes",
    "Ouvrir la fenêtre des réglages",
    "Einstellungsfenster öffnen",
]);
pub(crate) const PREFERENCES_HINT: Label = Label([
    "亦可點擊分頁列右上角 ⚙ 按鈕或終端機右鍵選單開啟",
    "也可点击标签栏右上角 ⚙ 按钮或终端右键菜单打开",
    "Also accessible via the top-right ⚙ button or context menu",
    "右上の ⚙ ボタンや右クリックメニューからも開けます",
    "오른쪽 상단 ⚙ 버튼이나 우클릭 메뉴에서도 열 수 있습니다",
    "También accesible desde el botón ⚙ superior derecho o el menú contextual",
    "Également accessible via le bouton ⚙ en haut à droite ou le menu contextuel",
    "Auch über die Schaltfläche ⚙ oben rechts oder das Kontextmenü erreichbar",
]);
pub(crate) const NEW_WINDOW: Label = Label([
    "新增終端機視窗 (New Window)",
    "新建终端窗口 (New Window)",
    "New Terminal Window",
    "新規ターミナルウインドウ",
    "새 터미널 창",
    "Nueva ventana de terminal",
    "Nouvelle fenêtre de terminal",
    "Neues Terminalfenster",
]);
pub(crate) const NEW_TAB: Label = Label([
    "新增分頁 (New Tab)",
    "新建标签页 (New Tab)",
    "New Tab",
    "新規タブ (New Tab)",
    "새 탭 (New Tab)",
    "Nueva pestaña",
    "Nouvel onglet",
    "Neuer Tab",
]);
pub(crate) const NEW_TAB_HINT: Label = Label([
    "亦可點擊分頁列 ＋ 按鈕",
    "也可点击标签栏 ＋ 按钮",
    "Also accessible via the tab bar ＋ button",
    "タブバーの ＋ ボタンからも作成できます",
    "탭 막대의 ＋ 버튼으로도 추가할 수 있습니다",
    "También accesible mediante el botón ＋ de la barra de pestañas",
    "Également accessible via le bouton ＋ de la barre d’onglets",
    "Auch über die Schaltfläche ＋ in der Tab-Leiste erreichbar",
]);
pub(crate) const CLOSE_ACTIVE: Label = Label([
    "關閉當前窗格或分頁",
    "关闭当前窗格或标签页",
    "Close Active Pane or Tab",
    "現在のペインまたはタブを閉じる",
    "현재 패널 또는 탭 닫기",
    "Cerrar panel o pestaña activa",
    "Fermer le volet ou l’onglet actif",
    "Aktiven Bereich oder Tab schließen",
]);
pub(crate) const CYCLE_TABS: Label = Label([
    "切換至下一個 / 上一個分頁",
    "切换至下一个 / 上一个标签页",
    "Next / Previous Tab",
    "次のタブ / 前のタブへ切り替え",
    "다음 / 이전 탭으로 전환",
    "Pestaña siguiente / anterior",
    "Onglet suivant / précédent",
    "Nächster / vorheriger Tab",
]);
pub(crate) const SELECT_TAB: Label = Label([
    "快速切換指定第 1~9 分頁",
    "快速切换指定第 1~9 标签页",
    "Switch to Tab 1~9",
    "指定のタブ 1〜9 へ直接切り替え",
    "지정한 1~9번 탭으로 바로 전환",
    "Cambiar a la pestaña 1~9",
    "Basculer vers l’onglet 1~9",
    "Zu Tab 1~9 wechseln",
]);
pub(crate) const SPLIT_NAVIGATION: Label = Label([
    "分割窗格與導覽 (Split Panes & Navigation)",
    "分屏窗格与导航 (Split Panes & Navigation)",
    "Split Panes & Navigation",
    "ペイン分割とナビゲーション (Split Panes & Navigation)",
    "패널 분할 및 탐색 (Split Panes & Navigation)",
    "División de paneles y navegación",
    "Division des volets et navigation",
    "Geteilte Bereiche & Navigation",
]);
pub(crate) const SPLIT_VERTICAL: Label = Label([
    "左右垂直切分窗格 (Split Vertical)",
    "左右垂直分屏 (Split Vertical)",
    "Split Pane Vertically",
    "左右にペインを分割 (Split Vertical)",
    "좌우로 패널 분할 (Split Vertical)",
    "Dividir panel verticalmente",
    "Scinder le volet verticalement",
    "Bereich vertikal teilen",
]);
pub(crate) const SPLIT_HORIZONTAL: Label = Label([
    "上下水平切分窗格 (Split Horizontal)",
    "上下水平分屏 (Split Horizontal)",
    "Split Pane Horizontally",
    "上下にペインを分割 (Split Horizontal)",
    "상하로 패널 분할 (Split Horizontal)",
    "Dividir panel horizontalmente",
    "Scinder le volet horizontalement",
    "Bereich horizontal teilen",
]);
pub(crate) const FOCUS_PANE: Label = Label([
    "切換焦點至相鄰窗格",
    "切换焦点至相邻窗格",
    "Focus Next / Previous Pane",
    "前後のペインへフォーカス移動",
    "인접한 패널로 포커스 전환",
    "Enfocar panel siguiente / anterior",
    "Sélectionner le volet suivant / précédent",
    "Nächsten / vorherigen Bereich fokussieren",
]);
pub(crate) const FOCUS_PANE_HINT: Label = Label([
    "Linux/Win 使用 Alt+[ 與 Alt+]，避免攔截終端機 Esc (Ctrl+[)",
    "Linux/Win 使用 Alt+[ 与 Alt+]，避免拦截终端 Esc (Ctrl+[)",
    "Linux/Win uses Alt+[ and Alt+] to avoid intercepting Esc (Ctrl+[)",
    "Linux/Win では Esc (Ctrl+[) との競合を避けるため Alt+[ と Alt+] を使用します",
    "Linux/Win에서는 Esc(Ctrl+[) 가로채기를 피하기 위해 Alt+[ 및 Alt+]를 사용합니다",
    "Linux/Win usa Alt+[ y Alt+] para no interceptar Esc (Ctrl+[)",
    "Linux/Win utilise Alt+[ et Alt+] pour éviter d’intercepter Échap (Ctrl+[)",
    "Linux/Win nutzt Alt+[ und Alt+], um Esc (Ctrl+[) nicht abzufangen",
]);
pub(crate) const TOGGLE_ZOOM: Label = Label([
    "最大化 / 還原當前分割窗格 (Zoom Pane)",
    "最大化 / 还原当前分屏窗格 (Zoom Pane)",
    "Zoom / Restore Active Pane",
    "現在のペインを最大化 / 復元 (Zoom Pane)",
    "현재 분할 패널 최대화 / 복원 (Zoom Pane)",
    "Ampliar / restaurar panel activo",
    "Agrandir / restaurer le volet actif",
    "Aktiven Bereich maximieren / wiederherstellen",
]);
pub(crate) const RESIZE_PANE: Label = Label([
    "微調分割窗格邊界比例",
    "微调分屏窗格边界比例",
    "Resize Split Pane Ratio",
    "分割ペインの境界比率を調整",
    "분할 패널 경계 비율 미세 조정",
    "Ajustar proporción de paneles divididos",
    "Redimensionner les volets scindés",
    "Größenverhältnis geteilter Bereiche anpassen",
]);
pub(crate) const ARROW_KEYS: Label = Label([
    "方向鍵",
    "方向键",
    "Arrow Keys",
    "矢印キー",
    "방향키",
    "Flechas",
    "Flèches",
    "Pfeiltasten",
]);
pub(crate) const EDIT_SEARCH_AI: Label = Label([
    "編輯、搜尋與 AI 助手 (Edit, Search & AI)",
    "编辑、搜索与 AI 助手 (Edit, Search & AI)",
    "Edit, Search & AI Assistant",
    "編集・検索・AI アシスタント (Edit, Search & AI)",
    "편집, 검색 및 AI 어시스턴트 (Edit, Search & AI)",
    "Edición, búsqueda y asistente IA",
    "Édition, recherche et assistant IA",
    "Bearbeiten, Suchen & KI-Assistent",
]);
pub(crate) const COPY_SELECTION: Label = Label([
    "複製選取文字 (Copy)",
    "复制选中文字 (Copy)",
    "Copy Selection",
    "選択テキストをコピー (Copy)",
    "선택한 텍스트 복사 (Copy)",
    "Copiar selección",
    "Copier la sélection",
    "Auswahl kopieren",
]);
pub(crate) const PASTE_ACTION: Label = Label([
    "貼上剪貼簿文字 (Paste)",
    "粘贴剪贴板文字 (Paste)",
    "Paste Clipboard",
    "クリップボードを貼り付け",
    "클립보드 붙여넣기",
    "Pegar portapapeles",
    "Coller le presse-papiers",
    "Zwischenablage einfügen",
]);
pub(crate) const FIND_TERMINAL: Label = Label([
    "開啟畫面文字搜尋列 (Find)",
    "打开画面文字搜索栏 (Find)",
    "Find in Terminal",
    "ターミナル内テキスト検索 (Find)",
    "터미널 내 텍스트 찾기 (Find)",
    "Buscar en la terminal",
    "Rechercher dans le terminal",
    "Im Terminal suchen",
]);
pub(crate) const TOGGLE_SIDEBAR: Label = Label([
    "切換 AI Agents 側邊欄",
    "切换 AI Agents 侧边栏",
    "Toggle AI Agents Sidebar",
    "AI エージェントサイドバーを切り替え",
    "AI 에이전트 사이드바 토글",
    "Mostrar/ocultar barra lateral de agentes IA",
    "Afficher/masquer la barre latérale des agents IA",
    "KI-Agenten-Seitenleiste ein-/ausblenden",
]);
pub(crate) const TOGGLE_SIDEBAR_HINT: Label = Label([
    "亦可點擊右上角 AI 膠囊按鈕",
    "也可点击右上角 AI 胶囊按钮",
    "Also accessible via the top-right AI badge",
    "右上の AI バッジボタンからも切り替えられます",
    "오른쪽 상단 AI 배지 버튼으로도 토글할 수 있습니다",
    "También accesible desde el botón AI superior derecho",
    "Également accessible via le badge AI en haut à droite",
    "Auch über das AI-Badge oben rechts erreichbar",
]);
pub(crate) const CLEAR_SCREEN: Label = Label([
    "清除畫面與捲動緩衝區 (Clear Scrollback)",
    "清除屏幕与滚动缓冲区 (Clear Scrollback)",
    "Clear Screen & Scrollback",
    "画面とスクロールバックを消去 (Clear Scrollback)",
    "화면 및 스크롤백 지우기 (Clear Scrollback)",
    "Limpiar pantalla e historial",
    "Effacer l’écran et l’historique",
    "Bildschirm & Verlauf löschen",
]);
pub(crate) const QUICK_PASTE: Label = Label([
    "開啟終端機右鍵選單 / 快速貼上",
    "打开终端右键菜单 / 快速粘贴",
    "Context Menu / Quick Paste",
    "右クリックメニュー / クイック貼り付け",
    "우클릭 컨텍스트 메뉴 / 빠른 붙여넣기",
    "Menú contextual / Pegado rápido",
    "Menu contextuel / Collage rapide",
    "Kontextmenü / Schnelles Einfügen",
]);
pub(crate) const QUICK_PASTE_HINT: Label = Label([
    "可在「終端與 Shell」分頁自訂預設右鍵行為",
    "可在「终端与 Shell」标签页自定义默认右键行为",
    "Default right-click behavior is configurable under Terminal & Shell",
    "デフォルトの右クリック動作は「ターミナルとシェル」タブで変更できます",
    "기본 우클릭 동작은 '터미널 및 셸' 탭에서 설정할 수 있습니다",
    "El comportamiento predeterminado del clic derecho se configura en Terminal y Shell",
    "Le comportement par défaut du clic droit est configurable sous Terminal et Shell",
    "Das Standardverhalten für Rechtsklick ist unter Terminal & Shell einstellbar",
]);
pub(crate) const RIGHT_CLICK: Label = Label([
    "滑鼠右鍵",
    "鼠标右键",
    "Right-Click",
    "右クリック",
    "우클릭",
    "Clic derecho",
    "Clic droit",
    "Rechtsklick",
]);
pub(crate) const SHIFT_RIGHT_CLICK: Label = Label([
    "Shift+右鍵",
    "Shift+右键",
    "Shift+Right-Click",
    "Shift+右クリック",
    "Shift+우클릭",
    "Shift+Clic derecho",
    "Maj+Clic droit",
    "Umschalt+Rechtsklick",
]);
pub(crate) const ZOOM_SCROLL_SIGNALS: Label = Label([
    "字型縮放與捲動控制 (Zoom, Scroll & Signals)",
    "字体缩放与滚动控制 (Zoom, Scroll & Signals)",
    "Zoom, Scroll & Signals",
    "フォント拡大縮小・スクロール・シグナル",
    "글꼴 확대/축소, 스크롤 및 시그널",
    "Zoom, desplazamiento y señales",
    "Zoom, défilement et signaux",
    "Zoom, Scrollen & Signale",
]);
pub(crate) const ZOOM_IN: Label = Label([
    "字型放大 (Zoom In)",
    "字体放大 (Zoom In)",
    "Zoom In",
    "文字を拡大 (Zoom In)",
    "글꼴 확대 (Zoom In)",
    "Ampliar fuente",
    "Agrandir la police",
    "Schrift vergrößern",
]);
pub(crate) const ZOOM_OUT: Label = Label([
    "字型縮小 (Zoom Out)",
    "字体缩小 (Zoom Out)",
    "Zoom Out",
    "文字を縮小 (Zoom Out)",
    "글꼴 축소 (Zoom Out)",
    "Reducir fuente",
    "Réduire la police",
    "Schrift verkleinern",
]);
pub(crate) const RESET_ZOOM: Label = Label([
    "重設預設字型大小 (Reset Zoom)",
    "重置默认字体大小 (Reset Zoom)",
    "Reset Font Size",
    "標準文字サイズに戻す (Reset Zoom)",
    "기본 글꼴 크기로 재설정 (Reset Zoom)",
    "Restablecer tamaño de fuente",
    "Réinitialiser la taille de police",
    "Schriftgröße zurücksetzen",
]);
pub(crate) const SCROLL_PAGES: Label = Label([
    "向上 / 向下翻頁捲動歷史",
    "向上 / 向下翻页滚动历史",
    "Scroll Page Up / Page Down",
    "履歴を 1 ページ上 / 下へスクロール",
    "기록 페이지 위로 / 아래로 스크롤",
    "Desplazar página arriba / abajo",
    "Défiler d’une page vers le haut / bas",
    "Seite nach oben / unten scrollen",
]);
pub(crate) const INTERRUPT: Label = Label([
    "中斷目前執行行程 (SIGINT)",
    "中断当前运行进程 (SIGINT)",
    "Send Interrupt Signal (SIGINT)",
    "実行中プロセスを中断 (SIGINT)",
    "현재 실행 중인 프로세스 중단 (SIGINT)",
    "Enviar señal de interrupción (SIGINT)",
    "Envoyer le signal d’interruption (SIGINT)",
    "Unterbrechungssignal senden (SIGINT)",
]);
pub(crate) const EOF: Label = Label([
    "傳送 EOF / 登出 Shell",
    "发送 EOF / 退出 Shell",
    "Send EOF / Logout Shell",
    "EOF を送信 / シェルをログアウト",
    "EOF 전송 / 셸 로그아웃",
    "Enviar EOF / Cerrar sesión del shell",
    "Envoyer EOF / Déconnecter le shell",
    "EOF senden / Shell abmelden",
]);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matching_english_labels_keep_distinct_meanings() {
        assert_eq!(
            BORDERLESS.for_locale(Locale::En),
            NO_META.for_locale(Locale::En)
        );
        assert_eq!(BORDERLESS.for_locale(Locale::ZhTw), "無邊框");
        assert_eq!(NO_META.for_locale(Locale::ZhTw), "關閉");
        assert_eq!(BOTH_META.for_locale(Locale::Ja), "両方とも Meta");
        assert_eq!(BOTH_PLATFORMS.for_locale(Locale::Ja), "両方表示");
    }
}
