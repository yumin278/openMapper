//! The existing junction panel's command and its clickable result report.

use super::*;
use crate::editor::LevelReport;

pub(crate) fn button(ui: &mut egui::Ui, ed: &Editor, actions: &mut Vec<Action>) {
    let ids = ed.selected_junction_ids();
    if ui.add_enabled(!ids.is_empty(), egui::Button::new(tr("Level the arms", "Выровнять ветви"))).clicked() {
        actions.push(Action::LevelJunctionArms(Some(ids)));
    }
}

pub(super) fn window(ctx: &egui::Context, report: &mut Option<LevelReport>, ed: &mut Editor, actions: &mut Vec<Action>) {
    let Some(r) = report.as_ref() else { return };
    if ed.doc.as_ref().is_none_or(|doc| doc.dir != r.map) {
        *report = None;
        return;
    }
    let mut open = true;
    let mut go = None;
    let mut close = false;
    egui::Window::new(tr("Junction arm levelling report", "Отчёт о выравнивании ветвей перекрёстков"))
        .open(&mut open).resizable(true).default_width(420.0).show(ctx, |ui| {
            ui.label(format!("{} {}", tr("Junctions processed:", "Перекрёстков обработано:"), r.processed.len()));
            ui.label(format!("{} {}", tr("Splines changed:", "Сплайнов изменено:"), r.changed_splines));
            ui.label(format!("{} {}", tr("Junctions skipped due to conflicts:", "Перекрёстков пропущено из-за конфликтов:"), r.skipped.len()));
            ui.label(format!("{} {}", tr("Junctions with fewer than two arms:", "Перекрёстков с менее чем двумя ветвями:"), r.too_few.len()));
            ui.label(format!("{} {}", tr("Junctions with changed arms, not rebuilt:", "Перекрёстков с изменёнными ветвями без перестроения:"), r.touched_unrebuilt.len()));
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                if !r.conflicts.is_empty() {
                    ui.separator();
                    ui.label(tr("Conflicting junction heights", "Конфликт высот перекрёстков"));
                }
                for c in &r.conflicts {
                    ui.horizontal_wrapped(|ui| {
                        for i in 0..2 {
                            if ui.small_button(format!("ID {} · {:.3} m", c.junctions[i], c.heights[i])).clicked() {
                                go = Some(c.junctions[i]);
                            }
                        }
                        ui.label(format!("{} ID: {:?}", tr("Spline", "Сплайн"), c.splines));
                    });
                }
                if !r.protected.is_empty() {
                    ui.label(tr("Connected to a skipped junction:", "Связаны с пропущенным перекрёстком:"));
                    ui.horizontal_wrapped(|ui| {
                        for id in &r.protected {
                            if ui.small_button(format!("ID {id}")).clicked() { go = Some(*id); }
                        }
                    });
                }
                if !r.touched_unrebuilt.is_empty() {
                    ui.separator();
                    ui.label(tr("Junctions with changed arms, not rebuilt:", "Перекрёстков с изменёнными ветвями без перестроения:"));
                    for j in &r.touched_unrebuilt {
                        if ui.small_button(format!("ID {} · {} {:.3} m", j.id,
                            tr("Maximum height change", "Максимальное изменение высоты"), j.max_height_change())).clicked() {
                            go = Some(j.id);
                        }
                    }
                }
                if !r.too_few.is_empty() {
                    ui.label(tr("Junctions with fewer than two arms:", "Перекрёстков с менее чем двумя ветвями:"));
                    ui.horizontal_wrapped(|ui| {
                        for id in &r.too_few {
                            if ui.small_button(format!("ID {id}")).clicked() { go = Some(*id); }
                        }
                    });
                }
            });
            if ui.button(tr("Close", "Закрыть")).clicked() { close = true; }
        });
    if let Some(id) = go {
        let pos = ed.doc.as_ref().and_then(|doc| crate::selection::object_by_id(doc, id)).map(|(k,o)| {
            (k, crate::doc::tile_origin(k) + glam::DVec2::new(o.pos[0], o.pos[1]))
        });
        if let Some((k, p)) = pos {
            ed.select(Some(Sel::Object(k, id)));
            actions.push(Action::LookAt(p));
        }
    }
    if !open || close { *report = None; }
}
