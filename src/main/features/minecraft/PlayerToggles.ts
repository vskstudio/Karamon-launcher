import type { GameInstance } from '../../shared/GameInstance.ts';
import { isLoweredGraphicsPreset, type GraphicsPreset } from '../../../shared/GraphicsPreset.ts';
import { ModToggles, type ReasonChanges } from '../modtoggles/ModToggles.ts';
import { PotatoMode, potatoSummary, type PotatoReport } from '../potato/PotatoMode.ts';
import { GRAPHICS_REASON_KEY, graphicsReason } from '../potato/PotatoMods.ts';
import { SODIUM_REASON, sodiumSummary } from '../sodium/SodiumOff.ts';

export interface ToggleSettings {
  graphicsPreset: GraphicsPreset;
  disableSodium: boolean;
}

export type ToggleTrigger = 'sync' | 'graphics' | 'sodium';

export function reconcilePlayerToggles(
  instance: GameInstance,
  settings: ToggleSettings,
  packJars: Set<string> | null,
  trigger: ToggleTrigger,
  onStatus: (message: string) => void,
): void {
  const preset = settings.graphicsPreset;
  const lowered = isLoweredGraphicsPreset(preset) ? preset : null;
  const graphicsToggle = { reason: graphicsReason(lowered), active: lowered !== null };
  const sodiumToggle = { reason: SODIUM_REASON, active: settings.disableSodium };
  const changes = new ModToggles(instance).reconcile(
    trigger === 'sodium' ? [sodiumToggle, graphicsToggle] : [graphicsToggle, sodiumToggle],
    packJars,
  );
  const none: ReasonChanges = { parked: [], unparked: [], errors: [] };
  const graphicsJars = changes.get(GRAPHICS_REASON_KEY) ?? none;
  const sodiumJars = changes.get(SODIUM_REASON.key) ?? none;

  const graphicsSettings = lowered ? PotatoMode.applySettings(instance, lowered) : PotatoMode.restoreSettings(instance);
  const graphics: PotatoReport = {
    ...graphicsSettings,
    mods: graphicsJars.parked,
    unparked: graphicsJars.unparked,
    errors: [...graphicsSettings.errors, ...graphicsJars.errors],
  };
  const graphicsChanged = [graphics.settings, graphics.restored, graphics.mods, graphics.unparked].some((list) => list.length > 0);
  if (trigger === 'graphics' || (trigger === 'sync' && lowered) || graphicsChanged) onStatus(potatoSummary(preset, graphics));
  for (const error of graphics.errors) onStatus(`Graphismes, fichier ignoré : ${error}`);

  const sodiumMods = settings.disableSodium ? sodiumJars.parked : sodiumJars.unparked;
  if (trigger === 'sodium' || sodiumMods.length > 0) onStatus(sodiumSummary(settings.disableSodium, sodiumMods));
  for (const error of sodiumJars.errors) onStatus(`Désactiver Sodium, fichier ignoré : ${error}`);
}
