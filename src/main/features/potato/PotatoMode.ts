import fs from 'node:fs';
import path from 'node:path';
import { writeFileAtomic } from '../../shared/AtomicWrite.ts';
import type { GameInstance } from '../../shared/GameInstance.ts';
import {
  GRAPHICS_PRESET_LABELS,
  isGraphicsPreset,
  type GraphicsPreset,
  type LoweredGraphicsPreset,
} from '../../../shared/GraphicsPreset.ts';
import { POTATO_MODS } from './PotatoMods.ts';
import {
  PRESET_RULES,
  applyRules,
  emptyBackup,
  jsonDoc,
  keyValueDoc,
  restoreRules,
  type FileBackup,
  type PresetRules,
  type Rule,
  type SettingsDoc,
} from './PotatoSettings.ts';

interface Target {
  file: string;
  rules: (preset: PresetRules) => Rule[];
  parse: (text: string) => SettingsDoc;
}

const TARGETS: Target[] = [
  { file: 'options.txt', rules: (preset) => preset.options, parse: (t) => keyValueDoc(t, ':') },
  { file: 'config/iris.properties', rules: (preset) => preset.iris, parse: (t) => keyValueDoc(t, '=') },
  { file: 'config/sodium-options.json', rules: (preset) => preset.sodium, parse: jsonDoc },
];

const LEGACY_PRESET: LoweredGraphicsPreset = 'light';

interface PotatoState {
  version: 1;
  preset: LoweredGraphicsPreset;
  files: Record<string, FileBackup>;
}

export interface PotatoSettingsReport {
  settings: string[];
  restored: string[];
  errors: string[];
}

export interface PotatoReport extends PotatoSettingsReport {
  mods: string[];
  unparked: string[];
}

export class PotatoMode {
  static applySettings(instance: GameInstance, preset: LoweredGraphicsPreset): PotatoSettingsReport {
    const report: PotatoSettingsReport = { settings: [], restored: [], errors: [] };
    const state = PotatoMode.readState(instance);
    const switching = state.preset !== preset;
    if (switching) PotatoMode.restoreFiles(instance, state, report);
    const unrestored = new Set(switching ? Object.keys(state.files) : []);
    if (unrestored.size === 0) state.preset = preset;
    for (const target of TARGETS) {
      if (unrestored.has(target.file)) continue;
      try {
        PotatoMode.applyTarget(instance, target, state, PRESET_RULES[preset], report);
      } catch (e) {
        report.errors.push(`${target.file}: ${(e as Error).message}`);
      }
    }
    PotatoMode.writeState(instance, state, report);
    return report;
  }

  static restoreSettings(instance: GameInstance): PotatoSettingsReport {
    const state = PotatoMode.readState(instance);
    const report: PotatoSettingsReport = { settings: [], restored: [], errors: [] };
    PotatoMode.restoreFiles(instance, state, report);
    PotatoMode.writeState(instance, state, report);
    return report;
  }

  private static restoreFiles(instance: GameInstance, state: PotatoState, report: PotatoSettingsReport): void {
    for (const [file, backup] of Object.entries(state.files)) {
      try {
        PotatoMode.restoreFile(instance, file, backup, report);
        delete state.files[file];
      } catch (e) {
        report.errors.push(`${file}: ${(e as Error).message}`);
      }
    }
  }

  private static restoreFile(instance: GameInstance, file: string, backup: FileBackup, report: PotatoSettingsReport): void {
    const target = TARGETS.find((t) => t.file === file);
    const full = path.join(instance.dir, file);
    if (!target || !fs.existsSync(full)) return;
    const doc = target.parse(fs.readFileSync(full, 'utf8'));
    const restored = restoreRules(doc, backup);
    if (restored.length > 0) writeFileAtomic(full, doc.serialize());
    report.restored.push(...restored.map((key) => `${file}: ${key}`));
  }

  private static applyTarget(
    instance: GameInstance,
    target: Target,
    state: PotatoState,
    rules: PresetRules,
    report: PotatoSettingsReport,
  ): void {
    const full = path.join(instance.dir, target.file);
    if (!fs.existsSync(full)) return;
    const doc = target.parse(fs.readFileSync(full, 'utf8'));
    const backup = state.files[target.file] ?? emptyBackup();
    const written = applyRules(doc, target.rules(rules), backup);
    if (Object.keys(backup.before).length > 0) state.files[target.file] = backup;
    if (written.length === 0) return;
    writeFileAtomic(full, doc.serialize());
    report.settings.push(...written.map((key) => `${target.file}: ${key}`));
  }

  private static readState(instance: GameInstance): PotatoState {
    try {
      const raw = JSON.parse(fs.readFileSync(instance.potatoState, 'utf8')) as Partial<Record<keyof PotatoState, unknown>>;
      const files: Record<string, FileBackup> = {};
      for (const [file, backup] of Object.entries((raw.files ?? {}) as Record<string, Partial<FileBackup> | null>)) {
        if (backup && typeof backup.before === 'object' && typeof backup.applied === 'object') {
          files[file] = { before: { ...backup.before }, applied: { ...backup.applied } };
        }
      }
      const preset = isGraphicsPreset(raw.preset) && raw.preset !== 'full' ? raw.preset : LEGACY_PRESET;
      return { version: 1, preset, files };
    } catch {
      return { version: 1, preset: LEGACY_PRESET, files: {} };
    }
  }

  private static writeState(instance: GameInstance, state: PotatoState, report: PotatoSettingsReport): void {
    const file = instance.potatoState;
    try {
      if (Object.keys(state.files).length === 0) fs.rmSync(file, { force: true });
      else writeFileAtomic(file, JSON.stringify(state, null, 2));
    } catch (e) {
      report.errors.push(`${path.basename(file)}: ${(e as Error).message}`);
    }
  }
}

function modNames(jars: string[]): string {
  return jars
    .map((jar) => {
      const mod = POTATO_MODS.find((m) => m.file.test(jar));
      return mod ? mod.label.replace(/ \(.*\)$/, '') : jar;
    })
    .join(', ');
}

export function potatoSummary(preset: GraphicsPreset, report: PotatoReport): string {
  const parts: string[] = [];
  if (report.settings.length > 0) parts.push(`${report.settings.length} réglage(s) baissé(s)`);
  if (report.restored.length > 0) parts.push(`${report.restored.length} réglage(s) remis`);
  if (report.mods.length > 0) parts.push(`désactivé : ${modNames(report.mods)}`);
  if (report.unparked.length > 0) parts.push(`réactivé : ${modNames(report.unparked)}`);
  const head = `Graphismes ${GRAPHICS_PRESET_LABELS[preset]}`;
  return parts.length > 0 ? `${head} : ${parts.join(' ; ')}.` : `${head}.`;
}
