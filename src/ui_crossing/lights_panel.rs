//! The lights page's side panel and its timeline of the signal programs.

use super::*;

impl CrossingPaths {
    /// The light page's left side: which light, which of its phases, what that phase shows,
    /// the detector and the request loops - as the crossing editor's traffic light window.
    pub(super) fn lights_side(&mut self, ui: &mut egui::Ui, sheet: &mut Sheet, width: f32) {
        if self.light.is_some_and(|l| l >= sheet.crossing.lights.len()) {
            self.light = None;
            self.phase = None;
        }
        if self.light.is_none() && !sheet.crossing.lights.is_empty() {
            self.light = Some(0);
        }
        let count = sheet.crossing.lights.len();

        // ---- which light, its name and the cycle it runs in (the window's own top box)
        egui::Frame::group(ui.style()).show(ui, |ui| {
            ui.set_min_width(width - 12.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr("Traffic light", "Светофор")).strong());
                let shown = self.light.map(|i| i + 1).unwrap_or(0);
                ui.label(RichText::new(format!("{shown} / {count}")).monospace().small().color(pal().text_dim));
                if ui.add_enabled(self.light.is_some_and(|i| i > 0), egui::Button::new(Icon::ChevronLeft.text(15.0)).small()).on_hover_text(tr("The light before", "Предыдущий светофор")).clicked() {
                    self.light = self.light.map(|i| i - 1);
                    self.phase = Some(0);
                }
                if ui.add_enabled(self.light.is_some_and(|i| i + 1 < count), egui::Button::new(Icon::ChevronRight.text(15.0)).small()).on_hover_text(tr("The next light", "Следующий светофор")).clicked() {
                    self.light = self.light.map(|i| i + 1);
                    self.phase = Some(0);
                }
                if icons::small(ui, Icon::Add, tr("A light", "Светофор")).clicked() {
                    self.light = Some(sheet.crossing.add_light());
                    self.phase = Some(0);
                }
                if ui.add_enabled(self.light.is_some(), egui::Button::new(Icon::Delete.text(15.0)).small()).on_hover_text(tr("Remove this light", "Удалить этот светофор")).clicked() {
                    if let Some(i) = self.light {
                        sheet.crossing.remove_light(i);
                        self.light = if sheet.crossing.lights.is_empty() { None } else { Some(i.min(sheet.crossing.lights.len() - 1)) };
                        self.phase = Some(0);
                    }
                }
            });
            if let Some(i) = self.light {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Name", "Имя")).small().color(pal().text_dim));
                    ui.add(egui::TextEdit::singleline(&mut sheet.crossing.lights[i].name).desired_width(ui.available_width()));
                });
                ui.horizontal(|ui| {
                    let mut on = sheet.crossing.has_cycle();
                    if ui.checkbox(&mut on, tr("Cycle", "Цикл")).on_hover_text(tr("`[traffic_lights_group]`: the seconds of one run. Unset, the longest light's phases add up to it", "`[traffic_lights_group]`: секунды одного круга. Если не задан: сумма фаз самой длинной программы")).changed() {
                        sheet.crossing.cycle = if on { Some(sheet.crossing.phases_sum().max(1.0)) } else { None };
                    }
                    let len = sheet.crossing.cycle_len();
                    if let Some(c) = sheet.crossing.cycle.as_mut() {
                        ui.add(egui::DragValue::new(c).speed(0.5).range(1.0..=600.0).suffix(" s"));
                    } else {
                        ui.label(RichText::new(format!("{len:.0} s")).monospace().small().color(pal().text_dim));
                    }
                });
            } else if count == 0 {
                ui.label(RichText::new(tr("A crossing with lights needs the signal heads on the map: the game only runs a program that heads are linked to", "Перекрёстку со светофором нужны головки на карте: игра запускает программу, только если к ней привязаны головки")).small().color(pal().text_dim));
            }
        });

        // ---- the phase and what it shows (the window's "Traffic Light Phase" box)
        ui.add_space(3.0);
        if let Some(i) = self.light {
            let n = sheet.crossing.lights[i].phases.len();
            if self.phase.is_some_and(|p| p >= n) {
                self.phase = if n > 0 { Some(n - 1) } else { None };
            }
            if self.phase.is_none() && n > 0 {
                self.phase = Some(0);
            }
            egui::Frame::group(ui.style()).show(ui, |ui| {
                ui.set_min_width(width - 12.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("Phase", "Фаза")).strong());
                    ui.label(RichText::new(format!("{} / {n}", self.phase.map(|p| p + 1).unwrap_or(0))).monospace().small().color(pal().text_dim));
                    if ui.add_enabled(self.phase.is_some_and(|p| p > 0), egui::Button::new(Icon::ChevronLeft.text(15.0)).small()).on_hover_text(tr("The phase before", "Предыдущая фаза")).clicked() {
                        self.phase = self.phase.map(|p| p - 1);
                    }
                    if ui.add_enabled(self.phase.is_some_and(|p| p + 1 < n), egui::Button::new(Icon::ChevronRight.text(15.0)).small()).on_hover_text(tr("The next phase", "Следующая фаза")).clicked() {
                        self.phase = self.phase.map(|p| p + 1);
                    }
                    if icons::small(ui, Icon::Add, tr("A phase", "Фаза")).clicked() {
                        let at = self.phase.map(|p| p + 1).unwrap_or(n);
                        self.phase = sheet.crossing.insert_phase(i, at);
                    }
                    if ui.add_enabled(self.phase.is_some(), egui::Button::new(Icon::Delete.text(15.0)).small()).on_hover_text(tr("Delete", "Удалить")).clicked() {
                        if let Some(p) = self.phase {
                            sheet.crossing.remove_phase(i, p);
                            let n = sheet.crossing.lights[i].phases.len();
                            self.phase = if n == 0 { None } else { Some(p.min(n - 1)) };
                        }
                    }
                });
                if let Some(p) = self.phase {
                    let mut state = sheet.crossing.lights[i].phases[p].state;
                    // (the states laid out three to a row, as the crossing editor's own list)
                    egui::Grid::new("crossing aspects").num_columns(3).spacing([8.0, 0.0]).max_col_width(width / 3.0 - 12.0).show(ui, |ui| {
                        for code in 0..=12 {
                            let label = RichText::new(format!("{code} {}", aspect_symbol(code))).small().color(theme::readable(aspect_color(code)));
                            ui.radio_value(&mut state, code, label).on_hover_text(format!("{} ({})", aspect_name(code), aspect_symbol(code)));
                            if code % 3 == 2 {
                                ui.end_row();
                            }
                        }
                    });
                    if state != sheet.crossing.lights[i].phases[p].state {
                        sheet.crossing.lights[i].phases[p].state = state;
                    }
                    let mut det = sheet.crossing.lights[i].approach_dist;
                    let mut on = det.is_some();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("Duration", "Длительность")).small().color(pal().text_dim));
                        ui.add(egui::DragValue::new(&mut sheet.crossing.lights[i].phases[p].duration).speed(0.2).range(0.0..=900.0).suffix(" s"));
                        ui.separator();
                        if ui.checkbox(&mut on, tr("Detector", "Мелдер")).on_hover_text(tr("`[approachdist]`: how far before the stop line a vehicle registers a request", "`[approachdist]`: за сколько метров до стоп-линии машина запрашивает")).changed() {
                            det = if on { Some(det.unwrap_or(10.0).max(0.0)) } else { None };
                        }
                        if let Some(d) = det.as_mut() {
                            ui.add(egui::DragValue::new(d).speed(0.2).range(0.0..=200.0).suffix(" m"));
                        }
                    });
                    sheet.crossing.lights[i].approach_dist = det;
                    let sum = sheet.crossing.phases_sum();
                    let len = sheet.crossing.cycle_len();
                    if (sum - len).abs() > 0.5 {
                        ui.label(RichText::new(tr("The phases do not add up to the cycle: the last one holds to its end", "Фазы не складываются в цикл: последняя длится до его конца")).small().color(pal().text_dim));
                    }
                }
            });
        }

        // ---- the lights of the crossing, as the window's own list
        ui.add_space(3.0);
        egui::ScrollArea::vertical().id_salt("crossing light list").max_height(96.0).auto_shrink([false, true]).show(ui, |ui| {
            for (k, l) in sheet.crossing.lights.iter().enumerate() {
                let name = if l.name.trim().is_empty() { tr("(no name)", "(без имени)") } else { l.name.trim() };
                let color = l.phases.first().map(|p| theme::readable(aspect_color(p.state))).unwrap_or(pal().text_dim);
                if ui.selectable_label(self.light == Some(k), RichText::new(format!("{k}: {name}")).color(color)).clicked() {
                    self.light = Some(k);
                    self.phase = Some(0);
                }
            }
        });

        // ---- the request loops, as the numbers they are
        egui::CollapsingHeader::new(RichText::new(format!("{} ({})", tr("Request loops", "Петли запроса"), sheet.crossing.stops.len() + sheet.crossing.jumps.len())).small()).id_salt("crossing stops").default_open(false).show(ui, |ui| {
            let mut stop_gone = None;
            for (n, s) in sheet.crossing.stops.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("stop", "стоп")).small().color(pal().text_dim));
                    ui.add(egui::DragValue::new(&mut s[0]).speed(0.2).prefix("L"));
                    ui.add(egui::DragValue::new(&mut s[1]).speed(0.2).suffix(" s"));
                    ui.add(egui::DragValue::new(&mut s[2]).range(0.0..=1.0).speed(0.1).prefix("req "));
                    if icons::small(ui, Icon::Delete, tr("Delete", "Удалить")).clicked() {
                        stop_gone = Some(n);
                    }
                });
            }
            if let Some(n) = stop_gone {
                sheet.crossing.stops.remove(n);
            }
            let mut jump_gone = None;
            for (n, j) in sheet.crossing.jumps.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr("jump", "переход")).small().color(pal().text_dim));
                    ui.add(egui::DragValue::new(&mut j[0]).speed(0.2).prefix("L"));
                    ui.add(egui::DragValue::new(&mut j[1]).speed(0.2).suffix(" s"));
                    ui.add(egui::DragValue::new(&mut j[2]).range(0.0..=1.0).speed(0.1).prefix("req "));
                    ui.add(egui::DragValue::new(&mut j[3]).speed(0.2).prefix(tr("to ", "к ")).suffix(" s"));
                    if icons::small(ui, Icon::Delete, tr("Delete", "Удалить")).clicked() {
                        jump_gone = Some(n);
                    }
                });
            }
            if let Some(n) = jump_gone {
                sheet.crossing.jumps.remove(n);
            }
        });
    }

    /// The light program's timeline: a row per light, a column per second, each phase a block
    /// of its colour, the phase's number written in it - the traffic light window's grid.
    pub(super) fn timeline_ui(&mut self, ui: &mut egui::Ui, sheet: &mut Sheet) {
        let cycle = sheet.crossing.cycle_len();
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Timeline", "Временная диаграмма")).strong());
            ui.label(RichText::new(format!("{cycle:.0} s")).monospace().small().color(pal().text_dim));
            if icons::small(ui, Icon::ZoomOut, tr("Zoom out", "Отдалить")).clicked() {
                self.sec_px = (self.sec_px / 1.25).clamp(3.0, 80.0);
                self.sec_fit = false;
            }
            if icons::small(ui, Icon::ZoomIn, tr("Zoom in", "Приблизить")).clicked() {
                self.sec_px = (self.sec_px * 1.25).clamp(3.0, 80.0);
                self.sec_fit = false;
            }
            if ui.small_button(icons::labelled(Icon::Fit, tr("Fit", "Вписать"))).on_hover_text(tr("The whole cycle across the width (as the traffic light window has it)", "Весь цикл по ширине (как в окне светофора)")).clicked() {
                self.sec_fit = true;
            }
            ui.separator();
            self.play_controls(ui);
        });
        self.templates_row(ui, sheet);
        // (a second per pixel width the whole cycle fits in, until the zoom is used: the
        // window shows the program end to end, as OMSI's own does)
        if self.sec_fit && cycle > 0.0 {
            let room = (ui.available_width() - GUTTER - 24.0).max(120.0);
            self.sec_px = (room / cycle).clamp(2.0, 40.0);
        }
        ui.label(RichText::new(tr("Click a block to edit that phase; drag its right edge to change how long it lasts", "Нажмите на блок, чтобы править эту фазу; потяните его правый край, чтобы изменить её длительность")).small().color(pal().text_dim));

        // (what the check of the program finds: the timeline marks where)
        crate::ui_signal_wizard::findings_list(ui, &sheet.crossing);
        let rows = sheet.crossing.lights.len();
        let size = Vec2::new((GUTTER + cycle * self.sec_px + 18.0).max(ui.available_width()), HEAD + rows.max(1) as f32 * ROW_H + 2.0);
        egui::ScrollArea::both().id_salt("crossing timeline").auto_shrink([false, false]).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
            #[cfg(test)]
            {
                self.last_timeline = Some(rect);
            }
            let p = ui.painter_at(rect);
            let x = |t: f32| rect.left() + GUTTER + t * self.sec_px;
            let top = rect.top() + HEAD;
            p.rect_filled(rect, egui::CornerRadius::ZERO, pal().view);
            p.rect_filled(egui::Rect::from_min_max(rect.min, Pos2::new(rect.right(), top)), egui::CornerRadius::ZERO, Color32::from_rgb(38, 41, 38));

            // the seconds: a line each, a number every five
            let tick = if self.sec_px >= 9.0 { 1.0 } else if self.sec_px >= 4.5 { 2.0 } else { 5.0 };
            let mut t = 0.0f32;
            while t <= cycle + 0.01 {
                let major = (t % 5.0).abs() < 1e-3;
                let xa = x(t);
                p.line_segment([Pos2::new(xa, rect.top()), Pos2::new(xa, rect.bottom())], Stroke::new(1.0, Color32::from_white_alpha(if major { 42 } else { 14 })));
                if major && self.sec_px >= 7.0 || (t % 10.0).abs() < 1e-3 {
                    p.text(Pos2::new(xa + 2.0, rect.top() + 2.0), egui::Align2::LEFT_TOP, format!("{t:.0}"), egui::FontId::monospace(9.0), pal().view_text_dim);
                }
                t += tick;
            }

            // the lights, one row each
            let segs = sheet.crossing.timeline();
            for i in 0..rows {
                let y0 = top + i as f32 * ROW_H;
                let row = egui::Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y0 + ROW_H));
                if i % 2 == 1 {
                    p.rect_filled(row, egui::CornerRadius::ZERO, Color32::from_white_alpha(6));
                }
                if self.light == Some(i) {
                    p.rect_filled(egui::Rect::from_min_max(row.min, Pos2::new(rect.left() + GUTTER, row.bottom())), egui::CornerRadius::ZERO, Color32::from_rgb(46, 54, 48));
                }
                p.line_segment([Pos2::new(rect.left(), row.bottom()), Pos2::new(rect.right(), row.bottom())], Stroke::new(1.0, Color32::from_white_alpha(18)));
                let l = &sheet.crossing.lights[i];
                let name = if l.name.trim().is_empty() { "-" } else { l.name.trim() };
                p.text(Pos2::new(rect.left() + 5.0, y0 + ROW_H / 2.0), egui::Align2::LEFT_CENTER, format!("{i}  {name}"), egui::FontId::monospace(9.0), if self.light == Some(i) { HANDLE } else { pal().view_text_dim });
                p.line_segment([Pos2::new(rect.left() + GUTTER, y0), Pos2::new(rect.left() + GUTTER, y0 + ROW_H)], Stroke::new(1.0, Color32::from_white_alpha(28)));
                for s in segs.iter().filter(|s| s.light == i) {
                    let block = egui::Rect::from_min_max(
                        Pos2::new(x(s.start), y0 + 1.0),
                        Pos2::new(x(s.end).max(x(s.start) + 1.0), y0 + ROW_H - 1.0),
                    );
                    let fill = aspect_color(s.state);
                    p.rect_filled(block, egui::CornerRadius::ZERO, fill);
                    if s.own_end < s.end - 0.001 {
                        // (the last phase holds to the cycle's end: that tail is paler)
                        p.rect_filled(egui::Rect::from_min_max(Pos2::new(x(s.own_end), block.top()), block.max), egui::CornerRadius::ZERO, fill.gamma_multiply(0.55));
                    }
                    let on = self.light == Some(i) && self.phase == Some(s.phase);
                    if on {
                        p.rect_stroke(block, egui::CornerRadius::ZERO, Stroke::new(1.4, HANDLE), egui::StrokeKind::Inside);
                    }
                    if block.width() >= 13.0 {
                        p.text(block.center(), egui::Align2::CENTER_CENTER, s.phase.to_string(), egui::FontId::monospace(9.0), Color32::from_black_alpha(190));
                    }
                }
            }
            // (where the program lets conflicting streams go: see the list under it)
            crate::ui_signal_wizard::timeline_marks(ui, &p, &sheet.crossing, &x, top, ROW_H);
            p.rect_stroke(rect, egui::CornerRadius::ZERO, Stroke::new(1.0, Color32::from_white_alpha(30)), egui::StrokeKind::Inside);
            if let Some(t) = self.play.t {
                super::playback::cursor(&p, x(t), rect);
            }

            // ---- the mouse
            let time_at = |pos: Pos2| ((pos.x - rect.left() - GUTTER) / self.sec_px).clamp(0.0, cycle);
            let row_at = |pos: Pos2| -> Option<usize> {
                if pos.y < top {
                    return None;
                }
                let i = ((pos.y - top) / ROW_H).floor() as usize;
                (i < rows).then_some(i)
            };
            let edge_near = |pos: Pos2| -> Option<(usize, usize)> {
                let i = row_at(pos)?;
                let near = segs.iter().find(|s| s.light == i && (x(s.end) - pos.x).abs() <= 4.0)?;
                Some((i, near.phase))
            };
            if resp.hovered() && resp.hover_pos().and_then(edge_near).is_some() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
            }
            if resp.drag_started_by(egui::PointerButton::Primary) {
                self.edge = None;
                // (where the press went down: by the time a drag starts the pointer has moved)
                let origin = ui.input(|i| i.pointer.press_origin()).or(resp.interact_pointer_pos());
                if let Some(pos) = origin {
                    // (the seconds along the top: the play cursor is dragged there)
                    if pos.y < top && pos.x >= rect.left() + GUTTER {
                        self.play.scrub = true;
                        self.play.t = Some(time_at(pos));
                    }
                    if let Some(i) = row_at(pos) {
                        if pos.x < rect.left() + GUTTER {
                            self.light = Some(i);
                            self.phase = Some(0);
                        } else if let Some((l, ph)) = edge_near(pos) {
                            // (on a block's edge: that phase is the one being dragged)
                            self.light = Some(l);
                            self.phase = Some(ph);
                            self.edge = Some((l, ph));
                        } else if let Some(ph) = sheet.crossing.phase_at(i, time_at(pos)) {
                            self.light = Some(i);
                            self.phase = Some(ph);
                        }
                    }
                }
            }
            if resp.dragged_by(egui::PointerButton::Primary) {
                if let (true, Some(pos)) = (self.play.scrub, resp.interact_pointer_pos()) {
                    self.play.t = Some(time_at(pos));
                }
                if let (Some((l, ph)), Some(pos)) = (self.edge, resp.interact_pointer_pos()) {
                    sheet.crossing.resize_phase(l, ph, time_at(pos));
                }
            }
            if resp.drag_stopped_by(egui::PointerButton::Primary) {
                self.edge = None;
                self.play.scrub = false;
            }
            if resp.clicked() {
                if let Some(pos) = resp.interact_pointer_pos() {
                    if pos.y < top && pos.x >= rect.left() + GUTTER {
                        self.play.t = Some(time_at(pos));
                    }
                    if let Some(i) = row_at(pos) {
                        self.light = Some(i);
                        if pos.x < rect.left() + GUTTER {
                            self.phase = Some(0);
                        } else if let Some(ph) = sheet.crossing.phase_at(i, time_at(pos)) {
                            self.phase = Some(ph);
                        }
                    }
                }
            }
        });
    }
}

impl CrossingPaths {
    /// The program templates: pick one and load it (the whole program is replaced), or save
    /// the program as a template of the map's folder.
    fn templates_row(&mut self, ui: &mut egui::Ui, sheet: &mut Sheet) {
        use crate::light_template as lt;
        if self.tmpl_list.is_none() {
            self.tmpl_list = Some(lt::list(&self.map_dir));
        }
        let have_map = !self.map_dir.as_os_str().is_empty();
        let entries = self.tmpl_list.clone().unwrap_or_default();
        if self.tmpl_pick >= entries.len() {
            self.tmpl_pick = 0;
        }
        let mut reload = false;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(tr("Template", "Шаблон")).small().color(pal().text_dim));
            let shown = entries.get(self.tmpl_pick).map(|e| e.template.name.clone()).unwrap_or_default();
            egui::ComboBox::from_id_salt("light template pick").selected_text(shown).width(190.0).show_ui(ui, |ui| {
                for (n, e) in entries.iter().enumerate() {
                    let builtin = e.origin == lt::Origin::Builtin;
                    let label = if builtin { format!("{}  ({})", e.template.name, tr("built-in", "встроенный")) } else { e.template.name.clone() };
                    if ui.selectable_label(self.tmpl_pick == n, label).clicked() {
                        self.tmpl_pick = n;
                    }
                }
            });
            if ui.small_button(tr("Load template", "Загрузить шаблон")).on_hover_text(tr("Replace this crossing's lights, cycle, stops and jumps by the template's; every path's light and the signal head positions are cleared to be set again (Ctrl+Z takes it back)", "Заменить светофоры, цикл, остановки и переходы этого перекрёстка шаблонными; светофор каждого пути и положения головок сбрасываются, их нужно задать заново (Ctrl+Z вернёт)")).clicked()
                && let Some(e) = entries.get(self.tmpl_pick)
            {
                self.record_undo(sheet.crossing.clone());
                let dropped = lt::apply(&mut sheet.crossing, &e.template, &e.origin);
                self.light = if sheet.crossing.lights.is_empty() { None } else { Some(0) };
                self.phase = Some(0);
                let say = format!(
                    "{} \"{}\" - {}: {} {}, {} {}",
                    tr("Loaded", "Загружен"),
                    e.template.name,
                    tr("cleared", "сброшено"),
                    dropped.paths.len(),
                    tr("path lights", "светофоров путей"),
                    dropped.signals.len(),
                    tr("signal head positions", "положений головок")
                );
                // (the map's own heads are listed once the window has the map: see `scan_heads`)
                self.tmpl_scan = true;
                self.tmpl_say = Some((say, false));
            }
            if let Some(e) = entries.get(self.tmpl_pick)
                && let lt::Origin::File(path) = &e.origin
                && icons::small(ui, Icon::Delete, tr("Delete this template file", "Удалить файл шаблона")).clicked()
            {
                self.tmpl_say = Some(match lt::delete(path) {
                    Ok(()) => (format!("{} \"{}\"", tr("Deleted", "Удалён"), e.template.name), false),
                    Err(why) => (why, true),
                });
                reload = true;
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.tmpl_name).hint_text(tr("Template name", "Имя шаблона")).desired_width(190.0));
            let name = self.tmpl_name.trim().to_string();
            let ok = have_map && !name.is_empty() && !lt::is_builtin_name(&name);
            if ui.add_enabled(ok, egui::Button::new(tr("Save as template", "Сохранить как шаблон")).small()).on_hover_text(tr("Keep this program in the map's openMapper\\light_templates folder", "Сохранить эту программу в папке openMapper\\light_templates карты")).clicked() {
                let t = lt::Template::of(&sheet.crossing, &name);
                if lt::file_of(&self.map_dir, &name).exists() {
                    self.tmpl_overwrite = Some(t);
                } else {
                    self.save_template(t);
                    reload = true;
                }
            }
            if !name.is_empty() && lt::is_builtin_name(&name) {
                ui.label(RichText::new(tr("That name is the built-in's", "Это имя встроенного шаблона")).small().color(pal().text_dim));
            }
        });
        if let Some(t) = self.tmpl_overwrite.clone() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} \"{}\"", tr("Overwrite?", "Перезаписать?"), t.name)).small().strong());
                if ui.small_button(tr("Overwrite", "Перезаписать")).clicked() {
                    self.save_template(t);
                    self.tmpl_overwrite = None;
                    reload = true;
                }
                if ui.small_button(tr("Cancel", "Отмена")).clicked() {
                    self.tmpl_overwrite = None;
                }
            });
        }
        if let Some((m, bad)) = self.tmpl_say.as_ref() {
            let c = if *bad { Color32::from_rgb(240, 120, 100) } else { pal().text_dim };
            ui.label(RichText::new(m.as_str()).small().color(c));
        }
        if !self.tmpl_heads.is_empty() {
            ui.label(RichText::new(tr("{n} signal heads on the map take their light from this crossing: set their light again in their properties (Linked objects)", "{n} светофоров на карте берут сигнал от этого перекрёстка: задайте им сигнал заново в свойствах («Связанные объекты»)").replace("{n}", &self.tmpl_heads.len().to_string())).small().color(pal().text_dim));
            for h in &self.tmpl_heads {
                let name = sheet.crossing.lights.get(h.light).map(|l| l.name.trim().to_string());
                let line = match &name {
                    Some(n) => format!("{}  #{}  {} -> {}", h.file, h.id, h.light, n),
                    None => format!("{}  #{}  {} -> {}", h.file, h.id, h.light, tr("no such light: shows green in the game", "нет такого сигнала: в игре горит зелёным")),
                };
                let c = if name.is_some() { pal().text_dim } else { Color32::from_rgb(240, 120, 100) };
                ui.label(RichText::new(line).small().monospace().color(c));
            }
        }
        if reload {
            self.tmpl_list = None;
        }
    }

    fn save_template(&mut self, t: crate::light_template::Template) {
        self.tmpl_say = Some(match crate::light_template::save(&self.map_dir, &t) {
            Ok(_) => (format!("{} \"{}\"", tr("Saved", "Сохранён"), t.name), false),
            Err(why) => (why, true),
        });
    }
}

/// A signal head (or other object) on the map that takes its state from the crossing: where it
/// is, and the number of the light it shows.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LinkedHead {
    pub tile: (i32, i32),
    pub id: i64,
    pub file: String,
    pub light: usize,
}

impl CrossingPaths {
    /// The map's objects, hung ones and rows laid along a road that take their state from the
    /// crossing being edited (`[varparent]`), with the light number each keeps (its first label,
    /// 0 when it has none). Taken once, when a template is loaded: not every frame.
    pub(super) fn scan_heads(&mut self, ed: &Editor, count: usize) {
        self.tmpl_heads.clear();
        let (Some(Sel::Object(_, me)), Some(doc)) = (self.target, ed.doc.as_ref()) else { return };
        let light = |first: Option<&String>| first.and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(0);
        let short = |f: &str| f.rsplit(['\\', '/']).next().unwrap_or(f).to_string();
        for (k, t) in &doc.tiles {
            for o in t.tile.objects.iter().chain(&t.tile.attach_objects).filter(|o| o.var_parent == Some(me)) {
                self.tmpl_heads.push(LinkedHead { tile: *k, id: o.id, file: short(&o.file), light: light(o.extra.first()) });
            }
            for a in t.tile.spline_attachments.iter().filter(|a| a.var_parent == Some(me)) {
                self.tmpl_heads.push(LinkedHead { tile: *k, id: a.id, file: short(&a.file), light: light(a.strings.first()) });
            }
        }
        self.tmpl_heads.sort_by(|a, b| (a.tile, a.id).cmp(&(b.tile, b.id)));
        for h in &self.tmpl_heads {
            log::info!("light template load: linked head tile={:?} id={} file={} light={} program lights={count} out_of_range={}", h.tile, h.id, h.file, h.light, h.light >= count);
        }
        log::info!("light template load: {} objects on the map take their state from crossing #{me}", self.tmpl_heads.len());
    }
}
