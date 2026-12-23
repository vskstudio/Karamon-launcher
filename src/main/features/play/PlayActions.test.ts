import assert from 'node:assert/strict';
import { test } from 'node:test';
import { ConfigNotReadYetError } from '../config/Config.ts';
import { AlreadyInGameError } from '../minecraft/InstanceSession.ts';
import { GameInstance } from '../../shared/GameInstance.ts';
import { makeTempDir } from '../../shared/TempDir.fixture.ts';
import { PlayActions, type GameState, type PlayActionsOptions } from './PlayActions.ts';

function actionsWithUnreadableConfig() {
  const calls: string[] = [];
  const status: string[] = [];
  const refuse = (name: string) => async () => {
    calls.push(name);
  };
  const options = {
    config: {
      getRead: () => {
        throw new ConfigNotReadYetError();
      },
    },
    minecraft: { launch: refuse('launch'), syncOnly: refuse('syncOnly'), repair: refuse('repair'), isRunning: () => false },
    packManifest: { latest: async () => null },
    reports: { reportInBackground: () => calls.push('report') },
    status: (line: string) => status.push(line),
    progress: () => undefined,
  } as unknown as PlayActionsOptions;
  return { actions: new PlayActions(options), calls, status };
}

const message = /Tes réglages sont illisibles pour l'instant \(fichier verrouillé \?\)\. Réessaie dans un instant\./;

test('Jouer, Synchroniser et Réparer sont refusés tant que les réglages ne sont pas lus', async () => {
  const { actions, calls, status } = actionsWithUnreadableConfig();

  await assert.rejects(actions.play(), message);
  await assert.rejects(actions.syncMods(), message);
  await assert.rejects(actions.repair(), message);

  assert.deepEqual(calls, []);
  assert.equal(status.length, 3);
  assert.ok(
    status.every((line) => line.includes("Tes réglages sont illisibles pour l'instant (fichier verrouillé ?). Réessaie dans un instant.")),
  );
});

type LaunchHooks = Parameters<PlayActionsOptions['minecraft']['launch']>[1];

function playerAtHome(launch: (hooks: LaunchHooks, game: { running: boolean }) => Promise<void>) {
  const game = { running: false };
  const states: GameState[] = [];
  const reported: string[] = [];
  const nothing = () => undefined;
  const options = {
    config: { getRead: () => ({ closeLauncherOnGameStart: false }) },
    minecraft: {
      isRunning: () => game.running,
      session: () => ({ instance: new GameInstance(makeTempDir('karamon-play-')) }),
      launch: (_cfg: unknown, hooks: LaunchHooks) => launch(hooks, game),
    },
    packManifest: { latest: async () => null, markInstalled: nothing },
    stats: { startSession: nothing, endSession: nothing },
    discord: { setPlaying: nothing, setMenu: nothing, setPingPaused: nothing },
    updater: { setPaused: nothing },
    reports: { reportInBackground: (trigger: string) => reported.push(trigger) },
    events: { consoleLine: nothing, repairOffer: nothing, gameState: (state: GameState) => states.push(state) },
    keepAlive: { gameStarted: nothing, lastGameExited: nothing },
    status: nothing,
    progress: nothing,
    log: nothing,
  } as unknown as PlayActionsOptions;
  return { actions: new PlayActions(options), states, reported };
}

test('cliquer sur Jouer pendant que Minecraft s’ouvre informe le joueur sans envoyer de rapport', async () => {
  const { actions, reported } = playerAtHome(async () => {
    throw new AlreadyInGameError('Ash');
  });
  const outcome = await actions.play();
  assert.ok(!outcome.launched && outcome.message.includes('déjà lancé avec Ash'));
  assert.deepEqual(reported, []);
});

test('le jeu est annoncé en ouverture jusqu’à sa fenêtre, puis en cours', async () => {
  let hooks: LaunchHooks | null = null;
  const { actions, states } = playerAtHome(async (given, game) => {
    hooks = given;
    game.running = true;
  });
  assert.deepEqual(await actions.play(), { launched: true });
  hooks!.onLog('[main/INFO]: Loading 312 mods');
  assert.deepEqual(
    states.map((s) => s.opening),
    [true],
  );
  hooks!.onLog('[Render thread/INFO]: Backend library: LWJGL version 3.3.3-snapshot');
  assert.deepEqual(
    states.map((s) => s.opening),
    [true, false],
  );
  assert.ok(states.every((s) => s.running));
});

test('une fenêtre figée fermée par Windows donne un conseil au joueur et un rapport', async () => {
  const { actions, states, reported } = playerAtHome(async (hooks, game) => {
    game.running = true;
    setImmediate(() => {
      game.running = false;
      hooks.onExit(0xcfffffff, [], 'crash');
    });
  });
  await actions.play();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(states.at(-1)?.running, false);
  assert.match(states.at(-1)?.closedBecause ?? '', /Windows a fermé Minecraft/);
  assert.deepEqual(reported, ['crash']);
});
