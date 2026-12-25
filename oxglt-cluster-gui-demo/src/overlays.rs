//! egui overlay windows: pause menu, creative/operations inventory, resource
//! pack manager and the controls/help screen.

use std::path::PathBuf;

use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontId, RichText, ScrollArea, Sense, Stroke, StrokeKind,
    Ui, Vec2, vec2,
};

use crate::{
    app::{DemoApp, UiMode},
    blocks::BlockKind,
    render::scene::paint_item_icon,
};

impl DemoApp {
    pub fn show_overlays(&mut self, ctx: &egui::Context) {
        match self.mode {
            UiMode::Playing => {}
            UiMode::Pause => self.pause_window(ctx),
            UiMode::Inventory => self.inventory_window(ctx),
            UiMode::ResourcePacks => self.resource_pack_window(ctx),
            UiMode::Help => self.help_window(ctx),
        }
    }

    fn pause_window(&mut self, ctx: &egui::Context) {
        #[derive(Clone, Copy, PartialEq)]
        enum Action {
            None,
            Resume,
            Inventory,
            Packs,
            Help,
            Reset,
            Quit,
        }
        let mut action = Action::None;
        egui::Window::new("Game Paused")
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .default_width(340.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.label(
                    RichText::new("oxglt cluster client — demo world")
                        .size(13.0)
                        .color(Color32::from_rgb(180, 188, 200)),
                );
                ui.label(
                    RichText::new(format!(
                        "t={}  pending={}  chunks={}  pack={}",
                        self.cluster.game_time(),
                        self.cluster.pending_block_ticks(),
                        self.cluster.chunk_count(),
                        self.pack_status.name
                    ))
                    .size(12.0)
                    .color(Color32::from_rgb(150, 160, 175)),
                );
                ui.add_space(10.0);
                if menu_button(ui, "Back to Game").clicked() {
                    action = Action::Resume;
                }
                if menu_button(ui, "Cluster Operations / Inventory  [E]").clicked() {
                    action = Action::Inventory;
                }
                if menu_button(ui, "Resource Packs...  [O]").clicked() {
                    action = Action::Packs;
                }
                if menu_button(ui, "Controls & Help  [?]").clicked() {
                    action = Action::Help;
                }
                if menu_button(ui, "Reset World  [Ctrl+R]").clicked() {
                    action = Action::Reset;
                }
                if menu_button(ui, "Quit").clicked() {
                    action = Action::Quit;
                }
                ui.add_space(4.0);
            });
        match action {
            Action::None => {}
            Action::Resume => self.mode = UiMode::Playing,
            Action::Inventory => self.mode = UiMode::Inventory,
            Action::Packs => {
                self.rescan_packs();
                self.mode = UiMode::ResourcePacks;
            }
            Action::Help => self.mode = UiMode::Help,
            Action::Reset => self.reset_world(),
            Action::Quit => self.quit = true,
        }
    }

    fn inventory_window(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut switch_to_packs = false;
        let mut selected_click: Option<usize> = None;
        let mut play_clicked = false;
        let mut step1 = false;
        let mut step20 = false;
        let mut settle = false;
        let mut speed_delta = 0i32;
        let mut reset = false;
        let mut new_tps = self.tps;

        egui::Window::new("Cluster Operations — Creative Inventory")
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .default_width(720.0)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!(
                        "Held: {}   •   1-9 / 0 / Y U I J / scroll / click an item to select",
                        self.selected_kind().name()
                    ))
                    .size(13.0)
                    .color(Color32::from_rgb(195, 202, 214)),
                );
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
                    for (i, kind) in BlockKind::ALL.iter().enumerate() {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::splat(48.0), Sense::click());
                        let selected = i == self.selected_slot;
                        let fill = if selected {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 48)
                        } else if resp.hovered() {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 28)
                        } else {
                            Color32::from_rgba_unmultiplied(255, 255, 255, 12)
                        };
                        ui.painter().rect_filled(rect, CornerRadius::same(3), fill);
                        ui.painter().rect_stroke(
                            rect,
                            CornerRadius::same(3),
                            Stroke::new(
                                if selected { 2.5 } else { 1.0 },
                                if selected {
                                    Color32::WHITE
                                } else {
                                    Color32::from_white_alpha(45)
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        paint_item_icon(ui.painter(), rect.shrink(4.0), &self.scene, *kind);
                        ui.painter().text(
                            rect.left_top() + vec2(3.0, 1.0),
                            Align2::LEFT_TOP,
                            kind.key().to_string(),
                            FontId::monospace(9.0),
                            Color32::from_white_alpha(140),
                        );
                        if resp.clicked() {
                            selected_click = Some(i);
                        }
                        let _ = resp.on_hover_text(kind.name());
                    }
                });
                ui.add_space(8.0);
                ui.separator();
                ui.label(RichText::new("Simulation").strong().size(14.0));
                ui.horizontal(|ui| {
                    if ui
                        .button(if self.playing {
                            "Pause [P]"
                        } else {
                            "Play [P]"
                        })
                        .clicked()
                    {
                        play_clicked = true;
                    }
                    if ui.button("Step 1 tick [.]").clicked() {
                        step1 = true;
                    }
                    if ui.button("Step 20 [T]").clicked() {
                        step20 = true;
                    }
                    if ui.button("Settle [F]").clicked() {
                        settle = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Auto-tick speed:");
                    if ui.button("-").clicked() {
                        speed_delta -= 1;
                    }
                    ui.label(format!("{} tps", new_tps));
                    if ui.button("+").clicked() {
                        speed_delta += 1;
                    }
                    ui.add(egui::Slider::new(&mut new_tps, 1..=120).show_value(false));
                });
                ui.label(
                    RichText::new(format!(
                        "game time {}  •  pending ticks {}  •  chunks {}  •  {}",
                        self.cluster.game_time(),
                        self.cluster.pending_block_ticks(),
                        self.cluster.chunk_count(),
                        if self.playing { "playing" } else { "paused" }
                    ))
                    .size(12.0)
                    .color(Color32::from_rgb(165, 176, 194)),
                );
                if let Some(hit) = self.target {
                    let state = self
                        .cluster
                        .get_block_state(hit.pos)
                        .unwrap_or(oxglt_util::blockstate::BlockState::AIR);
                    if state != oxglt_util::blockstate::BlockState::AIR {
                        let props = crate::blocks::describe_state(state).join(", ");
                        ui.label(
                            RichText::new(format!(
                                "Target: {} ({}, {}, {}) — {}",
                                crate::blocks::block_name(state),
                                hit.pos.x(),
                                hit.pos.y(),
                                hit.pos.z(),
                                props
                            ))
                            .size(12.0)
                            .color(Color32::from_rgb(165, 176, 194)),
                        );
                    }
                }
                ui.add_space(6.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button("Resource Packs...").clicked() {
                        switch_to_packs = true;
                    }
                    if ui.button("Reset World").clicked() {
                        reset = true;
                    }
                    if ui.button("Done [E / Esc]").clicked() {
                        close = true;
                    }
                });
                ui.add_space(2.0);
            });

        if let Some(i) = selected_click {
            self.select_slot(i);
            self.name_timer = 2.0;
        }
        if play_clicked {
            self.toggle_play();
        }
        if step1 {
            self.tick(1);
        }
        if step20 {
            self.tick(20);
            self.log("advanced 20 ticks");
        }
        if settle {
            self.settle();
        }
        if speed_delta != 0 {
            self.adjust_speed(speed_delta);
        }
        if new_tps != self.tps {
            self.tps = new_tps.clamp(1, 120);
            self.log(format!("speed: {} tps", self.tps));
        }
        if reset {
            self.reset_world();
        }
        if switch_to_packs {
            self.rescan_packs();
            self.mode = UiMode::ResourcePacks;
        } else if close {
            self.mode = UiMode::Playing;
        }
    }

    fn resource_pack_window(&mut self, ctx: &egui::Context) {
        let mut load_path: Option<PathBuf> = None;
        let mut use_fallback = false;
        let mut close = false;
        let mut refresh = false;

        let candidates = self.discovered_packs.clone();
        egui::Window::new("Resource Packs")
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                let pack = &self.pack_status;
                ui.label(RichText::new(format!("Active: {}", pack.name)).strong().size(15.0));
                if !pack.description.is_empty() {
                    ui.label(
                        RichText::new(&pack.description)
                            .size(12.0)
                            .color(Color32::from_rgb(180, 188, 200)),
                    );
                }
                ui.label(
                    RichText::new(format!(
                        "{}  •  {}  •  {} textures from pack, {} fallback",
                        pack.format, pack.origin, pack.packed_textures, pack.fallback_textures
                    ))
                    .size(12.0)
                    .color(Color32::from_rgb(155, 166, 182)),
                );
                if !pack.missing_models.is_empty() {
                    ui.label(
                        RichText::new(format!(
                            "missing models: {}",
                            pack.missing_models.join(", ")
                        ))
                        .size(11.0)
                        .color(Color32::from_rgb(255, 170, 110)),
                    );
                }
                for err in &pack.errors {
                    ui.label(
                        RichText::new(format!("texture error: {err}"))
                            .size(11.0)
                            .color(Color32::from_rgb(255, 130, 130)),
                    );
                }
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "Vanilla-compatible resource packs (folder, .zip) and Minecraft client jars (.jar) are supported. Drop a pack onto the window to load it.",
                    )
                    .size(12.0)
                    .color(Color32::from_rgb(175, 184, 198)),
                );
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label("Path:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.pack_path_input)
                            .desired_width(400.0)
                            .hint_text("/path/to/resourcepack or .zip/.jar"),
                    );
                    if ui.button("Load").clicked() {
                        let trimmed = self.pack_path_input.trim();
                        if !trimmed.is_empty() {
                            load_path = Some(PathBuf::from(trimmed));
                        }
                    }
                });
                if let Some(err) = &self.pack_error {
                    ui.label(
                        RichText::new(format!("Last load failed: {err}"))
                            .size(12.0)
                            .color(Color32::from_rgb(255, 130, 130)),
                    );
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.button("Use Built-in Fallback Textures").clicked() {
                        use_fallback = true;
                    }
                    if ui.button("Rescan Packs").clicked() {
                        refresh = true;
                    }
                    if ui.button("Close [O / Esc]").clicked() {
                        close = true;
                    }
                });
                ui.add_space(6.0);
                ui.separator();
                ui.label(RichText::new(format!("Detected packs ({})", candidates.len())).strong());
                if candidates.is_empty() {
                    ui.label(
                        RichText::new(
                            "No packs found in ./resourcepacks, ~/.minecraft/resourcepacks or installed client jars.",
                        )
                        .size(12.0)
                        .color(Color32::from_rgb(160, 170, 185)),
                    );
                } else {
                    ScrollArea::vertical()
                        .max_height(210.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            for cand in &candidates {
                                ui.horizontal(|ui| {
                                    let active = self
                                        .resource_pack
                                        .as_ref()
                                        .is_some_and(|p| p.origin == cand.path)
                                        || self
                                            .resource_pack
                                            .as_ref()
                                            .is_some_and(|p| {
                                                p.origin.file_name() == cand.path.file_name()
                                            });
                                    let label = format!(
                                        "{}  [{}]  —  {}",
                                        cand.name, cand.source, cand.detail
                                    );
                                    if ui
                                        .add_enabled(!active, egui::Button::new(label))
                                        .clicked()
                                    {
                                        load_path = Some(cand.path.clone());
                                    }
                                    if active {
                                        ui.label(
                                            RichText::new("active")
                                                .size(11.0)
                                                .color(Color32::from_rgb(140, 230, 160)),
                                        );
                                    }
                                    let _ = ui.small(cand.path.display().to_string());
                                });
                            }
                        });
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(match &self.resource_pack {
                        Some(pack) if pack.is_jar => {
                            "Vanilla client jar loaded: block models fall back to built-in vanilla geometry, textures come from the jar."
                        }
                        Some(_) => {
                            "Resource pack loaded: textures and model JSON overrides are read using the vanilla assets/ layout."
                        }
                        None => {
                            "Fallback textures are generated procedurally. Load a vanilla-compatible pack to show real block textures."
                        }
                    })
                    .size(12.0)
                    .color(Color32::from_rgb(175, 184, 198)),
                );
            });

        if let Some(path) = load_path {
            self.pack_path_input = path.display().to_string();
            self.pending_pack = Some(Some(path));
        }
        if use_fallback {
            self.pending_pack = Some(None);
        }
        if refresh {
            self.rescan_packs();
        }
        if close {
            self.mode = UiMode::Playing;
        }
    }

    fn help_window(&mut self, ctx: &egui::Context) {
        let mut close = false;
        egui::Window::new("Controls & Help")
            .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                let sections: [(&str, &[&str]); 6] = [
                    (
                        "Movement (Minecraft controls)",
                        &[
                            "W A S D / arrows   walk",
                            "Mouse              look around (cursor captured)",
                            "Space              jump / fly up; double-tap toggles creative fly",
                            "Shift              sneak / fly down",
                            "Ctrl               sprint (while moving forward)",
                        ],
                    ),
                    (
                        "Blocks (vanilla interaction)",
                        &[
                            "Left click         break targeted block (hold to repeat)",
                            "Right click        place selected block / use component",
                            "Right click        cycle repeater delay, toggle comparator mode",
                            "Middle click       pick targeted block into the hotbar",
                            "1-9 / 0 / Y U I J / mouse wheel  select hotbar slot",
                            "Torch on a side    automatically places a wall torch",
                            "Observer faces the player when placed; repeaters face away",
                            "Pistons face the clicked face; power them with redstone",
                            "Slime and honey blocks drag adjacent blocks when pushed",
                        ],
                    ),
                    (
                        "Cluster simulation",
                        &[
                            "P                  play / pause auto-tick",
                            "t / T / .          step 1 game tick",
                            "Shift+T            step 20 game ticks",
                            "F                  settle until no pending ticks/events/entities",
                            "+ / -              auto-tick speed (1-120 tps)",
                            "Ctrl+R             reset world and regenerate the floor",
                        ],
                    ),
                    (
                        "Interface",
                        &[
                            "E                  cluster operations / creative inventory",
                            "H                  toggle block inspector tooltip",
                            "F3                 toggle debug overlay",
                            "O                  resource packs manager",
                            "Esc                pause menu / release mouse",
                        ],
                    ),
                    (
                        "Resource packs",
                        &[
                            "Standard vanilla layout: pack.mcmeta + assets/minecraft/textures/block/*.png",
                            "Model overrides in assets/minecraft/models/block/*.json are parsed",
                            "Folders, .zip packs and Minecraft client .jar files are accepted",
                            "Drop a pack onto the window or pass --resource-pack <path>",
                        ],
                    ),
                    (
                        "HUD legend",
                        &[
                            "Block tooltip: state properties, neighbor signal and pending tick",
                            "Pending/due ticks are shown in the block tooltip and F3 overlay",
                            "Wire tint brightens with power 0 -> 15 like vanilla redstone dust",
                        ],
                    ),
                ];
                ScrollArea::vertical().max_height(520.0).show(ui, |ui| {
                    for (title, lines) in sections {
                        ui.label(RichText::new(title).strong().size(14.0));
                        for line in lines {
                            ui.label(
                                RichText::new(format!("  {line}"))
                                    .size(12.5)
                                    .color(Color32::from_rgb(190, 198, 212)),
                            );
                        }
                        ui.add_space(6.0);
                    }
                });
                ui.separator();
                if menu_button(ui, "Close [Esc]").clicked() {
                    close = true;
                }
            });
        if close {
            self.mode = UiMode::Playing;
        }
    }
}

fn menu_button(ui: &mut Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(label).size(14.0))
            .min_size(vec2(300.0, 30.0))
            .fill(Color32::from_rgb(66, 70, 80)),
    )
}

#[cfg(test)]
mod tests;
