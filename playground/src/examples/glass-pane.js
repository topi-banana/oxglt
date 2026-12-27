// Glass panes: connected multipart geometry, translucent rendering, a
// waterlogged pane and non-conductive redstone behavior.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();

// 13 x 9 stone platform with a bricks border.
world.fill(-6, 0, -4, 6, 0, 4, Blocks.STONE);
for (let x = -6; x <= 6; x++) {
  world.setBlock(x, 0, -4, Blocks.BRICKS);
  world.setBlock(x, 0, 4, Blocks.BRICKS);
}
for (let z = -4; z <= 4; z++) {
  world.setBlock(-6, 0, z, Blocks.BRICKS);
  world.setBlock(6, 0, z, Blocks.BRICKS);
}

// A connected glass-pane screen. The pane states update their north / east /
// south / west arms as neighbours are placed.
for (let x = -3; x <= 3; x++) world.setBlock(x, 1, -1, "glass_pane");
for (let x = -2; x <= 2; x++) world.setBlock(x, 2, -1, "glass_pane");
world.setBlock(0, 3, -1, "glass_pane[waterlogged=true]");

// Sturdy pillars at both ends connect to the end panes.
for (let y = 1; y <= 2; y++) {
  world.setBlock(-4, y, -1, "bricks");
  world.setBlock(4, y, -1, "bricks");
}

// A bricks block behind the centre adds a perpendicular pane arm; seeing it
// through the pane also shows the transparency.
for (let y = 1; y <= 3; y++) world.setBlock(0, y, -2, "bricks");

// Redstone block -> glass pane -> redstone wire. The pane is not a redstone
// conductor, so the wire stays unpowered.
world.setBlock(3, 1, 1, "redstone_block");
world.setBlock(2, 1, 1, "glass_pane");
world.setBlock(1, 1, 1, "redstone_wire");

world.tick(4);
console.log("connected pane:", world.getBlock(0, 1, -1));
console.log("waterlogged pane:", world.getBlock(0, 3, -1));
console.log("wire behind pane:", world.getBlock(1, 1, 1));

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([8.5, 6.0, 10.5], [0, 1.8, -0.5], 42),
});
