import { defineRule } from '@oxlint/plugins';
import type { ESTree } from '@oxlint/plugins';
import { crossedBoundary } from '../ImportBoundaries.ts';

function importsOnlyTypes(node: ESTree.ImportDeclaration): boolean {
  if (node.importKind === 'type') return true;
  return node.specifiers.length > 0 && node.specifiers.every((part) => part.type === 'ImportSpecifier' && part.importKind === 'type');
}

export const importBoundariesRule = defineRule({
  meta: {
    type: 'problem',
    docs: { description: 'Garde chaque couche du launcher derrière sa frontière : interface, IPC, fonctionnalités, code commun.' },
    messages: { crossed: '« {{from}} » n’importe pas « {{to}} ». Descends ce qu’ils partagent, ou passe par le contrat IPC.' },
  },
  create(context) {
    const check = (source: ESTree.StringLiteral | null, typeOnly: boolean): void => {
      if (source === null) return;
      const crossed = crossedBoundary(context.filename.replaceAll('\\', '/'), source.value, typeOnly);
      if (crossed) context.report({ node: source, messageId: 'crossed', data: { from: crossed.from, to: crossed.to } });
    };
    return {
      ImportDeclaration: (node) => check(node.source, importsOnlyTypes(node)),
      ExportAllDeclaration: (node) => check(node.source, node.exportKind === 'type'),
      ExportNamedDeclaration: (node) => check(node.source, node.exportKind === 'type'),
    };
  },
});
