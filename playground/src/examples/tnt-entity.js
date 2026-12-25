// Primed TNT entity: a redstone block next to TNT consumes the block and
// spawns a live entity. `world.entities` returns plain objects you can log.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();
world.fill(-4, 0, -4, 4, 0, 4, Blocks.STONE);

// Place TNT first, then power it from the side.
world.setBlock(0, 1, 0, "tnt");
world.setBlock(1, 1, 0, "redstone_block");
console.log("primed:", world.entities);

// Ticking decrements the fuse; the entity still renders until it explodes.
world.tick(10);
console.log("after 10 ticks:", world.entities);

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([5, 4, 7], [0.5, 1.5, 0.5], 45),
});
