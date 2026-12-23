// A redstone signal chain:
//   redstone block -> wire -> repeater -> comparator -> piston -> 2 blocks
//
// In this engine a diode's `facing` points toward its input, so
// `facing=west` passes power from west to east. A piston's `facing` is its
// push direction.
const { World, Renderer, Blocks, lookAt } = oxglt;

const world = new World();

// 11 x 7 platform at y = 0 with a bricks border.
world.fill(-1, 0, -3, 9, 0, 3, Blocks.STONE);
for (let x = -1; x <= 9; x++) {
  world.setBlock(x, 0, -3, Blocks.BRICKS);
  world.setBlock(x, 0, 3, Blocks.BRICKS);
}
for (let z = -3; z <= 3; z++) {
  world.setBlock(-1, 0, z, Blocks.BRICKS);
  world.setBlock(9, 0, z, Blocks.BRICKS);
}

world.setBlock(0, 1, 0, "redstone_block");
world.setBlock(1, 1, 0, "redstone_wire");
world.setBlock(2, 1, 0, "redstone_wire");
world.setBlock(3, 1, 0, "repeater[facing=west,delay=2]");
world.setBlock(4, 1, 0, "comparator[facing=west,mode=compare]");
world.setBlock(5, 1, 0, "piston[facing=east]");
world.setBlock(6, 1, 0, "stone");
world.setBlock(7, 1, 0, "bricks");
world.setBlock(8, 1, 0, "oak_planks");

world.tick(8);
console.log("wire:", world.getBlock(2, 1, 0));
console.log("repeater:", world.getBlock(3, 1, 0));
console.log("comparator:", world.getBlock(4, 1, 0));
console.log("piston:", world.getBlock(5, 1, 0));
console.log("pushed to x=8:", world.getBlock(8, 1, 0));

const renderer = new Renderer();
return renderer.render(world, {
  width: 1280,
  height: 720,
  camera: lookAt([7.8, 5.4, 8.8], [3.5, 1.2, 0], 44),
});
