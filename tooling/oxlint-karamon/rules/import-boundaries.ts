import { defineRule } from '@oxlint/plugins';
import type { ESTree } from '@oxlint/plugins';
import { crossedBoundary } from '../ImportBoundaries.ts';

export const importBoundariesRule = defineRule({
  meta: {
    type: 'problem',
    docs: { description: 'Garde chaque couche du launcher derrière sa frontière : code commun, contrat IPC, interface, pont Tauri.' },
    messages: { crossed: '« {{from}} » n’importe pas « {{to}} ». Descends ce qu’ils partagent, ou passe par le contrat IPC.' },
  },
  create(context) {
    const check = (source: ESTree.StringLiteral | null): void => {
      if (source === null) return;
      const crossed = crossedBoundary(context.filename.replaceAll('\\', '/'), source.value);
      if (crossed) context.report({ node: source, messageId: 'crossed', data: { from: crossed.from, to: crossed.to } });
    };
    return {
      ImportDeclaration: (node) => check(node.source),
      ExportAllDeclaration: (node) => check(node.source),
      ExportNamedDeclaration: (node) => check(node.source),
    };
  },
});
