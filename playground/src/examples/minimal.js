// Minimal example: build a tiny world and render it with the built-in
// procedural textures. The last rendered image is shown on the right.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();

// A 9 x 9 stone platform with an oak path down the middle.
world.fill(-4, 0, -4, 4, 0, 4, Blocks.STONE);
world.fill(-4, 0, 0, 4, 0, 0, Blocks.OAK_PLANKS);

// A few blocks to look at.
world.setBlock(0, 1, 0, Blocks.SLIME);
world.setBlock(1, 1, 0, Blocks.OAK_PLANKS);
world.setBlock(-1, 1, 0, Blocks.BRICKS);
world.setBlock(0, 1, -2, Blocks.REDSTONE_BLOCK);
world.setBlock(0, 1, 2, Blocks.HONEY);

console.log("Platform centre:", world.getBlock(0, 0, 0));

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([7.5, 5.5, 8.5], [0, 1.2, 0], 48),
});
