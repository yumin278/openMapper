//! The app's side of "Crossing from AI path splines": the mode that picks the splines which
//! carry traffic but are not seen, and the one undo step that makes them one `[onlyeditor]`
//! crossing object (see [`crate::crossing_from_splines`] for the geometry).

use super::App;
use crate::doc::{tile_origin, Sel, TileKey};
use crate::editable;
use crate::i18n::tr;

impl App {
    /// Enter the mode: only the splines a crossing can be made of are picked, and the things
    /// the game does not show are drawn so that they can be.
    pub(super) fn crossing_from_splines_begin(&mut self) {
        if self.ed.doc.is_none() {
            self.ed.toast(tr("Open a map first", "Сначала откройте карту"));
            return;
        }
        if self.roots.is_none() {
            self.ed.toast(tr("Choose the OMSI installation first", "Сначала укажите установку OMSI"));
            return;
        }
        if self.collab.is_guest() {
            self.ed.error(tr("In multiplayer the host saves the map. Leave the session to save this as a copy of your own.", "В совместной правке карту сохраняет хост. Выйдите из сессии, чтобы сохранить копию для себя."));
            return;
        }
        self.ed.set_tool(crate::editor::Tool::Select);
        self.ed.select(None);
        self.ed.crossing_from_splines = true;
        log::info!("crossing from splines: mode on");
        self.ed.toast(tr(
            "Pick the AI path splines (Shift adds, drag a box), then Create crossing from selection",
            "Выберите сплайны путей ИИ (Shift добавляет, рамка), затем «Создать перекрёсток из выделенного»",
        ));
    }

    pub(super) fn crossing_from_splines_cancel(&mut self) {
        if std::mem::take(&mut self.ed.crossing_from_splines) {
            log::info!("crossing from splines: mode off");
        }
    }

    /// Make the crossing out of what is selected. On failure the map is left as it was and
    /// the mode stays on, with the reason said.
    pub(super) fn crossing_from_splines_create(&mut self) {
        let sels: Vec<(TileKey, i64)> = self.ed.selection().iter().filter_map(|s| if let Sel::Spline(k, id) = s { Some((*k, *id)) } else { None }).collect();
        match self.crossing_from_splines_make(&sels) {
            Ok((n_splines, n_paths, added)) => {
                self.ed.crossing_from_splines = false;
                if let Some(s) = added {
                    self.ed.select(Some(s));
                }
                if let Some(roots) = self.roots.clone() {
                    self.lib.start_scan(&roots);
                }
                self.ed.toast(tr("Crossing made from {n} splines: {m} paths", "Перекрёсток создан из сплайнов ({n}): путей {m}").replace("{n}", &n_splines.to_string()).replace("{m}", &n_paths.to_string()));
            }
            Err(why) => {
                log::info!("crossing from splines: not made: {why}");
                self.ed.error(why);
            }
        }
    }

    fn crossing_from_splines_make(&mut self, sels: &[(TileKey, i64)]) -> Result<(usize, usize, Option<Sel>), String> {
        if sels.is_empty() {
            return Err(tr("Select the splines first", "Сначала выделите сплайны").to_string());
        }
        let Some(roots) = self.roots.clone() else { return Err(tr("Choose the OMSI installation first", "Сначала укажите установку OMSI").to_string()) };
        let map_folder = self.map_folder();
        let (Some(doc), Some(assets)) = (self.ed.doc.as_ref(), self.assets.as_mut()) else { return Err(tr("Open a map first", "Сначала откройте карту").to_string()) };

        // (what is read of the map, and of the types: a type still loading cannot be told)
        let mut models = Vec::new();
        for (k, id) in sels {
            let Some(s) = doc.spline(*k, *id) else { return Err(format!("{}: {k:?} #{id}", tr("a selected spline is gone", "выбранный сплайн исчез"))) };
            let Some(m) = assets.spline(&s.file) else { return Err(tr("The spline types are still loading, try again in a moment", "Типы сплайнов ещё загружаются, повторите чуть позже").to_string()) };
            if !crate::crossing_from_splines::is_candidate(&m.def) {
                return Err(format!("{}: {}", tr("not an AI path spline", "это не сплайн путей ИИ"), s.file));
            }
            log::info!(
                "crossing from splines: selected tile={k:?} id={id} file={} pos={:?} heading={} length={} radius={} grad_start={} grad_end={} delta_h={:?} cant_start={} cant_end={} mirror={}",
                s.file,
                s.pos,
                s.heading,
                s.length,
                s.radius,
                s.grad_start,
                s.grad_end,
                s.delta_h,
                s.cant_start,
                s.cant_end,
                s.mirror
            );
            models.push((omsi_geometry::SplineCurve::from_map(s, tile_origin(*k)).with_sli(&m.def), m, s.mirror));
        }
        let input: Vec<(omsi_geometry::SplineCurve, &omsi_scenery::sli::Spline, bool)> = models.iter().map(|(c, m, mirror)| (*c, &m.def, *mirror)).collect();
        let (org, paths) = crate::crossing_from_splines::convert(&input).map_err(|e| {
            log::info!("crossing from splines: aborted: {e}");
            format!("{}: {e}", tr("The crossing was not made", "Перекрёсток не создан"))
        })?;
        let count = paths.len();

        // the object's file (no mesh, no source: only paths)
        let rel = editable::new_rel(&roots, &map_folder, "Crossing");
        let (dir, stem) = editable::folder_of(&roots, &rel);
        let text = crate::crossing_from_splines::sco_text(&stem, paths);
        let crlf = omsi_cfg::encode_text(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
        let file = dir.join(format!("{stem}.sco"));
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::write(&file, crlf).map_err(|e| format!("{}: {e}", file.display()))?;
        crate::hot::own_change();
        log::info!("crossing from splines: wrote {} ({} bytes)\n{text}", file.display(), text.len());

        // the map: the object in, the splines out, one step of undo
        let Some(doc) = self.ed.doc.as_mut() else { return Err(tr("Open a map first", "Сначала откройте карту").to_string()) };
        let k = crate::doc::tile_of(org.truncate());
        if !doc.tiles.contains_key(&k) {
            let _ = std::fs::remove_file(&file);
            return Err(format!("{}: {:.1}, {:.1}", tr("The map has no tile where the crossing would stand", "На карте нет тайла там, где встал бы перекрёсток"), org.x, org.y));
        }
        self.ed.history.begin(tr("Crossing from AI path splines", "Перекрёсток из сплайнов путей ИИ"));
        self.ed.history.touch_tile(doc, k);
        let id = doc.new_id();
        let tile_org = tile_origin(k);
        let Some(t) = doc.tiles.get_mut(&k) else { return Err("tile".into()) };
        t.tile.objects.push(omsi_map::MapObject { file: rel.clone(), id, pos: [org.x - tile_org.x, org.y - tile_org.y, org.z], rot: [0.0; 3], ..Default::default() });
        t.touch_content();
        log::info!("crossing from splines: new object tile={k:?} id={id} file={rel} world={org:?}");
        for (sk, sid) in sels {
            crate::selection::touch_spline(&mut self.ed.history, doc, *sk, *sid);
            log::info!("crossing from splines: spline deleted tile={sk:?} id={sid}");
            doc.delete_spline(*sk, *sid);
        }
        self.ed.history.commit();
        Ok((sels.len(), count, Some(Sel::Object(k, id))))
    }
}
