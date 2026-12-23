import fs from 'node:fs';
import { firstRunGraphicsPreset, GRAPHICS_PRESET_LABELS } from '../../../shared/GraphicsPreset.ts';
import { KARAMON } from '../../../shared/Karamon.ts';
import type { GameInstance } from '../../shared/GameInstance.ts';
import { firstRunMemoryMb } from '../potato/PotatoSettings.ts';
import type { Config } from './Config.ts';

export interface MachineProfile {
  totalMemMb: number;
  lowEndReasons: readonly string[];
}

export function applyFirstRunDefaults(
  config: Config,
  instance: GameInstance,
  machine: MachineProfile,
  log: (message: string) => void,
): void {
  if (!config.isFirstRun() || fs.existsSync(instance.optionsFile)) return;
  const graphicsPreset = firstRunGraphicsPreset(machine.lowEndReasons);
  const memoryMb = firstRunMemoryMb(machine.totalMemMb, KARAMON.defaultMemoryMb);
  config.set({ graphicsPreset, memoryMb, potatoHintDismissed: true, memorySizedToMachine: true });
  log(`Première installation : graphismes ${GRAPHICS_PRESET_LABELS[graphicsPreset]}, ${memoryMb} Mo de mémoire pour le jeu`);
}

export function sizeLegacyDefaultMemory(config: Config, machine: MachineProfile, log: (message: string) => void): void {
  const current = config.get();
  if (current.memorySizedToMachine) return;
  if (current.memoryMb !== KARAMON.defaultMemoryMb) {
    config.set({ memorySizedToMachine: true });
    return;
  }
  const memoryMb = firstRunMemoryMb(machine.totalMemMb, current.memoryMb);
  config.set({ memoryMb, memorySizedToMachine: true });
  if (memoryMb < current.memoryMb)
    log(`Mémoire du jeu ramenée de ${current.memoryMb} Mo à ${memoryMb} Mo pour une RAM de ${machine.totalMemMb} Mo`);
}
