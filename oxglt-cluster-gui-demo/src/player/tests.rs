use super::*;
use crate::blocks::{STONE, block_name, palette};

fn floor_cluster() -> Cluster<'static, SECTIONS> {
    let mut cluster = Cluster::new(palette());
    for x in -8..8 {
        for z in -8..8 {
            cluster.set_block_state(BlockPos::new(x, 0, z), STONE);
        }
    }
    cluster
}

fn place_stone(cluster: &mut Cluster<'static, SECTIONS>, x: i32, y: i32, z: i32) {
    let pos = BlockPos::new(x, y, z);
    cluster.set_block_state(pos, STONE);
    assert_eq!(block_name(cluster.get_block_state(pos).unwrap()), "Stone");
}

#[test]
fn raycast_downwards_hits_floor_top_face() {
    let cluster = floor_cluster();
    let hit = raycast(
        &cluster,
        Vec3::new(0.5, 2.62, 0.5),
        Vec3::new(0.0, -1.0, 0.0),
        6.0,
    )
    .unwrap();
    assert_eq!(hit.pos, BlockPos::new(0, 0, 0));
    assert_eq!(hit.face, Direction::Up);
    assert!((hit.distance - 1.62).abs() < 1e-4);
}

#[test]
fn raycast_horizontal_reports_entered_face() {
    let mut cluster = floor_cluster();
    place_stone(&mut cluster, 3, 1, 0);
    let hit = raycast(
        &cluster,
        Vec3::new(0.5, 1.6, 0.5),
        Vec3::new(1.0, 0.0, 0.0),
        10.0,
    )
    .unwrap();
    assert_eq!(hit.pos, BlockPos::new(3, 1, 0));
    assert_eq!(hit.face, Direction::West);
    assert!((hit.distance - 2.5).abs() < 1e-4);

    let hit = raycast(
        &cluster,
        Vec3::new(0.5, 1.6, 0.5),
        Vec3::new(0.0, 0.0, 1.0),
        2.0,
    );
    assert!(hit.is_none(), "nothing in +Z and out of range");
}

#[test]
fn raycast_respects_max_distance_and_starting_block() {
    let cluster = floor_cluster();
    assert!(
        raycast(
            &cluster,
            Vec3::new(0.5, 2.62, 0.5),
            Vec3::new(0.0, -1.0, 0.0),
            1.0
        )
        .is_none()
    );
    let hit = raycast(
        &cluster,
        Vec3::new(0.5, 0.5, 0.5),
        Vec3::new(0.0, -1.0, 0.0),
        1.0,
    )
    .unwrap();
    assert_eq!(hit.pos, BlockPos::new(0, 0, 0));
    assert_eq!(hit.distance, 0.0);
    assert_eq!(hit.face, Direction::Up);
}

#[test]
fn player_stands_on_floor_and_lands_after_falling() {
    let cluster = floor_cluster();
    let mut player = Player::new();
    assert_eq!(player.pos.y, 1.0);
    for _ in 0..30 {
        player.update(1.0 / 60.0, &MoveInput::default(), &cluster);
    }
    assert!((player.pos.y - 1.0).abs() < 1e-3);
    assert!(player.on_ground);
    assert!(!player.flying);

    player.pos = Vec3::new(0.5, 4.0, 0.5);
    player.on_ground = false;
    for _ in 0..240 {
        player.update(1.0 / 60.0, &MoveInput::default(), &cluster);
    }
    assert!((player.pos.y - 1.0).abs() < 1e-2, "y={}", player.pos.y);
    assert!(player.on_ground);
}

#[test]
fn walking_forward_moves_north_and_collides_with_wall() {
    let mut cluster = floor_cluster();
    place_stone(&mut cluster, 0, 1, -2);
    place_stone(&mut cluster, 0, 2, -2);
    place_stone(&mut cluster, 1, 1, -2);
    place_stone(&mut cluster, -1, 1, -2);
    let mut player = Player::new();
    player.yaw = 0.0; // north (-Z)
    let input = MoveInput {
        forward: 1.0,
        ..Default::default()
    };
    for _ in 0..120 {
        player.update(1.0 / 60.0, &input, &cluster);
    }
    // Wall south face is at z = -1; player half width 0.3 stops at -0.7.
    assert!(player.pos.z > -0.72, "z={}", player.pos.z);
    assert!(player.pos.z < -0.68, "z={}", player.pos.z);
    assert!((player.pos.x - 0.5).abs() < 1e-3);
}

#[test]
fn strafing_right_moves_east_when_looking_north() {
    let cluster = floor_cluster();
    let mut player = Player::new();
    player.yaw = 0.0;
    let input = MoveInput {
        strafe: 1.0,
        ..Default::default()
    };
    for _ in 0..30 {
        player.update(1.0 / 60.0, &input, &cluster);
    }
    assert!(player.pos.x > 0.7, "x={}", player.pos.x);
    assert!((player.pos.z - 0.5).abs() < 1e-3);
}

#[test]
fn jumping_leaves_ground_and_returns() {
    let cluster = floor_cluster();
    let mut player = Player::new();
    let jump = MoveInput {
        jump: true,
        ..Default::default()
    };
    player.update(1.0 / 60.0, &jump, &cluster);
    assert!(player.vel.y > 0.0 || player.pos.y > 1.0);
    let mut max_y = player.pos.y;
    for _ in 0..120 {
        player.update(1.0 / 60.0, &MoveInput::default(), &cluster);
        max_y = max_y.max(player.pos.y);
    }
    assert!(max_y > 2.0, "jump height max_y={max_y}");
    assert!((player.pos.y - 1.0).abs() < 1e-2);
    assert!(player.on_ground);
}

#[test]
fn flying_moves_vertically_without_gravity() {
    let cluster = floor_cluster();
    let mut player = Player::new();
    player.flying = true;
    player.on_ground = false;
    let input = MoveInput {
        jump: true,
        ..Default::default()
    };
    for _ in 0..30 {
        player.update(1.0 / 60.0, &input, &cluster);
    }
    assert!(player.pos.y > 2.0, "y={}", player.pos.y);
    let descend = MoveInput {
        sneak: true,
        ..Default::default()
    };
    for _ in 0..120 {
        player.update(1.0 / 60.0, &descend, &cluster);
    }
    assert!((player.pos.y - 1.0).abs() < 0.05, "y={}", player.pos.y);
}

#[test]
fn look_direction_and_component_facing_follow_minecraft_conventions() {
    let mut player = Player::new();
    player.yaw = 0.0;
    player.pitch = 0.0;
    assert_eq!(
        crate::render::math::horizontal_facing(player.yaw),
        Direction::North
    );
    assert_eq!(component_facing(player.yaw), Direction::South);
    assert!(player.look_dir().z < -0.99);

    player.yaw = std::f32::consts::FRAC_PI_2; // east (+X)
    assert_eq!(
        crate::render::math::horizontal_facing(player.yaw),
        Direction::East
    );
    assert_eq!(component_facing(player.yaw), Direction::West);
    assert!(player.look_dir().x > 0.99);

    player.add_look(100.0, -50.0, 0.002);
    assert!(player.yaw > std::f32::consts::FRAC_PI_2);
    assert!(player.pitch > 0.0);
    // Pitch clamps to just under +/- 90 degrees.
    player.add_look(0.0, -100_000.0, 0.01);
    assert!(player.pitch <= 89.0_f32.to_radians() + 1e-5);
    player.add_look(0.0, 100_000.0, 0.01);
    assert!(player.pitch >= -89.0_f32.to_radians() - 1e-5);
}

#[test]
fn respawn_returns_to_spawn_with_zero_velocity() {
    let mut player = Player::new();
    player.pos = Vec3::new(30.0, -100.0, 30.0);
    player.vel = Vec3::new(1.0, -5.0, 2.0);
    player.respawn();
    assert_eq!(player.pos, Vec3::new(0.5, 1.0, 0.5));
    assert_eq!(player.vel, Vec3::ZERO);
    assert!(player.on_ground);
}
