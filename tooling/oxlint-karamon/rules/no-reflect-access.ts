import { defineRule } from '@oxlint/plugins';

export const noReflectAccessRule = defineRule({
  meta: {
    type: 'problem',
    docs: { description: 'Interdit Reflect.get, Reflect.set et Reflect.apply, qui contournent les types.' },
    messages: { reflect: 'Lis la propriété ou appelle la fonction directement : Reflect efface ce que les types savent.' },
  },
  createOnce(context) {
    return {
      MemberExpression(node) {
        if (node.object.type !== 'Identifier' || node.object.name !== 'Reflect') return;
        if (!context.sourceCode.isGlobalReference(node.object)) return;
        if (node.property.type === 'Identifier' && ['get', 'set', 'apply'].includes(node.property.name)) {
          context.report({ node, messageId: 'reflect' });
        }
      },
    };
  },
});
