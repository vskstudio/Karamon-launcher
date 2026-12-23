import { defineRule } from '@oxlint/plugins';
import type { ESTree } from '@oxlint/plugins';

function unwrapParentheses(node: ESTree.Expression): ESTree.Expression {
  let current = node;
  while (current.type === 'ParenthesizedExpression') {
    current = current.expression;
  }
  return current;
}

function isEmptyObjectExpression(node: ESTree.Expression): boolean {
  return node.type === 'ObjectExpression' && node.properties.length === 0;
}

function isConditionalEmptyObjectSpread(node: ESTree.Expression): boolean {
  const conditional = unwrapParentheses(node);
  return (
    conditional.type === 'ConditionalExpression' &&
    (isEmptyObjectExpression(conditional.consequent) || isEmptyObjectExpression(conditional.alternate))
  );
}

export const noConditionalEmptyObjectSpreadRule = defineRule({
  meta: {
    type: 'suggestion',
    docs: {
      description: 'Interdit d’étaler un objet vide sous condition pour omettre un champ.',
    },
    messages: {
      avoid: 'Cet étalement cache l’absence d’un champ derrière un objet vide. Construis l’objet, puis ajoute le champ quand il existe.',
    },
  },
  createOnce(context) {
    return {
      SpreadElement(node) {
        if (node.parent.type !== 'ObjectExpression') return;

        if (isConditionalEmptyObjectSpread(node.argument)) {
          context.report({ node, messageId: 'avoid' });
        }
      },
    };
  },
});
