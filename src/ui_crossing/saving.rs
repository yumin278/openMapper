//! Saving the crossing: its `.sco` written into the content folder and the map told.

use super::*;

impl CrossingPaths {
    pub(super) fn save(&mut self, ed: &mut Editor, roots: &Roots, assets: &mut Assets, actions: &mut Vec<crate::ui::Action>) {
        let Some(Sel::Object(k, id)) = self.target else { return };
        let Some(sheet) = self.sheet.as_ref() else { return };
        let crossing = sheet.crossing.clone();
        // (the object may not be what this was opened on any more: another map, or an undo that
        // put the original back, which then gets the copy again)
        let now = ed.doc.as_ref().filter(|d| d.dir == self.map_dir).and_then(|d| d.object(k, id)).map(|o| o.file.clone());
        let on_ours = now.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(&self.rel));
        let on_original = now.as_deref().is_some_and(|f| f.eq_ignore_ascii_case(&self.from_rel));
        if !on_ours && !on_original {
            self.message = Some((tr("The map has changed since this was opened: open the object again", "Карта изменилась с момента открытия: откройте объект заново").into(), true));
            return;
        }
        if crossing.helpers.iter().any(|h| h.spline.trim().is_empty()) {
            self.message = Some((tr("A spline helper has no road type: pick one or remove it", "У точки привязки нет типа дороги: выберите его или удалите точку").into(), true));
            return;
        }
        // (a signal the game could not use is not written: nothing goes into either file until
        // every one of them names a light the crossing has and stands at a finite place)
        if let Some(why) = crossing.why_signals_not(&crossing.signals) {
            self.message = Some((why, true));
            return;
        }
        if let Some(why) = crossing.why_template_not() {
            self.message = Some((why, true));
            return;
        }
        let text = sheet.text();
        let config_changed = crossing.signals != self.seen.signals || crossing.rule_template != self.seen.rule_template;
        let old_rel = self.rel.clone();
        let in_place = self.save_mode == SaveMode::InPlace;
        let fresh = !in_place;
        let is_auto_junction = crate::editor::is_own_junction(&self.from_rel);
        let mut created_copy = None;
        let (rel, abs) = if fresh {
            let map = ed.doc.as_ref().map(crate::junction::folder_name).unwrap_or_else(|| "map".into());
            let stem = std::path::Path::new(&self.rel.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "crossing".into());
            match crossing_edit::copy_into(roots, &self.rel, &map, &stem) {
                Ok(copy) => {
                    let a = omsi_cfg::resolve_path(&roots.content, copy.rel());
                    let r = copy.rel().to_string();
                    created_copy = Some(copy);
                    (r, a)
                }
                Err(e) => {
                    self.message = Some((e.to_string(), true));
                    return;
                }
            }
        } else {
            (self.rel.clone(), self.abs.clone())
        };
        // (everything this save writes - the object's own file, the `.bak` kept of it as it
        // stood, and the settings beside it - is one transaction: a save that fails leaves all
        // of them as they were, and nothing is seen as saved)
        let mut ops = Vec::with_capacity(3);
        let keep_bak = in_place && self.copy_from.is_none();
        let force = fresh;
        let sco = match crossing_edit::prepare_sco(&abs, &text, &self.bytes, &crossing, keep_bak, force) {
            Ok(w) => w,
            Err(e) => {
                if let Some(copy) = created_copy {
                    crossing_edit::discard_copy(roots, copy);
                }
                self.message = Some((e.to_string(), true));
                return;
            }
        };
        let sco_written = sco.bytes.is_some();
        let bak_made = sco.bak.is_some();
        ops.extend(sco.ops(&abs));
        // (a copy is a fresh `.sco`, so the settings beside it are written under its own name
        // even when nothing changed here, their `copy` naming the file they came from; the
        // source's settings are left as they were. An object with nothing to say makes no
        // file, and one that has settings keeps them.)
        let config_written = {
            let paths = crossing.paths.len();
            let mut config = crate::crossing_config::CrossingConfig::load(&abs, paths).unwrap_or_default();
            config.copy_from = if fresh { Some(old_rel.clone()) } else { self.copy_from.clone() };
            config.signals = crossing.signals.clone();
            config.rules = crossing.rule_template.clone();
            match crate::crossing_config::prepare(&abs, &config, paths) {
                Ok(prepared) => {
                    if prepared.writes() {
                        prepared.log_before();
                    }
                    ops.extend(prepared.ops());
                    Some(prepared)
                }
                Err(e) => {
                    if let Some(copy) = created_copy {
                        crossing_edit::discard_copy(roots, copy);
                    }
                    self.message = Some((e.to_string(), true));
                    return;
                }
            }
        };
        let config_says_something = config_changed || fresh || self.copy_from.is_some() || !crossing.signals.is_empty() || !crossing.rule_template.is_empty();
        if !ops.is_empty()
            && let Err(e) = crate::doc::safe::commit(&ops)
        {
            if let Some(copy) = created_copy {
                crossing_edit::discard_copy(roots, copy);
            }
            let msg = if in_place {
                format!("{e} {}", tr("Save the crossing as a new file instead", "Сохраните перекрёсток как новый файл"))
            } else {
                e.to_string()
            };
            self.message = Some((msg, true));
            return;
        }
        // (the transaction is the only thing that writes: the logs of it, the note of the
        // backup and the cache all follow a save that came to be)
        if let Some(prepared) = &config_written
            && prepared.writes()
        {
            prepared.log_after();
        }
        if bak_made {
            crossing_edit::baks::note(roots, &crossing_edit::bak_path(&abs));
        }
        if sco_written && let Ok(b) = std::fs::read(&abs) {
            self.bytes = b;
        }
        self.seen = crossing;
        if !in_place || !ops.is_empty() {
            // (a copy was made, or files were written: what the content folder holds changed)
            crate::hot::own_change();
        }
        let repointed = fresh || !on_ours;
        if in_place {
            // (`copied` stays as it was: the file is the object's own, not a copy the editor
            // made, and "As a new file" must still make one rather than write over it)
            if sco_written {
                // (the GPU model too, and only that one: the catalogue is not read again)
                // (the model forgotten and read again, so what the map draws is what was written)
                assets.forget_object_model(&self.rel);
                let _ = assets.object(&self.rel);
            }
            self.message = Some((tr("Saved", "Сохранено").into(), false));
        } else {
            // (the settings the copy carries name where it came from; the next save writes it
            // in place, `.bak` and all, because a copy is one with a source)
            self.copy_from = Some(old_rel.clone());
            self.rel = rel.clone();
            self.abs = abs.clone();
            if sco_written {
                assets.forget_object_model(&rel);
                let _ = assets.object(&rel);
            }
            if repointed {
                ed.set_object_file(k, id, &rel);
            }
            if is_auto_junction {
                ed.clear_junction_state(id);
            }
            let new_name = std::path::Path::new(&self.rel.replace('\\', "/")).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| self.rel.clone());
            let msg = tr("Saved as a copy to {name}; future saves will write into this copy", "Сохранено как копия в {name}; последующие сохранения будут записываться в эту копию").replace("{name}", &new_name);
            self.message = Some((msg, false));
            log::info!("Crossing re-bound to new copy '{new_name}': future saves will write to this copy");
        }
        // (the map's object names what was written; nothing of the map's own is cached for this)
        actions.push(crate::ui::Action::CrossingSaved(self.rel.clone()));

        let sco_log = if sco_written {
            format!("written to {}", abs.display())
        } else {
            "skipped (content unchanged)".into()
        };
        let bak_log = if bak_made {
            format!("written to {}", crossing_edit::bak_path(&abs).display())
        } else if !keep_bak {
            "skipped (copy mode or openMapper copy)".into()
        } else {
            "skipped (bak already exists)".into()
        };
        let settings_log = match &config_written {
            Some(p) if !p.writes() => "skipped (nothing to write)".to_string(),
            Some(p) if p.path.exists() => format!("written to {}", p.path.display()),
            Some(p) => format!("removed {}", p.path.display()),
            None => "skipped (no settings)".to_string(),
        };
        let cleared_state = if fresh && is_auto_junction {
            "junction_options, pending_options, pending_arms, pending_rebuild, road_plates"
        } else {
            "none"
        };
        log::info!(
            "Crossing save: mode={:?}, copied={}, fresh={}, auto_junction={}, from_rel='{}', old_rel='{}', final_rel='{}', target_path='{}', sco={}, bak={}, settings={} (changed={config_changed}, says something={config_says_something}), copy_from={:?}, repointed={}, cleared_auto_state={}",
            self.save_mode,
            self.copy_from.is_some(),
            fresh,
            is_auto_junction,
            self.from_rel,
            old_rel,
            rel,
            abs.display(),
            sco_log,
            bak_log,
            settings_log,
            self.copy_from,
            repointed,
            cleared_state
        );
    }
}
