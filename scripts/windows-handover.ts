import { mkdir } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { ACCOUNTS_FILE, DATA_DIR } from './launcher-data.ts';
import { INTERFACE_SHOWN, startUntilLogged, until } from './launcher-run.ts';

const SILENT = '/S';
const AS_THE_ELECTRON_UPDATER_DOES = ['--updated', '--force-run'];
const ELECTRON_REMOVED = 'Ancien launcher Electron désinstallé.';
const SHORTCUT = 'Karamon Launcher.lnk';

const [electronSetup, setup] = process.argv.slice(2);
const { LOCALAPPDATA, APPDATA } = process.env;
if (!electronSetup || !setup || !LOCALAPPDATA || !APPDATA) {
  console.error('usage, sous Windows : bun scripts/windows-handover.ts <installeur Electron> <installeur V3>');
  process.exit(1);
}

const electronProgram = join(LOCALAPPDATA, 'Programs', 'karamon-launcher', 'Karamon Launcher.exe');
const program = join(LOCALAPPDATA, 'Karamon Launcher', 'karamon-launcher.exe');
const electronKey = join(APPDATA, 'karamon-launcher', 'Local State');
const shortcuts = [join(homedir(), 'Desktop', SHORTCUT), join(APPDATA, 'Microsoft', 'Windows', 'Start Menu', 'Programs', SHORTCUT)];

function check(expected: boolean, problem: string): void {
  if (!expected) throw new Error(problem);
}

const present = (file: string): Promise<boolean> => Bun.file(file).exists();
const gone = async (file: string): Promise<boolean> => !(await present(file));

async function install(installer: string, args: readonly string[]): Promise<void> {
  const code = await Bun.spawn([resolve(installer), ...args], { stdio: ['ignore', 'inherit', 'inherit'], windowsHide: true }).exited;
  check(code === 0, `${installer} s'est arrêté avec le code ${code}`);
}

async function shortcutTarget(shortcut: string): Promise<string> {
  const read = `(New-Object -ComObject WScript.Shell).CreateShortcut('${shortcut}').TargetPath`;
  const powershell = Bun.spawn(['powershell', '-NoProfile', '-Command', read], { windowsHide: true });
  return (await powershell.stdout.text()).trim();
}

const playerData = {
  [ACCOUNTS_FILE]: '{"accounts":[],"activeId":null}',
  [electronKey]: '{"essai":true}',
};

await install(electronSetup, [SILENT]);
check(await present(electronProgram), `Launcher Electron absent de ${electronProgram}`);
await mkdir(DATA_DIR, { recursive: true });
for (const [file, content] of Object.entries(playerData)) await Bun.write(file, content);

await install(setup, [SILENT, ...AS_THE_ELECTRON_UPDATER_DOES]);
check(await present(program), `Launcher V3 absent de ${program}`);
const launcher = await startUntilLogged(program, [INTERFACE_SHOWN, ELECTRON_REMOVED]);
await until('le programme Electron a disparu', () => gone(electronProgram));

for (const [file, content] of Object.entries(playerData)) check((await Bun.file(file).text()) === content, `${file} a changé`);
for (const shortcut of shortcuts) {
  check(await present(shortcut), `Raccourci disparu : ${shortcut}`);
  const target = await shortcutTarget(shortcut);
  check(target.toLowerCase() === program.toLowerCase(), `${shortcut} ouvre ${target}`);
}

launcher.kill();
await launcher.exited;
await install(join(LOCALAPPDATA, 'Karamon Launcher', 'uninstall.exe'), [SILENT]);
await until('le programme V3 est désinstallé', () => gone(program));
check(await present(ACCOUNTS_FILE), 'La désinstallation a supprimé les comptes');
console.log('✓ La V3 prend la place du launcher Electron et garde les données du joueur.');
process.exit(0);
