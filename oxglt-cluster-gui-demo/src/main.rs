//! oxglt-cluster-gui-demo: a Minecraft-like egui client demo for the oxglt
//! redstone cluster engine.

mod app;
mod blocks;
mod overlays;
mod player;
mod render;
mod resource_pack;
mod texture;
mod wsl_cursor;

use std::path::PathBuf;

use clap::Parser;
use eframe::egui;

use app::{Config, DemoApp};

#[derive(Parser)]
#[command(
    name = "oxglt-cluster-gui-demo",
    version,
    about = "Minecraft-like egui demo for operating an oxglt redstone cluster"
)]
struct Args {
    /// Resource pack directory, .zip or Minecraft .jar. Vanilla-compatible
    /// layout (pack.mcmeta + assets/minecraft/...).
    #[arg(long, value_name = "PATH")]
    resource_pack: Option<PathBuf>,

    /// Auto-tick speed in ticks per second (1-120).
    #[arg(long, default_value_t = 10, value_parser = clap::value_parser!(u32).range(1..=120))]
    tps: u32,

    /// Start with auto-tick playing.
    #[arg(long)]
    play: bool,

    /// Start without the 32x32 solid floor at y=0.
    #[arg(long)]
    no_floor: bool,
}

fn main() -> eframe::Result {
    let args = Args::parse();
    let config = Config {
        resource_pack: args.resource_pack,
        tps: args.tps,
        play: args.play,
        floor: !args.no_floor,
        auto_discover: true,
    };

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("oxglt cluster client")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([800.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "oxglt cluster client",
        native_options,
        Box::new(move |cc| Ok(Box::new(DemoApp::new(cc, config.clone())))),
    )
}
