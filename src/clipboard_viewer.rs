use std::{fmt::Write as _, slice};

use anyhow::{Context as _, Result};
use gpui::{
    App, Bounds, ClickEvent, Context, Entity, IntoElement, Render, SharedString, TitlebarOptions,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use gpui_component::{
    Root,
    input::{Input, InputState, Position},
};
use windows::Win32::{
    Foundation::{HANDLE, HGLOBAL},
    System::{
        DataExchange::{
            CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData,
            GetClipboardFormatNameW, OpenClipboard, SetClipboardData,
        },
        Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock},
    },
};

use crate::config::MAX_CHATBOX_CHARS;

const CF_UNICODETEXT_ID: u32 = 13;
const TEXT_FORMAT_LIMIT: usize = 1024 * 1024;
const HEX_DUMP_LIMIT: usize = 16 * 1024;

pub(crate) fn open(cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(980.0), px(720.0)), cx);
    let _ = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(SharedString::from("Clipboard Raw Data Viewer")),
                ..Default::default()
            }),
            window_min_size: Some(size(px(640.0), px(420.0))),
            ..Default::default()
        },
        |window, cx| {
            let viewer = cx.new(|cx| ClipboardViewer::new(window, cx));
            cx.new(|cx| Root::new(viewer, window, cx))
        },
    );
}

struct ClipboardViewer {
    editor: Entity<InputState>,
    report: Entity<InputState>,
    status: SharedString,
}

impl ClipboardViewer {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            InputState::new(window, cx)
                .code_editor("text")
                .line_number(false)
                .soft_wrap(true)
        });
        let report = cx.new(|cx| {
            InputState::new(window, cx)
                .code_editor("text")
                .line_number(false)
                .soft_wrap(false)
        });
        set_editor_from_clipboard(&editor, window, cx);
        set_report(&report, window, cx);
        Self {
            editor,
            report,
            status: "エスケープ表記を編集できます".into(),
        }
    }

    fn refresh(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        set_editor_from_clipboard(&self.editor, window, cx);
        set_report(&self.report, window, cx);
        self.status = "クリップボードから再読み込みしました".into();
        cx.notify();
    }

    fn write_clipboard(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let escaped = self.editor.read(cx).value().to_string();
        match parse_escaped_text(&escaped)
            .and_then(|text| write_unicode_clipboard(&text).map(|_| text))
        {
            Ok(text) => {
                self.status = format!(
                    "CF_UNICODETEXTへ書き込みました（{} Unicodeスカラー）",
                    text.chars().count()
                )
                .into();
                set_report(&self.report, window, cx);
            }
            Err(error) => {
                self.status = format!("書き込みエラー: {error:#}").into();
            }
        }
        cx.notify();
    }
}

impl Render for ClipboardViewer {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap_3()
            .p_4()
            .bg(rgb(0x111827))
            .text_color(rgb(0xe5e7eb))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_lg().child("クリップボード生データ"))
                            .child(
                                div().text_xs().text_color(rgb(0x9ca3af)).child(
                                    "CF_UNICODETEXT・Unicodeコードポイント・CF_HTML・16進数",
                                ),
                            ),
                    )
                    .child(
                        button("refresh-clipboard", "再読み込み", rgb(0x374151))
                            .on_click(cx.listener(Self::refresh)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_end()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(div().text_sm().child("CF_UNICODETEXTを編集"))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0x9ca3af))
                                            .child(
                                                r"制御文字: \r  \n  \t  \0  \\  \u{200D}  ・ 書き込み時は他の形式を削除",
                                            ),
                                    ),
                            )
                            .child(
                                button(
                                    "write-clipboard",
                                    "クリップボードへ書き込み",
                                    rgb(0x2563eb),
                                )
                                .on_click(cx.listener(Self::write_clipboard)),
                            ),
                    )
                    .child(
                        div()
                            .h(px(132.0))
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(0x4b5563))
                            .overflow_hidden()
                            .child(
                                Input::new(&self.editor)
                                    .appearance(false)
                                    .bordered(false)
                                    .focus_bordered(false)
                                    .size_full(),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(0x93c5fd))
                            .child(self.status.clone()),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(0x374151))
                    .overflow_hidden()
                    .child(
                        Input::new(&self.report)
                            .appearance(false)
                            .bordered(false)
                            .focus_bordered(false)
                            .size_full(),
                    ),
            )
    }
}

fn button(id: &'static str, label: &'static str, color: gpui::Rgba) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px_3()
        .py_1()
        .rounded_md()
        .bg(color)
        .hover(|this| this.opacity(0.85))
        .cursor_pointer()
        .child(label)
}

fn set_report<C>(report: &Entity<InputState>, window: &mut Window, cx: &mut C)
where
    C: gpui::AppContext,
{
    let value =
        build_report().unwrap_or_else(|error| format!("クリップボード読取エラー\n\n{error:#}"));
    report.update(cx, |state, cx| {
        state.set_value(value, window, cx);
        state.set_cursor_position(Position::new(0, 0), window, cx);
    });
}

fn set_editor_from_clipboard<C>(editor: &Entity<InputState>, window: &mut Window, cx: &mut C)
where
    C: gpui::AppContext,
{
    let value = read_unicode_clipboard()
        .map(|text| escape_for_editor(&text))
        .unwrap_or_default();
    editor.update(cx, |state, cx| {
        state.set_value(value, window, cx);
        state.set_cursor_position(Position::new(0, 0), window, cx);
    });
}

fn read_unicode_clipboard() -> Result<String> {
    let _clipboard = ClipboardGuard::open()?;
    let format = read_format(
        CF_UNICODETEXT_ID,
        "CF_UNICODETEXT".to_string(),
        TEXT_FORMAT_LIMIT,
    );
    if let Some(error) = format.error {
        anyhow::bail!(error);
    }

    let units = format
        .bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect::<Vec<_>>();
    Ok(String::from_utf16_lossy(&units))
}

fn escape_for_editor(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '\\' => escaped.push_str(r"\\"),
            '\r' => escaped.push_str(r"\r"),
            '\n' => escaped.push_str(r"\n"),
            '\t' => escaped.push_str(r"\t"),
            '\0' => escaped.push_str(r"\0"),
            character if character.is_control() => {
                let _ = write!(escaped, "\\u{{{:X}}}", character as u32);
            }
            character => escaped.push(character),
        }
    }
    escaped
}

fn parse_escaped_text(source: &str) -> Result<String> {
    let mut output = String::with_capacity(source.len());
    let mut characters = source.char_indices().peekable();

    while let Some((index, character)) = characters.next() {
        if character != '\\' {
            output.push(character);
            continue;
        }

        let Some((_, escape)) = characters.next() else {
            anyhow::bail!("末尾のバックスラッシュが不完全です（位置 {index}）");
        };
        match escape {
            '\\' => output.push('\\'),
            'r' => output.push('\r'),
            'n' => output.push('\n'),
            't' => output.push('\t'),
            '0' => output.push('\0'),
            'u' => {
                match characters.next() {
                    Some((_, '{')) => {}
                    _ => anyhow::bail!(
                        r"Unicodeエスケープは \u{{XXXX}} の形式にしてください（位置 {index}）"
                    ),
                }

                let mut hexadecimal = String::new();
                let mut closed = false;
                for (_, next) in characters.by_ref() {
                    if next == '}' {
                        closed = true;
                        break;
                    }
                    if !next.is_ascii_hexdigit() || hexadecimal.len() >= 6 {
                        anyhow::bail!(r"不正なUnicodeエスケープです（位置 {index}）");
                    }
                    hexadecimal.push(next);
                }
                if !closed || hexadecimal.is_empty() {
                    anyhow::bail!(r"閉じられていないUnicodeエスケープです（位置 {index}）");
                }

                let value = u32::from_str_radix(&hexadecimal, 16)?;
                let character = char::from_u32(value)
                    .with_context(|| format!("U+{value:04X} はUnicodeスカラー値ではありません"))?;
                output.push(character);
            }
            _ => anyhow::bail!(r"未対応のエスケープ \{escape} です（位置 {index}）"),
        }
    }

    Ok(output)
}

fn write_unicode_clipboard(text: &str) -> Result<()> {
    let mut units = text.encode_utf16().collect::<Vec<_>>();
    units.push(0);
    let byte_size = units
        .len()
        .checked_mul(size_of::<u16>())
        .context("クリップボードデータが大きすぎます")?;
    if byte_size > TEXT_FORMAT_LIMIT {
        anyhow::bail!(
            "編集内容が上限の {} bytes を超えています",
            TEXT_FORMAT_LIMIT
        );
    }

    let _clipboard = ClipboardGuard::open()?;
    let memory = unsafe { GlobalAlloc(GMEM_MOVEABLE, byte_size) }
        .context("クリップボード用メモリを確保できませんでした")?;
    let pointer = unsafe { GlobalLock(memory) };
    if pointer.is_null() {
        unsafe { free_global(memory) };
        anyhow::bail!("クリップボード用メモリをロックできませんでした");
    }

    unsafe {
        std::ptr::copy_nonoverlapping(units.as_ptr().cast::<u8>(), pointer.cast::<u8>(), byte_size);
        let _ = GlobalUnlock(memory);
    }

    if let Err(error) = unsafe { EmptyClipboard() } {
        unsafe { free_global(memory) };
        return Err(error).context("クリップボードを空にできませんでした");
    }
    if let Err(error) = unsafe { SetClipboardData(CF_UNICODETEXT_ID, Some(HANDLE(memory.0))) } {
        unsafe { free_global(memory) };
        return Err(error).context("CF_UNICODETEXTを書き込めませんでした");
    }

    // SetClipboardData成功後、HGLOBALの所有権はWindowsへ移る。
    Ok(())
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GlobalFree(memory: HGLOBAL) -> HGLOBAL;
}

unsafe fn free_global(memory: HGLOBAL) {
    let _ = unsafe { GlobalFree(memory) };
}

struct ClipboardGuard;

impl ClipboardGuard {
    fn open() -> Result<Self> {
        unsafe { OpenClipboard(None) }.context("OpenClipboard に失敗しました")?;
        Ok(Self)
    }
}

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

struct FormatDump {
    id: u32,
    name: String,
    total_size: usize,
    bytes: Vec<u8>,
    truncated: bool,
    skipped: bool,
    error: Option<String>,
}

fn build_report() -> Result<String> {
    let _clipboard = ClipboardGuard::open()?;
    let formats = read_formats();
    let mut report = String::new();

    writeln!(report, "Windows clipboard formats: {}", formats.len())?;
    writeln!(
        report,
        "送信される文字列の確認先: CF_UNICODETEXT (format 13)"
    )?;
    writeln!(report)?;

    for format in &formats {
        if format.skipped {
            writeln!(
                report,
                "- {:5}  {:<28}  形式のみ列挙（非HGLOBALの可能性）",
                format.id, format.name
            )?;
        } else if let Some(error) = &format.error {
            writeln!(report, "- {:5}  {:<28}  {error}", format.id, format.name)?;
        } else {
            writeln!(
                report,
                "- {:5}  {:<28}  {} bytes{}",
                format.id,
                format.name,
                format.total_size,
                if format.truncated {
                    " (読取省略あり)"
                } else {
                    ""
                }
            )?;
        }
    }

    if let Some(unicode) = formats.iter().find(|format| format.id == CF_UNICODETEXT_ID) {
        append_unicode_report(&mut report, unicode)?;
    } else {
        writeln!(report, "\n=== CF_UNICODETEXT ===\n存在しません")?;
    }

    if let Some(html) = formats
        .iter()
        .find(|format| format.name.eq_ignore_ascii_case("HTML Format"))
    {
        append_html_report(&mut report, html)?;
    } else {
        writeln!(report, "\n=== CF_HTML / HTML Format ===\n存在しません")?;
    }

    Ok(report)
}

fn read_formats() -> Vec<FormatDump> {
    let mut formats = Vec::new();
    let mut current = 0;

    loop {
        current = unsafe { EnumClipboardFormats(current) };
        if current == 0 {
            break;
        }

        let name = clipboard_format_name(current);
        if current == CF_UNICODETEXT_ID || name.eq_ignore_ascii_case("HTML Format") {
            formats.push(read_format(current, name, TEXT_FORMAT_LIMIT));
        } else {
            formats.push(FormatDump {
                id: current,
                name,
                total_size: 0,
                bytes: Vec::new(),
                truncated: false,
                skipped: true,
                error: None,
            });
        }
    }

    formats
}

fn read_format(id: u32, name: String, limit: usize) -> FormatDump {
    let result = (|| -> Result<(usize, Vec<u8>)> {
        let handle = unsafe { GetClipboardData(id) }.context("GetClipboardData")?;
        let memory = HGLOBAL(handle.0);
        let total_size = unsafe { GlobalSize(memory) };
        if total_size == 0 {
            anyhow::bail!("HGLOBALとして読み取れません");
        }

        let pointer = unsafe { GlobalLock(memory) };
        if pointer.is_null() {
            anyhow::bail!("GlobalLockに失敗しました");
        }

        let read_size = total_size.min(limit);
        let bytes = unsafe { slice::from_raw_parts(pointer.cast::<u8>(), read_size) }.to_vec();
        unsafe {
            let _ = GlobalUnlock(memory);
        }
        Ok((total_size, bytes))
    })();

    match result {
        Ok((total_size, bytes)) => FormatDump {
            id,
            name,
            total_size,
            truncated: bytes.len() < total_size,
            bytes,
            skipped: false,
            error: None,
        },
        Err(error) => FormatDump {
            id,
            name,
            total_size: 0,
            bytes: Vec::new(),
            truncated: false,
            skipped: false,
            error: Some(format!("{error:#}")),
        },
    }
}

fn clipboard_format_name(format: u32) -> String {
    let standard = match format {
        1 => Some("CF_TEXT"),
        2 => Some("CF_BITMAP"),
        3 => Some("CF_METAFILEPICT"),
        4 => Some("CF_SYLK"),
        5 => Some("CF_DIF"),
        6 => Some("CF_TIFF"),
        7 => Some("CF_OEMTEXT"),
        8 => Some("CF_DIB"),
        9 => Some("CF_PALETTE"),
        10 => Some("CF_PENDATA"),
        11 => Some("CF_RIFF"),
        12 => Some("CF_WAVE"),
        13 => Some("CF_UNICODETEXT"),
        14 => Some("CF_ENHMETAFILE"),
        15 => Some("CF_HDROP"),
        16 => Some("CF_LOCALE"),
        17 => Some("CF_DIBV5"),
        _ => None,
    };
    if let Some(name) = standard {
        return name.to_string();
    }

    let mut buffer = [0_u16; 256];
    let length = unsafe { GetClipboardFormatNameW(format, &mut buffer) };
    if length > 0 {
        String::from_utf16_lossy(&buffer[..length as usize])
    } else {
        format!("format-{format}")
    }
}

fn append_unicode_report(report: &mut String, format: &FormatDump) -> std::fmt::Result {
    writeln!(report, "\n=== CF_UNICODETEXT / 貼り付け元 ===")?;
    if let Some(error) = &format.error {
        return writeln!(report, "読取エラー: {error}");
    }

    let units: Vec<u16> = format
        .bytes
        .chunks_exact(2)
        .map(|pair| u16::from_le_bytes([pair[0], pair[1]]))
        .take_while(|unit| *unit != 0)
        .collect();
    let text = String::from_utf16_lossy(&units);
    let send_candidate: String = text.chars().take(MAX_CHATBOX_CHARS).collect();
    let scalar_count = text.chars().count();

    writeln!(
        report,
        "\n[空の入力欄へ貼り付けた場合のOSC送信文字列: {}/{} scalar values{}]\n---BEGIN---\n{}\n---END---",
        send_candidate.chars().count(),
        MAX_CHATBOX_CHARS,
        if scalar_count > MAX_CHATBOX_CHARS {
            " / 末尾を切り捨て"
        } else {
            ""
        },
        send_candidate
    )?;
    write!(report, "\n[OSC送信文字列のエスケープ表記]\n\"")?;
    for character in send_candidate.chars() {
        for escaped in character.escape_default() {
            write!(report, "{escaped}")?;
        }
    }
    writeln!(report, "\"")?;

    writeln!(report, "\n[OSC送信文字列のUnicode scalar values]")?;
    for (index, character) in send_candidate.chars().enumerate() {
        writeln!(
            report,
            "{index:04}  U+{:04X}  {}",
            character as u32,
            character_label(character)
        )?;
    }

    if scalar_count > MAX_CHATBOX_CHARS {
        writeln!(report, "\n[CF_UNICODETEXT全文]\n{text}")?;
    }

    writeln!(report, "\n[UTF-16 code units]")?;
    for (index, unit) in units.iter().enumerate() {
        writeln!(report, "{index:04}  0x{unit:04X}")?;
    }

    writeln!(report, "\n[CF_UNICODETEXT raw bytes]")?;
    append_hex_dump(report, &format.bytes, HEX_DUMP_LIMIT)
}

fn append_html_report(report: &mut String, format: &FormatDump) -> std::fmt::Result {
    writeln!(report, "\n=== CF_HTML / HTML Format ===")?;
    if let Some(error) = &format.error {
        return writeln!(report, "読取エラー: {error}");
    }

    let end = format
        .bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(format.bytes.len());
    writeln!(
        report,
        "\n[UTF-8 text / CF_HTML headerを含む]\n{}",
        String::from_utf8_lossy(&format.bytes[..end])
    )?;
    writeln!(report, "\n[HTML Format raw bytes]")?;
    append_hex_dump(report, &format.bytes, HEX_DUMP_LIMIT)
}

fn append_hex_dump(report: &mut String, bytes: &[u8], limit: usize) -> std::fmt::Result {
    let displayed = bytes.len().min(limit);
    for (row, chunk) in bytes[..displayed].chunks(16).enumerate() {
        write!(report, "{:08X}  ", row * 16)?;
        for index in 0..16 {
            if let Some(byte) = chunk.get(index) {
                write!(report, "{byte:02X} ")?;
            } else {
                write!(report, "   ")?;
            }
        }
        write!(report, " |")?;
        for byte in chunk {
            let character = if byte.is_ascii_graphic() || *byte == b' ' {
                char::from(*byte)
            } else {
                '.'
            };
            write!(report, "{character}")?;
        }
        writeln!(report, "|")?;
    }
    if bytes.len() > displayed {
        writeln!(report, "... {} bytes omitted ...", bytes.len() - displayed)?;
    }
    Ok(())
}

fn character_label(character: char) -> String {
    match character {
        '\r' => "\\r (CARRIAGE RETURN)".to_string(),
        '\n' => "\\n (LINE FEED)".to_string(),
        '\t' => "\\t (TAB)".to_string(),
        ' ' => "␠ (SPACE)".to_string(),
        '\u{00A0}' => "NBSP".to_string(),
        '\u{200B}' => "ZERO WIDTH SPACE".to_string(),
        '\u{200C}' => "ZERO WIDTH NON-JOINER".to_string(),
        '\u{200D}' => "ZERO WIDTH JOINER".to_string(),
        '\u{200E}' => "LEFT-TO-RIGHT MARK".to_string(),
        '\u{200F}' => "RIGHT-TO-LEFT MARK".to_string(),
        '\u{2028}' => "LINE SEPARATOR".to_string(),
        '\u{2029}' => "PARAGRAPH SEPARATOR".to_string(),
        '\u{2060}' => "WORD JOINER".to_string(),
        '\u{FEFF}' => "BOM / ZERO WIDTH NO-BREAK SPACE".to_string(),
        character if character.is_control() => format!("CONTROL U+{:04X}", character as u32),
        character => character.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_invisible_characters() {
        assert_eq!(character_label('\n'), "\\n (LINE FEED)");
        assert_eq!(character_label('\u{200D}'), "ZERO WIDTH JOINER");
    }

    #[test]
    fn hex_dump_contains_offsets_and_ascii() {
        let mut output = String::new();
        append_hex_dump(&mut output, b"Hello", 32).unwrap();
        assert!(output.contains("00000000"));
        assert!(output.contains("48 65 6C 6C 6F"));
        assert!(output.contains("|Hello|"));
    }

    #[test]
    fn escape_editor_text_round_trips_control_characters() {
        let text = "日本語\r\nnext\t\\\u{200d}";
        let escaped = escape_for_editor(text);
        assert_eq!(escaped, r"日本語\r\nnext\t\\‍");
        assert_eq!(parse_escaped_text(&escaped).unwrap(), text);
    }

    #[test]
    fn parses_explicit_unicode_and_nul_escapes() {
        assert_eq!(
            parse_escaped_text(r"A\u{200D}B\0C").unwrap(),
            "A\u{200d}B\0C"
        );
    }

    #[test]
    fn rejects_invalid_escapes() {
        assert!(parse_escaped_text(r"\q").is_err());
        assert!(parse_escaped_text(r"\u{D800}").is_err());
        assert!(parse_escaped_text("trailing\\").is_err());
    }

    #[test]
    #[ignore = "Windowsの対話セッションにあるクリップボードを使用するため"]
    fn reads_current_windows_clipboard() {
        let report = build_report().unwrap();
        assert!(report.contains("Windows clipboard formats"));
    }
}
