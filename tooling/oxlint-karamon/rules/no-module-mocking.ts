import { defineRule } from '@oxlint/plugins';
import type { ESTree } from '@oxlint/plugins';

const MODULE_MOCKS: ReadonlySet<string> = new Set(['mock.module', 'vi.mock', 'vi.doMock', 'jest.mock', 'jest.doMock']);

function calledMember(callee: ESTree.CallExpression['callee']): string | null {
  if (callee.type !== 'MemberExpression' || callee.computed) return null;
  if (callee.object.type !== 'Identifier' || callee.property.type !== 'Identifier') return null;
  return `${callee.object.name}.${callee.property.name}`;
}

export const noModuleMockingRule = defineRule({
  meta: {
    type: 'problem',
    docs: { description: 'Interdit de remplacer un module entier dans un test : la dépendance passe par le constructeur.' },
    messages: { moduleMock: 'Ne remplace pas un module. Passe la dépendance au constructeur et donne un faux au test.' },
  },
  createOnce(context) {
    return {
      CallExpression(node) {
        const called = calledMember(node.callee);
        if (called !== null && MODULE_MOCKS.has(called)) context.report({ node, messageId: 'moduleMock' });
      },
    };
  },
});
