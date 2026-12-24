import blockGallery from './examples/block-gallery.js?raw';
import flyingMachine from './examples/flying-machine.js?raw';
import minimal from './examples/minimal.js?raw';
import redstoneLine from './examples/redstone-line.js?raw';
import slimePusher from './examples/slime-pusher.js?raw';
import tntDuper from './examples/tnt-duper.js?raw';

export interface Example {
  id: string;
  title: string;
  description: string;
  code: string;
}

export const examples: Example[] = [
  {
    id: 'flying-machine',
    title: 'Flying machine',
    description: 'Sticky pistons, slime blocks and observers in a two-way engine.',
    code: flyingMachine,
  },
  {
    id: 'slime-pusher',
    title: 'Slime & honey pusher',
    description: 'Two sticky pistons push slime and honey blocks with attached blocks.',
    code: slimePusher,
  },
  {
    id: 'redstone-line',
    title: 'Redstone circuit',
    description: 'Wire, repeater, comparator and piston reacting to a redstone block.',
    code: redstoneLine,
  },
  {
    id: 'tnt-duper',
    title: 'TNT duper',
    description: 'Sticky piston, note block and observers priming TNT while keeping the block.',
    code: tntDuper,
  },
  {
    id: 'block-gallery',
    title: 'Block gallery',
    description: 'Every block type the renderer knows, laid out on one platform.',
    code: blockGallery,
  },
  {
    id: 'minimal',
    title: 'Minimal scene',
    description: 'A tiny world to start from.',
    code: minimal,
  },
];
