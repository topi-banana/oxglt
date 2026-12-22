//! Builds a working two-way flying machine, verifies that it flies across its
//! platform, and saves a software-rendered screenshot.
//!
//! Run with a Vanilla-compatible resource pack (client `.jar` or `.zip`):
//!
//! ```sh
//! cargo run -p oxglt-render --example flying_machine -- \
//!     --resource-pack /path/to/client.jar --output screenshots/flying_machine.png
//! ```
//!
//! Without `--resource-pack` (or `OXGLT_RESOURCE_PACK`) the renderer uses its
//! built-in procedural fallback textures.

use std::{env, fs, path::PathBuf, time::Instant};

use oxglt_blocks::piston::{SLIME, piston_state};
use oxglt_blocks::redstone::observer::{observer_facing, observer_powered, observer_state};
use oxglt_core::{
    block::{Block, ConductorArgs},
    cluster::Cluster,
    palette::Palette,
};
use oxglt_render::{Camera, RenderOptions, ResourcePack, ShaderPack, Vec3, render_cluster};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

const SECTIONS: usize = 4;
const STONE: BlockState = BlockState::new(2000);
const OAK_PLANKS: BlockState = BlockState::new(2001);
const BRICKS: BlockState = BlockState::new(2002);

/// First tick at which the engine has completed a full two-block flight step.
const CHECK_TICK: u64 = 20;
/// Default frame: mid-flight, while a piston is extending.
const DEFAULT_CAPTURE_TICK: u64 = 24;
/// Height of the machine's lower layer (one block of air above the floor).
const MACHINE_Y: i32 = 2;

struct SolidBlock;

impl<const N: usize> Block<N> for SolidBlock {
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        true
    }
}

fn palette() -> Palette<'static, SECTIONS> {
    let mut palette = Palette::new();
    oxglt_blocks::register(&mut palette);
    for state in [STONE, OAK_PLANKS, BRICKS] {
        palette.register(state, &SolidBlock);
    }
    palette
}

fn pos(x: i32, y: i32, z: i32) -> BlockPos {
    BlockPos::new(x, y, z)
}

fn set(c: &mut Cluster<'static, SECTIONS>, x: i32, y: i32, z: i32, state: BlockState) {
    c.set_block(pos(x, y, z), state, 3);
}

fn at(c: &Cluster<'static, SECTIONS>, x: i32, y: i32, z: i32) -> BlockState {
    c.get_block_state(pos(x, y, z)).unwrap_or(BlockState::AIR)
}

fn build_world() -> Cluster<'static, SECTIONS> {
    let mut c = Cluster::new(palette());

    // Platform two blocks below the machine, so the slime blocks cannot stick
    // to it while the machine flies along the runway.
    for x in -2..=12 {
        for z in -3..=3 {
            let state = if z == -3 || z == 3 || x == -2 || x == 12 {
                BRICKS
            } else if z == 0 || z == 1 {
                OAK_PLANKS
            } else {
                STONE
            };
            set(&mut c, x, 0, z, state);
        }
    }

    // Two-way engine: two sticky pistons and two slime blocks in a 2x2
    // footprint, with an upward-facing observer on each slime block.
    let y = MACHINE_Y;
    set(&mut c, 0, y, 0, SLIME);
    set(&mut c, 1, y, 0, piston_state(Direction::West, false, true));
    set(&mut c, 0, y, 1, piston_state(Direction::East, false, true));
    set(&mut c, 1, y, 1, SLIME);
    set(&mut c, 0, y + 1, 0, observer_state(Direction::Up, false));
    set(&mut c, 1, y + 1, 1, observer_state(Direction::Up, false));

    // Changing the block above the north-west observer starts the engine.
    set(&mut c, 0, y + 2, 0, OAK_PLANKS);
    set(&mut c, 0, y + 2, 0, BlockState::AIR);
    c
}

/// Checks the engine completed its first flight step at tick 20.
fn verify_flight(c: &Cluster<'static, SECTIONS>) {
    let y = MACHINE_Y;
    assert_eq!(at(c, 2, y, 0), SLIME);
    assert_eq!(at(c, 3, y, 0), piston_state(Direction::West, false, true));
    assert_eq!(at(c, 2, y, 1), piston_state(Direction::East, false, true));
    assert_eq!(at(c, 3, y, 1), SLIME);
    for (x, z) in [(2, 0), (3, 1)] {
        let state = at(c, x, y + 1, z);
        assert_eq!(state, observer_state(Direction::Up, false));
        assert_eq!(observer_facing(state), Direction::Up);
        assert!(!observer_powered(state));
    }
    for x in 0..2 {
        for z in 0..2 {
            for dy in 0..2 {
                assert_eq!(at(c, x, y + dy, z), BlockState::AIR);
            }
        }
    }
}

fn look_at(eye: Vec3, target: Vec3, fov: f32) -> Camera {
    let d = target - eye;
    let yaw = d.x.atan2(-d.z).to_degrees();
    let pitch = d.y.atan2((d.x * d.x + d.z * d.z).sqrt()).to_degrees();
    Camera::from_degrees(eye, yaw, pitch, fov)
}

fn main() {
    let mut resource_pack_path: Option<PathBuf> =
        env::var_os("OXGLT_RESOURCE_PACK").map(PathBuf::from);
    let mut shader_pack_path: Option<PathBuf> = env::var_os("OXGLT_SHADER_PACK").map(PathBuf::from);
    let mut output = PathBuf::from("screenshots/flying_machine.png");
    let mut tick_count: Option<u64> = None;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--resource-pack" => resource_pack_path = args.next().map(PathBuf::from),
            "--shader-pack" => shader_pack_path = args.next().map(PathBuf::from),
            "--output" | "-o" => output = args.next().map(PathBuf::from).expect("output path"),
            "--tick" => tick_count = args.next().and_then(|s| s.parse().ok()),
            other => panic!("unknown argument: {other}"),
        }
    }

    let resource_pack = resource_pack_path.map(|path| {
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        ResourcePack::from_zip_bytes(&bytes).expect("parse resource pack")
    });
    let shader_pack = shader_pack_path.map(|path| {
        let bytes = fs::read(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        let pack = ResourcePack::from_zip_bytes(&bytes).expect("parse shader pack");
        let shader = ShaderPack::from_pack(&pack);
        println!(
            "shader: {} ({}, {} programs, {} warnings)",
            shader.name,
            shader.kind.name(),
            shader.programs.len(),
            shader.warnings.len()
        );
        shader
    });

    let mut cluster = build_world();
    let capture_tick = tick_count.unwrap_or(DEFAULT_CAPTURE_TICK);
    for tick in 1..=capture_tick {
        cluster.tick();
        if tick == CHECK_TICK {
            verify_flight(&cluster);
            println!("flight verified: engine advanced two blocks by tick {CHECK_TICK}");
        }
    }

    let width = 1280;
    let height = 720;
    let camera = look_at(Vec3::new(7.2, 5.0, 7.8), Vec3::new(3.0, 3.4, 1.0), 45.0);
    let render_start = Instant::now();
    let image = render_cluster(
        &cluster,
        &RenderOptions {
            width,
            height,
            camera,
            resource_pack: resource_pack.as_ref(),
            shader: shader_pack.as_ref(),
        },
    );
    let render_elapsed = render_start.elapsed();
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent).ok();
    }
    fs::write(&output, image.encode_png()).expect("write screenshot");
    println!(
        "wrote {} ({width}x{height}, tick {capture_tick}, render {:.3}s)",
        output.display(),
        render_elapsed.as_secs_f64()
    );
}
