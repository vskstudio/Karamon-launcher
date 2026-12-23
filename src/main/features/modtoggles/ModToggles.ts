import fs from 'node:fs';
import path from 'node:path';
import { writeFileAtomic } from '../../shared/AtomicWrite.ts';
import { ZipReader } from '../../shared/ZipReader.ts';
import { PARKED_JAR_SUFFIX, type GameInstance } from '../../shared/GameInstance.ts';

export interface ToggledMod {
  id: string;
  label: string;
  file: RegExp;
}

export interface ToggleReason {
  key: string;
  mods: ToggledMod[];
  owns?: ToggledMod[];
}

export interface ActiveReason {
  reason: ToggleReason;
  active: boolean;
}

export interface ReasonChanges {
  parked: string[];
  unparked: string[];
  errors: string[];
}

interface ParkedJar {
  name: string;
  heldBy: string[];
}

export function readModId(jarPath: string): string | null {
  try {
    return ZipReader.with(jarPath, (zip) => {
      const entry = zip.entries.find((e) => e.entryName === 'fabric.mod.json');
      if (!entry) return null;
      const json = JSON.parse(zip.read(entry).toString('utf8')) as { id?: unknown };
      return typeof json.id === 'string' ? json.id : null;
    });
  } catch {
    return null;
  }
}

export function toggledModFor(mods: ToggledMod[], fileName: string): ToggledMod | null {
  if (!fileName.toLowerCase().endsWith('.jar')) return null;
  return mods.find((mod) => mod.file.test(fileName)) ?? null;
}

export class ModToggles {
  private readonly instance: GameInstance;

  constructor(instance: GameInstance) {
    this.instance = instance;
  }

  parkedJars(): Set<string> {
    return new Set(this.readParked().map(({ name }) => name.toLowerCase()));
  }

  reconcile(reasons: ActiveReason[], packJars: Set<string> | null): Map<string, ReasonChanges> {
    if (reasons.length === 0) return new Map();
    const changes = new Map<string, ReasonChanges>();
    const changesOf = ({ key }: ToggleReason): ReasonChanges => {
      const known = changes.get(key) ?? { parked: [], unparked: [], errors: [] };
      changes.set(key, known);
      return known;
    };
    for (const { reason } of reasons) changesOf(reason);
    const active = reasons.filter((r) => r.active).map((r) => r.reason);
    const inactive = reasons.filter((r) => !r.active).map((r) => r.reason);
    const owned = (reason: ToggleReason, jar: string): boolean => toggledModFor(reason.owns ?? reason.mods, jar) !== null;
    const firstOwner = (jar: string): ToggleReason =>
      inactive.find((reason) => owned(reason, jar)) ?? reasons.find(({ reason }) => owned(reason, jar))?.reason ?? reasons[0].reason;
    const releasedBy = ({ name, heldBy }: ParkedJar): ReasonChanges[] => {
      const holders = reasons.map(({ reason }) => reason).filter(({ key }) => heldBy.includes(key));
      return (holders.length > 0 ? holders : [firstOwner(name)]).map(changesOf);
    };
    const holdersOf = (jar: string): string[] => active.filter(({ mods }) => toggledModFor(mods, jar)).map(({ key }) => key);

    const before = this.readParked();
    const parked = new Map(before.map((jar) => [jar.name.toLowerCase(), jar]));
    for (const [lower, jar] of parked) {
      const { name } = jar;
      const inPack = !packJars || packJars.has(lower);
      const heldBy = inPack ? holdersOf(name) : [];
      if (heldBy.length > 0) {
        parked.set(lower, { name, heldBy });
        continue;
      }
      const outcome = this.unpark(name, inPack);
      if (outcome.error) {
        for (const { errors } of releasedBy(jar)) errors.push(outcome.error);
        continue;
      }
      parked.delete(lower);
      if (outcome.unparked) for (const { unparked } of releasedBy(jar)) unparked.push(name);
    }

    for (const file of this.packJarFiles(packJars)) {
      const reason = active.find((r) => this.isTarget(r, file));
      if (!reason) continue;
      const jar = path.join(this.instance.modsDir, file);
      try {
        fs.renameSync(jar, jar + PARKED_JAR_SUFFIX);
      } catch (e) {
        changesOf(reason).errors.push(`${file}: ${(e as Error).message}`);
        continue;
      }
      parked.set(file.toLowerCase(), { name: file, heldBy: holdersOf(file) });
      changesOf(reason).parked.push(file);
    }

    const kept = [...parked.values()];
    if (JSON.stringify(kept) !== JSON.stringify(before) || !fs.existsSync(this.instance.modTogglesState)) {
      const stateError = this.writeParked(kept);
      if (stateError) changesOf(reasons[0].reason).errors.push(stateError);
    }
    return changes;
  }

  private isTarget(reason: ToggleReason, file: string): boolean {
    const mod = toggledModFor(reason.mods, file);
    return mod !== null && readModId(path.join(this.instance.modsDir, file)) === mod.id;
  }

  private packJarFiles(packJars: Set<string> | null): string[] {
    try {
      return fs
        .readdirSync(this.instance.modsDir)
        .filter((file) => file.toLowerCase().endsWith('.jar'))
        .filter((file) => !packJars || packJars.has(file.toLowerCase()));
    } catch {
      return [];
    }
  }

  private unpark(name: string, stillInPack: boolean): { unparked: boolean; error?: string } {
    const jar = this.instance.installedModFile(name, false);
    const parked = this.instance.installedModFile(name, true);
    try {
      if (!stillInPack || fs.existsSync(jar)) {
        fs.rmSync(parked, { force: true });
        return { unparked: stillInPack };
      }
      if (!fs.existsSync(parked)) return { unparked: false };
      fs.renameSync(parked, jar);
      return { unparked: true };
    } catch (e) {
      return { unparked: false, error: `${name}: ${(e as Error).message}` };
    }
  }

  private readParked(): ParkedJar[] {
    const state = readJsonObject(this.instance.modTogglesState);
    const own = namesIn(state.parked);
    if (own) {
      const heldBy = asObject(state.heldBy);
      return own.map((name) => ({ name, heldBy: namesIn(heldBy[name]) ?? [] }));
    }
    const legacy = [this.instance.potatoState, this.instance.legacySodiumState].flatMap((file) => namesIn(readJsonObject(file).mods) ?? []);
    return [...new Map(legacy.map((name) => [name.toLowerCase(), { name, heldBy: [] }])).values()];
  }

  private writeParked(jars: ParkedJar[]): string | null {
    const file = this.instance.modTogglesState;
    try {
      const parked = jars.map(({ name }) => name);
      const heldBy = Object.fromEntries(jars.map((jar) => [jar.name, jar.heldBy]));
      writeFileAtomic(file, JSON.stringify({ version: 1, parked, heldBy }, null, 2));
      fs.rmSync(this.instance.legacySodiumState, { force: true });
      return null;
    } catch (e) {
      return `${path.basename(file)}: ${(e as Error).message}`;
    }
  }
}

function asObject(value: unknown): Record<string, unknown> {
  return value && typeof value === 'object' ? (value as Record<string, unknown>) : {};
}

function readJsonObject(file: string): Record<string, unknown> {
  try {
    return asObject(JSON.parse(fs.readFileSync(file, 'utf8')));
  } catch {
    return {};
  }
}

function namesIn(list: unknown): string[] | null {
  return Array.isArray(list) ? list.filter((name): name is string => typeof name === 'string') : null;
}
