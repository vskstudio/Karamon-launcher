import fs from 'fs';
import { firstRunGraphicsPreset, GRAPHICS_PRESET_LABELS } from '../../../shared/GraphicsPreset.ts';
import { KARAMON } from '../../../shared/Karamon.ts';
import type { GameInstance } from '../../shared/GameInstance.ts';
import { firstRunMemoryMb } from '../potato/PotatoSettings.ts';
import type { Config } from './Config.ts';

export interface MachineProfile {
  totalMemMb: number;
  lowEndReasons: readonly string[];
}

export function applyFirstRunDefaults(config: Config, instance: GameInstance, machine: MachineProfile, log: (message: string) => void): void {
  if (!config.isFirstRun() || fs.existsSync(instance.optionsFile)) return;
  const graphicsPreset = firstRunGraphicsPreset(machine.lowEndReasons);
  const memoryMb = firstRunMemoryMb(machine.totalMemMb, KARAMON.defaultMemoryMb);
  config.set({ graphicsPreset, memoryMb, potatoHintDismissed: true });
  log(`Première installation : graphismes ${GRAPHICS_PRESET_LABELS[graphicsPreset]}, ${memoryMb} Mo de mémoire pour le jeu`);
}
