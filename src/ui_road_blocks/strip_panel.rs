use super::*;
use crate::road_maker::{AirPath, BarrierKind, Deck, Track, Direction, Lamp, Strip, StripUv, TunnelMode, TunnelShell};

pub(super) fn panel(ui: &mut egui::Ui, s: &mut RoadSpec, textures: &TextureChoices<'_>) {
    let kerb = s.kerb;
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Name", "Название"));
        ui.text_edit_singleline(&mut s.name);
        if ui.button(crate::i18n::tr("Name from layout", "Название по разрезу")).clicked() {
            s.name = s.layout_name();
        }
        ui.label(crate::i18n::tr("Kerb height", "Высота бордюра"));
        ui.add(egui::Slider::new(&mut s.kerb, 0.0..=0.3).suffix(" m"));
    });
    ui.label(crate::i18n::tr(
        "Strips run from left to right",
        "Полосы расположены слева направо",
    ));
    let count = s.strips.len();
    let had_track = s.strips.iter().any(|strip| strip.track().is_some());
    let mut remove = None;
    let mut swap = None;
    for (i, strip) in s.strips.iter_mut().enumerate() {
        ui.push_id(("strip", i), |ui| {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("{}", i + 1));
                    if s.bicycle_strips.contains(&i) { ui.label(tr("Bicycle (0.5 m path)", "Велосипед (путь 0.5 м)")); }
                    ui.strong(match strip {
                        Strip::Lane { .. } => crate::i18n::tr("Lane", "Полоса движения"),
                        Strip::Median { .. } => crate::i18n::tr("Median", "Разделительная полоса"),
                        Strip::Footway { .. } => crate::i18n::tr("Footway", "Тротуар"),
                        Strip::BusBay { .. } => tr("BusBay", "Автобусный карман"),
                        Strip::Barrier { .. } => tr("Barrier", "Ограждение"),
                        Strip::CentreBarrier { .. } => tr("Centre barrier", "Центральное ограждение"),
                    });
                    if ui
                        .add_enabled(
                            i > 0,
                            egui::Button::new(crate::i18n::tr("Move up", "Вверх")),
                        )
                        .clicked()
                    {
                        swap = Some((i, i - 1));
                    }
                    if ui
                        .add_enabled(
                            i + 1 < count,
                            egui::Button::new(crate::i18n::tr("Move down", "Вниз")),
                        )
                        .clicked()
                    {
                        swap = Some((i, i + 1));
                    }
                    if ui.button(crate::i18n::tr("Delete", "Удалить")).clicked() {
                        remove = Some(i);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Width", "Ширина"));
                    match strip {
                        Strip::Lane {
                            dir,
                            width,
                            bus_only,
                            trolley_wire,
                            path_offset,
                            ..
                        } => {
                            ui.add(egui::Slider::new(width, 2.5..=5.0).clamping(egui::SliderClamping::Edits).suffix(" m"));
                            ui.selectable_value(
                                dir,
                                Direction::Fwd,
                                crate::i18n::tr("Forward ↑", "По ходу ↑"),
                            );
                            ui.selectable_value(
                                dir,
                                Direction::Back,
                                crate::i18n::tr("Backward ↓", "Против хода ↓"),
                            );
                            ui.checkbox(bus_only, crate::i18n::tr("bus only", "только автобусы"));
                            ui.checkbox(trolley_wire, crate::i18n::tr("trolleybus wire", "троллейбусный провод"));
                            offset_field(ui, path_offset);
                        }
                        Strip::Median { width, raised, height, outer_height, .. } => {
                            ui.add(egui::Slider::new(width, 0.0..=12.0).clamping(egui::SliderClamping::Edits).suffix(" m"));
                            ui.add_enabled(
                                height.is_none(),
                                egui::Checkbox::new(raised, crate::i18n::tr("raised", "приподнят")),
                            );
                            let automatic = if *raised { 0.10 + kerb } else { 0.10 };
                            height_field(ui, tr("Height", "Высота"), height, automatic);
                            height_field(ui, tr("Outer height", "Высота внешнего края"), outer_height, height.unwrap_or(automatic));
                        }
                        Strip::Footway { width, path, height, path_offset, .. } => {
                            ui.add(egui::Slider::new(width, 0.1..=8.0).clamping(egui::SliderClamping::Edits).suffix(" m"));
                            ui.checkbox(path, crate::i18n::tr("AI path", "Путь ИИ"));
                            height_field(ui, tr("Height", "Высота"), height, 0.10 + kerb);
                            offset_field(ui, path_offset);
                        }
                        Strip::Barrier { kind, .. } => {
                            ui.selectable_value(kind, BarrierKind::A, "A");
                            ui.selectable_value(kind, BarrierKind::B, "B");
                            ui.label(format!("{:.2} m", strip.width()));
                        }
                        Strip::CentreBarrier { .. } => { ui.label("4.00 m"); }
                        Strip::BusBay { width } => {
                            ui.add(egui::Slider::new(width, 0.1..=4.0).clamping(egui::SliderClamping::Edits).suffix(" m"));
                        }
                    }
                });
                let empty_label = match strip {
                    Strip::Footway { .. } => tr("Default footway texture", "Стандартная текстура тротуара"),
                    _ => tr("Use roadway texture", "Использовать текстуру дороги"),
                };
                match strip {
                    Strip::Median { tex, uv, .. } | Strip::Footway { tex, uv, .. } => {
                        texture_picker(ui, tr("Texture", "Текстура"), tex, textures, empty_label);
                        uv_panel(ui, uv);
                    }
                    Strip::Barrier { tex, .. } | Strip::CentreBarrier { tex } => {
                        texture_picker(ui, tr("Texture", "Текстура"), tex, textures, empty_label);
                    }
                    _ => {}
                }
                let is_lane = matches!(strip, Strip::Lane { .. });
                if let Strip::Lane { track, .. } | Strip::Median { track, .. } = strip {
                    let mut on = track.is_some();
                    if ui.checkbox(&mut on, tr("Tram track", "Путь трамвая")).changed() {
                        set_track(track, &mut s.wire_tex, &mut s.wire_pickup_tex, on, had_track, textures.defaults());
                    }
                    if let Some(track) = track {
                        if is_lane {
                            ui.checkbox(&mut track.tram_only, tr("Tram only (no car path)", "Только трамвай (без пути автомобилей)"));
                        }
                        ui.horizontal(|ui| {
                            ui.label(tr("Rail direction", "Направление рельсов"));
                            ui.selectable_value(&mut track.direction, None, tr("Both", "Оба"));
                            ui.selectable_value(&mut track.direction, Some(Direction::Fwd), tr("Forward", "По ходу"));
                            ui.selectable_value(&mut track.direction, Some(Direction::Back), tr("Backward", "Против хода"));
                        });
                        texture_picker(ui, tr("Rail texture", "Текстура рельсов"), &mut track.rail_tex, textures,
                            tr("No texture (first texture)", "Без текстуры (первая текстура)"));
                    }
                }
            });
        });
    }
    if let Some(i) = remove {
        s.strips.remove(i);
        s.bicycle_strips.retain(|j| *j != i);
        for j in &mut s.bicycle_strips { if *j > i { *j -= 1; } }
    } else if let Some((a, b)) = swap {
        s.strips.swap(a, b);
        for j in &mut s.bicycle_strips { if *j == a { *j = b; } else if *j == b { *j = a; } }
    }
    ui.horizontal(|ui| {
        ui.label(crate::i18n::tr("Add", "Добавить"));
        if ui
            .button(crate::i18n::tr("Lane", "Полоса движения"))
            .clicked()
        {
            s.strips.push(Strip::Lane {
                dir: Direction::Fwd,
                width: 3.5,
                bus_only: false,
                path_offset: 0.0, track: None, trolley_wire: false,
            });
        }
        if ui
            .button(crate::i18n::tr("Median", "Разделительная полоса"))
            .clicked()
        {
            s.strips.push(Strip::Median { outer_height: None, uv: None,
                width: 2.0,
                raised: true,
                tex: s.median_tex.clone(),
                height: None, track: None,
            });
        }
        if ui.button(crate::i18n::tr("Footway", "Тротуар")).clicked() {
            s.strips.push(Strip::Footway { uv: None, path_offset: 0.0,
                width: 2.0,
                tex: s.footway_tex.clone(),
                path: true,
                height: None,
            });
        }
        if ui
            .button(crate::i18n::tr("BusBay", "Автобусный карман"))
            .clicked()
        {
            s.strips.push(Strip::BusBay { width: 3.0 });
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button(tr("Barrier", "Ограждение")).clicked() {
            add_edge(s, Strip::Barrier { kind: BarrierKind::A, tex: named_texture(textures.defaults(), "str_betonplatten.bmp") });
        }
        if ui.button(tr("Centre barrier", "Центральное ограждение")).clicked() {
            let index = s.strips.iter().position(|strip| matches!(strip, Strip::Lane { dir: Direction::Fwd, .. }))
                .filter(|&index| index > 0).unwrap_or(s.strips.len() / 2);
            for j in &mut s.bicycle_strips { if *j >= index { *j += 1; } }
            s.strips.insert(index, Strip::CentreBarrier { tex: named_texture(textures.defaults(), "str_betonplatten.bmp") });
        }
    });
}

/// Tick or clear a strip's tram track. A new track starts with the stock rail picture, and the
/// first track of the road type also the stock wire pictures (`Tunnelschwarz.tga` for the
/// contact wire, `OL_trans.tga` for the pantograph strip), where the road type has none;
/// pictures already chosen are never replaced, and none installed leaves them empty.
pub(super) fn set_track(track: &mut Option<Track>, wire_tex: &mut PathBuf, wire_pickup_tex: &mut PathBuf, on: bool, had_track: bool, textures: &[PathBuf]) {
    if !on {
        *track = None;
        return;
    }
    *track = Some(Track { rail_tex: named_texture(textures, "rels.bmp"), ..Default::default() });
    if !had_track {
        if wire_tex.as_os_str().is_empty() {
            *wire_tex = named_texture(textures, "Tunnelschwarz.tga");
        }
        if wire_pickup_tex.as_os_str().is_empty() {
            *wire_pickup_tex = named_texture(textures, "OL_trans.tga");
        }
    }
}

fn add_edge(spec: &mut RoadSpec, strip: Strip) {
    let right_occupied = matches!(spec.strips.last(), Some(Strip::Barrier { .. }));
    if right_occupied {
        for j in &mut spec.bicycle_strips { *j += 1; }
        spec.strips.insert(0, strip);
    } else {
        spec.strips.push(strip);
    }
}

fn named_texture(textures: &[PathBuf], name: &str) -> PathBuf {
    textures.iter().find(|p| file_name(p).eq_ignore_ascii_case(name)).cloned().unwrap_or_default()
}

pub(super) fn structures_panel(ui: &mut egui::Ui, spec: &mut RoadSpec, textures: &TextureChoices<'_>) {
    toggle(ui, tr("Bridge deck", "Мостовой настил"), &mut spec.deck, Deck::default);
    let fallback = tr("Use roadway texture", "Использовать текстуру дороги");
    if let Some(deck) = &mut spec.deck {
        texture_picker(ui, tr("Deck texture", "Текстура настила"), &mut deck.tex, textures, fallback);
    }
    if spec.strips.iter().any(|strip| strip.track().is_some()) {
        texture_picker(ui, tr("Wire texture", "Текстура провода"), &mut spec.wire_tex, textures,
            tr("No texture", "Без текстуры"));
        texture_picker(ui, tr("Pantograph strip texture", "Текстура полосы токоприёмника"), &mut spec.wire_pickup_tex, textures,
            tr("No texture", "Без текстуры"));
    }
    toggle(ui, tr("Tunnel shell", "Оболочка тоннеля"), &mut spec.tunnel, || TunnelShell {
        foot_tex: named_texture(textures.defaults(), "beton_tonnel.bmp"),
        wall_tex: named_texture(textures.defaults(), "Tonnel_stena.bmp"),
        ceiling_tex: named_texture(textures.defaults(), "Tonnel_potolok.bmp"),
        lamp_tex: named_texture(textures.defaults(), "Tonnel_svet.bmp"),
        ..Default::default()
    });
    if let Some(shell) = &mut spec.tunnel {
        ui.indent("tunnel shell", |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut shell.mode, TunnelMode::Full, tr("Full tunnel", "Закрытый тоннель"));
                ui.selectable_value(&mut shell.mode, TunnelMode::End, tr("Tunnel portal", "Портал тоннеля"));
            });
            dimension(ui, tr("Wall foot run", "Ширина основания стены"), &mut shell.foot_run);
            dimension(ui, tr("Wall foot rise", "Высота основания стены"), &mut shell.foot_rise);
            texture_picker(ui, tr("Wall foot texture", "Текстура основания стены"), &mut shell.foot_tex, textures, fallback);
            match shell.mode {
                TunnelMode::End => dimension(ui, tr("End cap", "Верх портала"), &mut shell.end_cap),
                TunnelMode::Full => {
                    dimension(ui, tr("Ceiling height", "Высота потолка"), &mut shell.ceiling);
                    dimension(ui, tr("Chamfer", "Фаска"), &mut shell.chamfer);
                    texture_picker(ui, tr("Wall texture", "Текстура стены"), &mut shell.wall_tex, textures, fallback);
                    texture_picker(ui, tr("Ceiling texture", "Текстура потолка"), &mut shell.ceiling_tex, textures, fallback);
                    toggle(ui, tr("Lamp strip", "Световая полоса"), &mut shell.lamp, Lamp::default);
                    if let Some(lamp) = &mut shell.lamp {
                        dimension(ui, tr("Width", "Ширина"), &mut lamp.width);
                        dimension(ui, tr("Lamp drop", "Опускание светильника"), &mut lamp.drop);
                        texture_picker(ui, tr("Lamp texture", "Текстура светильника"), &mut shell.lamp_tex, textures, fallback);
                    }
                    toggle(ui, tr("Air path", "Воздушный путь"), &mut shell.air_path, AirPath::default);
                    if let Some(air) = &mut shell.air_path {
                        dimension(ui, tr("Height", "Высота"), &mut air.z);
                        dimension(ui, tr("Width", "Ширина"), &mut air.width);
                    }
                }
            }
        });
    }
    let enabled = !spec.full_tunnel();
    ui.add_enabled(enabled, egui::Checkbox::new(
        &mut spec.season_textures,
        tr("Seasonal textures (winter snow)", "Сезонные текстуры (зимний снег)"),
    ));
    if !enabled {
        ui.label(tr("Full tunnels use the same textures in every season", "Внутри тоннеля текстуры одинаковы во все сезоны"));
    }
}

fn toggle<T>(ui: &mut egui::Ui, label: &str, option: &mut Option<T>, init: impl FnOnce() -> T) {
    let mut enabled = option.is_some();
    if ui.checkbox(&mut enabled, label).changed() {
        *option = enabled.then(init);
    }
}

fn dimension(ui: &mut egui::Ui, label: &str, value: &mut f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(0.01).suffix(" m"));
    });
}

fn uv_panel(ui: &mut egui::Ui, uv: &mut Option<StripUv>) {
    egui::CollapsingHeader::new(tr("Advanced UV", "Расширенные UV")).show(ui, |ui| {
        toggle(ui, tr("Custom UV", "Особые UV"), uv, || StripUv {
            v: 0.2, inner_top: 0.953, outer_top: 0.187, ..Default::default()
        });
        if let Some(uv) = uv {
            uv_value(ui, "V", &mut uv.v);
            uv_value(ui, tr("Inner top U", "U внутреннего верха"), &mut uv.inner_top);
            uv_value(ui, tr("Outer top U", "U внешнего верха"), &mut uv.outer_top);
            optional_uv(ui, tr("Inner bottom U", "U внутреннего низа"), &mut uv.inner_bottom, uv.inner_top);
            optional_uv(ui, tr("Outer bottom U", "U внешнего низа"), &mut uv.outer_bottom, uv.outer_top);
        }
    });
}

fn uv_value(ui: &mut egui::Ui, label: &str, value: &mut f32) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::DragValue::new(value).speed(0.001).max_decimals(6));
    });
}

fn optional_uv(ui: &mut egui::Ui, label: &str, value: &mut Option<f32>, top: f32) {
    ui.horizontal(|ui| {
        toggle(ui, label, value, || top);
        if let Some(value) = value {
            ui.add(egui::DragValue::new(value).speed(0.001).max_decimals(6));
        }
    });
}

fn texture_picker(ui: &mut egui::Ui, label: &str, tex: &mut PathBuf, textures: &TextureChoices<'_>, empty_label: &str) {
    ui.horizontal(|ui| {
        ui.label(label);
        egui::ComboBox::from_id_salt(label)
            .selected_text(if tex.as_os_str().is_empty() { empty_label.into() } else { file_name(tex) })
            .show_ui(ui, |ui| {
                if ui.selectable_label(tex.as_os_str().is_empty(), empty_label).clicked() {
                    tex.clear();
                }
                for path in textures.entries().iter() {
                    if ui.selectable_label(tex == path, file_name(path)).clicked() {
                        *tex = path.clone();
                    }
                }
            });
        if ui.button(tr("Choose file…", "Выбрать файл…")).clicked() {
            if let Some(path) = rfd::FileDialog::new()
                .add_filter(tr("Texture", "Текстура"), &["png", "jpg", "bmp", "tga", "dds"]).pick_file()
            {
                *tex = path;
            }
        }
    });
}

/// A strip's absolute height (m) with an empty value meaning automatic. The shown value is the
/// effective height; moving it fixes the height, and the cross returns it to automatic.
fn height_field(ui: &mut egui::Ui, label: &str, height: &mut Option<f32>, automatic: f32) {
    ui.label(label);
    let mut value = height.unwrap_or(automatic);
    if ui
        .add(
            egui::DragValue::new(&mut value)
                .range(f32::NEG_INFINITY..=f32::INFINITY)
                .speed(0.01)
                .fixed_decimals(2)
                .suffix(" m"),
        )
        .changed()
    {
        *height = Some(value);
    }
    if height.is_some() {
        if ui
            .small_button("×")
            .on_hover_text(crate::i18n::tr("Automatic", "Автоматически"))
            .clicked()
        {
            *height = None;
        }
    } else {
        ui.label(
            egui::RichText::new(crate::i18n::tr("Automatic", "Автоматически"))
                .small()
                .color(egui::Color32::from_gray(140)),
        );
    }
}

fn offset_field(ui: &mut egui::Ui, value: &mut f32) {
    ui.label(tr("Path offset (m)", "Смещение пути (м)"));
    ui.add(egui::DragValue::new(value).speed(0.01).fixed_decimals(2));
}
