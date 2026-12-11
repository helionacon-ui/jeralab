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
            push(src, &mut out, Tone::Comment, i, z, &mut plain_from);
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
        };
        job.append(text, 0.0, TextFormat { font_id: font.clone(), color, ..Default::default() });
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
                if icons::wide(ui, Icon::NewScript, "Nuevo", false).clicked() {
                    self.script.clear();
                    self.script_name = "sin_titulo".into();
                }
                if icons::wide(ui, Icon::Open, "Abrir", false).clicked() {
                    self.dialog = Some(Dialog::Open(Folder::Scripts));
                }
                if icons::wide(ui, Icon::Save, "Guardar", false).clicked() {
                    let n = self.script_name.clone();
                    self.save_script(&n);
                }
                if icons::wide(ui, Icon::Save, "Guardar como", false).clicked() {
                    self.dialog = Some(Dialog::SaveAs { folder: Folder::Scripts, name: self.script_name.clone() });
                }
            });
        });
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
                let edit = ui.add(
                    egui::TextEdit::multiline(&mut self.script)
                        .id(egui::Id::unique("script"))
                        .frame(egui::Frame::NONE)
                        .code_editor()
                        .margin(egui::Margin::symmetric(6, 2))
                        .desired_width(f32::INFINITY)
                        .desired_rows(lines.max(12))
                        .layouter(&mut layouter),
                );
                if edit.has_focus() {
                    self.typing = crate::Typing::Editor;
                }
            });
        });
    }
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
}
