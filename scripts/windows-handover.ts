import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { Paths } from '../src/main/shared/Paths.ts';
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
const { dataDir, accountsFile } = Paths.default();
const electronKey = join(APPDATA, 'karamon-launcher', 'Local State');
const shortcuts = [join(homedir(), 'Desktop', SHORTCUT), join(APPDATA, 'Microsoft', 'Windows', 'Start Menu', 'Programs', SHORTCUT)];

function run(installer: string, args: readonly string[]): void {
  execFileSync(resolve(installer), args, { stdio: 'inherit', windowsHide: true });
}

function shortcutTarget(shortcut: string): string {
  const read = `(New-Object -ComObject WScript.Shell).CreateShortcut('${shortcut}').TargetPath`;
  return execFileSync('powershell', ['-NoProfile', '-Command', read], { encoding: 'utf8', windowsHide: true }).trim();
}

const playerData = {
  [accountsFile]: '{"accounts":[],"activeId":null}',
  [electronKey]: '{"essai":true}',
};

run(electronSetup, [SILENT]);
assert.ok(existsSync(electronProgram), `Launcher Electron absent de ${electronProgram}`);
mkdirSync(dataDir, { recursive: true });
mkdirSync(join(APPDATA, 'karamon-launcher'), { recursive: true });
for (const [file, content] of Object.entries(playerData)) writeFileSync(file, content);

run(setup, [SILENT, ...AS_THE_ELECTRON_UPDATER_DOES]);
assert.ok(existsSync(program), `Launcher V3 absent de ${program}`);
const launcher = await startUntilLogged(program, [INTERFACE_SHOWN, ELECTRON_REMOVED]);
await until('le programme Electron a disparu', () => !existsSync(electronProgram));

for (const [file, content] of Object.entries(playerData)) assert.equal(readFileSync(file, 'utf8'), content, file);
const kept = shortcuts.filter((shortcut) => existsSync(shortcut));
assert.equal(kept.length, shortcuts.length, `Raccourcis restants : ${kept.join(', ')}`);
for (const shortcut of kept) assert.equal(shortcutTarget(shortcut).toLowerCase(), program.toLowerCase(), shortcut);

launcher.kill();
await until('le launcher est fermé', () => launcher.exitCode !== null || launcher.signalCode !== null);
run(join(LOCALAPPDATA, 'Karamon Launcher', 'uninstall.exe'), [SILENT]);
await until('le programme V3 est désinstallé', () => !existsSync(program));
assert.ok(existsSync(accountsFile), 'La désinstallation a supprimé les comptes');
console.log('✓ La V3 prend la place du launcher Electron et garde les données du joueur.');
process.exit(0);
