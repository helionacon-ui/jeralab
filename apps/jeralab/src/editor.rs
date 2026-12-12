//! The script editor: line numbers, and keywords, comments, strings and numbers in colour.

use egui::text::{LayoutJob, TextFormat};
use egui::{FontId, RichText};

use crate::files::Folder;
use crate::icons::{self, Icon};
use crate::{App, Dialog, theme};

const KEYWORDS: [&str; 24] = [
    "if",
    "elseif",
    "else",
    "end",
    "for",
    "while",
    "function",
    "return",
    "break",
    "continue",
    "switch",
    "case",
    "otherwise",
    "try",
    "catch",
    "do",
    "until",
    "endif",
    "endfor",
    "endwhile",
    "endfunction",
    "endswitch",
    "global",
    "persistent",
];

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Tone {
    Plain,
    Keyword,
    Comment,
    Text,
    Number,
    /// A line that starts with `%%`: a section header, like MATLAB's cells.
    Section,
}

/// Splits script text into runs of one tone each; the runs cover the text in order.
pub(crate) fn tones(src: &str) -> Vec<(Tone, &str)> {
    let b = src.as_bytes();
    let mut out: Vec<(Tone, &str)> = Vec::new();
    let mut i = 0;
    let mut plain_from = 0;
    // The last thing before here that is not a space: decides whether ' is a transpose.
    let mut prev: u8 = b'\n';
    while i < b.len() {
        let c = b[i];
        if c == b'%' || c == b'#' {
            let z = src[i..].find('\n').map_or(b.len(), |k| i + k);
            // `%%` as the first non-space on its line is a section header, not a plain comment.
            let line_start = src[..i].rfind('\n').map_or(0, |k| k + 1);
            let section = c == b'%' && b.get(i + 1) == Some(&b'%') && src[line_start..i].trim().is_empty();
            push(src, &mut out, if section { Tone::Section } else { Tone::Comment }, i, z, &mut plain_from);
            i = z;
            continue;
        }
        let transpose = c == b'\'' && (prev.is_ascii_alphanumeric() || matches!(prev, b')' | b']' | b'}' | b'\'' | b'.' | b'_'));
        if (c == b'\'' && !transpose) || c == b'"' {
            let mut z = i + 1;
            while z < b.len() && b[z] != b'\n' {
                if b[z] == c {
                    if b.get(z + 1) == Some(&c) {
                        z += 2;
                        continue;
                    }
                    z += 1;
                    break;
                }
                z += 1;
            }
            push(src, &mut out, Tone::Text, i, z, &mut plain_from);
            prev = b'"';
            i = z;
            continue;
        }
        if c.is_ascii_alphabetic() || c == b'_' {
            let mut z = i;
            while z < b.len() && (b[z].is_ascii_alphanumeric() || b[z] == b'_') {
                z += 1;
            }
            if KEYWORDS.contains(&&src[i..z]) && prev != b'.' {
                push(src, &mut out, Tone::Keyword, i, z, &mut plain_from);
            }
            prev = b'a';
            i = z;
            continue;
        }
        if c.is_ascii_digit() {
            let mut z = i;
            while z < b.len()
                && (b[z].is_ascii_digit() || b[z] == b'.' || ((b[z] == b'e' || b[z] == b'E') && z + 1 < b.len() && !b[z + 1].is_ascii_alphabetic()))
            {
                z += 1;
            }
            push(src, &mut out, Tone::Number, i, z, &mut plain_from);
            prev = b'0';
            i = z;
            continue;
        }
        if !c.is_ascii_whitespace() || c == b'\n' {
            prev = c;
        }
        // Step over one whole character.
        i += 1;
        while i < b.len() && !src.is_char_boundary(i) {
            i += 1;
        }
    }
    if plain_from < b.len() {
        out.push((Tone::Plain, &src[plain_from..]));
    }
    out
}

fn push<'a>(src: &'a str, out: &mut Vec<(Tone, &'a str)>, tone: Tone, a: usize, z: usize, plain_from: &mut usize) {
    if *plain_from < a {
        out.push((Tone::Plain, &src[*plain_from..a]));
    }
    out.push((tone, &src[a..z]));
    *plain_from = z;
}

pub(crate) fn job(src: &str, font: &FontId) -> LayoutJob {
    let pal = theme::palette(false);
    let mut job = LayoutJob::default();
    job.wrap.max_width = f32::INFINITY;
    for (tone, text) in tones(src) {
        let color = match tone {
            Tone::Plain => pal.text,
            Tone::Keyword => pal.keyword,
            Tone::Comment => pal.comment,
            Tone::Text => pal.string,
            Tone::Number => pal.number,
            Tone::Section => pal.accent,
        };
        let mut fmt = TextFormat { font_id: font.clone(), color, ..Default::default() };
        if tone == Tone::Section {
            // A section header stands out: a band and an underline, like MATLAB's cell divider.
            fmt.background = pal.header;
            fmt.underline = egui::Stroke::new(1.0, pal.accent);
        }
        job.append(text, 0.0, fmt);
    }
    job
}

impl App {
    pub(crate) fn editor_ui(&mut self, ui: &mut egui::Ui) {
        let pal = theme::palette(false);
        egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(6, 4)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.set_width(ui.available_width());
                if icons::wide(ui, Icon::Run, "Ejecutar", false).on_hover_text("F5").clicked() {
                    self.run_editor();
                    self.page = crate::Page::Commands;
                }
                if icons::wide(ui, Icon::Run, "Ejecutar sección", false)
                    .on_hover_text("Ejecuta solo la sección (entre líneas %%) donde está el cursor · Ctrl+Intro")
                    .clicked()
                {
                    self.run_section();
                    self.page = crate::Page::Commands;
                }
                if icons::wide(ui, Icon::NewScript, "Nuevo", false).on_hover_text("Abre otra pestaña").clicked() {
                    self.new_tab();
                }
                if icons::wide(ui, Icon::Open, "Abrir", false).clicked() {
                    if self.platform.can_pick_file() {
                        self.platform.pick_file();
                    } else {
                        self.dialog = Some(Dialog::Open(Folder::Scripts));
                    }
                }
                if icons::wide(ui, Icon::Save, "Guardar", false).clicked() {
                    if self.platform.can_pick_file() {
                        self.download_script();
                    } else {
                        let n = self.script_name.clone();
                        self.save_script(&n);
                    }
                }
                if !self.platform.can_pick_file() && icons::wide(ui, Icon::Save, "Guardar como", false).clicked() {
                    self.dialog = Some(Dialog::SaveAs { folder: Folder::Scripts, name: self.script_name.clone() });
                }
                if icons::wide(ui, Icon::Console, "% Comentar", false)
                    .on_hover_text("Comenta o descomenta las líneas seleccionadas (Ctrl+R / Ctrl+T)")
                    .clicked()
                {
                    self.comment_selection(Comment::Toggle);
                }
            });
        });
        // One tab per open script, plus «+» for a new one.
        enum TabAction {
            Switch(usize),
            Close(usize),
            New,
        }
        let mut action: Option<TabAction> = None;
        let n = self.tabs.len();
        egui::Frame::new().fill(pal.header).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for i in 0..n {
                    let on = i == self.current;
                    let name = if on { self.script_name.clone() } else { self.tabs[i].name.clone() };
                    let fill = if on { pal.accent } else { crate::theme::palette(false).panel };
                    let fg = if on { egui::Color32::WHITE } else { pal.text };
                    if ui.add(egui::Button::new(RichText::new(format!("{name}.m")).color(fg)).fill(fill)).clicked() {
                        action = Some(TabAction::Switch(i));
                    }
                    if ui.add(egui::Button::new(RichText::new("×").color(fg)).fill(fill)).on_hover_text("Cerrar esta pestaña").clicked() {
                        action = Some(TabAction::Close(i));
                    }
                    ui.add_space(6.0);
                }
                if ui.button(RichText::new("+").strong()).on_hover_text("Nueva pestaña").clicked() {
                    action = Some(TabAction::New);
                }
            });
        });
        match action {
            Some(TabAction::Switch(i)) => self.switch_tab(i),
            Some(TabAction::Close(i)) => self.close_tab(i),
            Some(TabAction::New) => self.new_tab(),
            None => {}
        }
        // Autocomplete: names that match the word at the cursor; tap one to finish it.
        if self.typing == crate::Typing::Editor {
            let (start, cursor, word) = self.script_word_at_cursor();
            if !word.is_empty() {
                let sugg = self.completions(&word);
                if !sugg.is_empty() {
                    egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(6, 3)).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for name in &sugg {
                                if ui
                                    .add(
                                        egui::Button::new(RichText::new(name).monospace().color(pal.accent)).fill(crate::theme::palette(false).panel),
                                    )
                                    .clicked()
                                {
                                    let mut chars: Vec<char> = self.script.chars().collect();
                                    chars.splice(start..cursor, name.chars());
                                    self.script = chars.into_iter().collect();
                                }
                            }
                        });
                    });
                }
            }
        }
        // Keyboard, like MATLAB: Ctrl+R comments, Ctrl+T uncomments, Ctrl+Intro runs the section.
        if self.typing == crate::Typing::Editor {
            let (r, t, section) = ui.input(|i| {
                (
                    i.modifiers.command && i.key_pressed(egui::Key::R),
                    i.modifiers.command && i.key_pressed(egui::Key::T),
                    i.modifiers.command && i.key_pressed(egui::Key::Enter),
                )
            });
            if section {
                self.run_section();
                self.page = crate::Page::Commands;
            } else if r {
                self.comment_selection(Comment::On);
            } else if t {
                self.comment_selection(Comment::Off);
            }
        }
        let font = egui::TextStyle::Monospace.resolve(ui.style());
        egui::ScrollArea::both().id_salt("editor").auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;
                let lines = self.script.split('\n').count().max(1);
                let numbers: String = (1..=lines).map(|n| format!("{n:>3} \n")).collect();
                egui::Frame::new().fill(pal.chrome).inner_margin(egui::Margin::symmetric(4, 0)).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(RichText::new(numbers.trim_end_matches('\n')).font(font.clone()).color(pal.text_dim))
                            .selectable(false)
                            .wrap_mode(egui::TextWrapMode::Extend),
                    );
                });
                let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| ui.fonts_mut(|f| f.layout_job(job(text.as_str(), &font)));
                let out = egui::TextEdit::multiline(&mut self.script)
                    .id(egui::Id::unique("script"))
                    .frame(egui::Frame::NONE)
                    .code_editor()
                    .margin(egui::Margin::symmetric(6, 2))
                    .desired_width(f32::INFINITY)
                    .desired_rows(lines.max(12))
                    .layouter(&mut layouter)
                    .show(ui);
                if out.response.has_focus() {
                    self.typing = crate::Typing::Editor;
                }
                // Remember what is selected, so the button, the menu and the shortcuts can act.
                if let Some(cr) = out.cursor_range {
                    self.editor_sel = Some((cr.primary.index.into(), cr.secondary.index.into()));
                }
                // Right-click: comment or uncomment, for the mouse.
                let mut menu: Option<Comment> = None;
                out.response.context_menu(|ui| {
                    if ui.button("Comentar líneas").clicked() {
                        menu = Some(Comment::On);
                        ui.close();
                    }
                    if ui.button("Descomentar líneas").clicked() {
                        menu = Some(Comment::Off);
                        ui.close();
                    }
                });
                if let Some(what) = menu {
                    self.comment_selection(what);
                }
            });
        });
    }

    /// Comments or uncomments the lines the cursor or selection covers in the editor.
    fn comment_selection(&mut self, what: Comment) {
        let sel = self.editor_sel.unwrap_or((0, 0));
        self.script = comment_lines(&self.script, sel, what);
    }

    /// The identifier being typed at the cursor in the editor: (start char, cursor char, word).
    fn script_word_at_cursor(&self) -> (usize, usize, String) {
        let chars: Vec<char> = self.script.chars().collect();
        let cursor = self.editor_sel.map_or(chars.len(), |(a, b)| a.max(b)).min(chars.len());
        let mut start = cursor;
        while start > 0 && (chars[start - 1].is_alphanumeric() || chars[start - 1] == '_') {
            start -= 1;
        }
        (start, cursor, chars[start..cursor].iter().collect())
    }
}

/// Whether to comment, uncomment, or flip the selected lines.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Comment {
    On,
    Off,
    Toggle,
}

/// Comments or uncomments the lines of `text` that the character range `sel` touches, the way
/// MATLAB's Ctrl+R / Ctrl+T do: a `% ` at the start of each line, removed again to uncomment.
pub(crate) fn comment_lines(text: &str, sel: (usize, usize), what: Comment) -> String {
    let (a, b) = (sel.0.min(sel.1), sel.0.max(sel.1));
    let line_at = |idx: usize| text.chars().take(idx).filter(|c| *c == '\n').count();
    let (lo, hi) = (line_at(a), line_at(b));
    let mut lines: Vec<String> = text.split('\n').map(ToString::to_string).collect();
    let commented = |l: &str| l.trim_start().starts_with('%');
    let any_code = (lo..=hi).any(|i| !lines[i].trim().is_empty());
    let all_commented = (lo..=hi).filter(|i| !lines[*i].trim().is_empty()).all(|i| commented(&lines[i]));
    let add = match what {
        Comment::On => true,
        Comment::Off => false,
        // Flip: if every non-empty line is already commented, uncomment; else comment.
        Comment::Toggle => !(any_code && all_commented),
    };
    for l in &mut lines[lo..=hi] {
        if add {
            if !l.trim().is_empty() {
                *l = format!("% {l}");
            }
        } else {
            let indent = l.len() - l.trim_start().len();
            if let Some(after) = l[indent..].strip_prefix('%') {
                let after = after.strip_prefix(' ').unwrap_or(after);
                *l = format!("{}{after}", &l[..indent]);
            }
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_runs_cover_the_script_and_tell_a_string_from_a_transpose() {
        let src = "x = A' * b'; % nota 'x'\nif x > 2.5, disp('hola'); end";
        let runs = tones(src);
        assert_eq!(runs.iter().map(|(_, t)| *t).collect::<String>(), src);
        let of = |tone: Tone| runs.iter().filter(|(t, _)| *t == tone).map(|(_, s)| *s).collect::<Vec<_>>();
        assert_eq!(of(Tone::Text), ["'hola'"]);
        assert_eq!(of(Tone::Keyword), ["if", "end"]);
        assert_eq!(of(Tone::Comment), ["% nota 'x'"]);
        assert_eq!(of(Tone::Number), ["2.5"]);
    }

    #[test]
    fn double_percent_at_line_start_is_a_section_not_a_comment() {
        let src = "%% Primera parte\nx = 1;\n  %% Segunda\ny = x %% no es sección aquí";
        let runs = tones(src);
        assert_eq!(runs.iter().map(|(_, t)| *t).collect::<String>(), src);
        let of = |tone: Tone| runs.iter().filter(|(t, _)| *t == tone).map(|(_, s)| *s).collect::<Vec<_>>();
        // Section headers at the start of a line (even indented); the inline %% stays a comment.
        assert_eq!(of(Tone::Section), ["%% Primera parte", "%% Segunda"]);
        assert_eq!(of(Tone::Comment), ["%% no es sección aquí"]);
    }
}

#[cfg(test)]
mod comment_tests {
    use super::{Comment, comment_lines};

    fn sel(text: &str, from_line: usize, to_line: usize) -> (usize, usize) {
        let start: usize = text.split('\n').take(from_line).map(|l| l.chars().count() + 1).sum();
        let end: usize = text.split('\n').take(to_line + 1).map(|l| l.chars().count() + 1).sum::<usize>() - 1;
        (start, end)
    }

    #[test]
    fn comment_and_uncomment_the_selected_lines() {
        let src = "a = 1\nb = 2\nc = 3";
        // Lines 0 and 1 commented, line 2 left alone.
        let out = comment_lines(src, sel(src, 0, 1), Comment::Toggle);
        assert_eq!(out, "% a = 1\n% b = 2\nc = 3");
        // Toggling again on the same lines removes the comment.
        assert_eq!(comment_lines(&out, sel(&out, 0, 1), Comment::Toggle), src);
        // Explicit off on a plain line changes nothing; on respects indentation of the marker.
        assert_eq!(comment_lines(src, sel(src, 0, 0), Comment::Off), src);
        let indented = "    x = 1";
        assert_eq!(comment_lines(indented, (0, 9), Comment::On), "%     x = 1");
        // Empty lines are left as they are.
        let blank = "a = 1\n\nb = 2";
        assert_eq!(comment_lines(blank, sel(blank, 0, 2), Comment::On), "% a = 1\n\n% b = 2");
    }
}
