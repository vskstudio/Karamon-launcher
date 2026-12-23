import { join } from 'node:path';
import pngToIco from 'png-to-ico';

const ASSETS = join(import.meta.dirname, '..', 'assets');

await Bun.write(join(ASSETS, 'icon.ico'), await pngToIco(join(ASSETS, 'icon.png')));
console.log('icon.ico généré.');
