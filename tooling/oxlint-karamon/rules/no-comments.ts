import { defineRule } from '@oxlint/plugins';

const REQUIRED_DIRECTIVE = /^(?:\/\s*<reference\b|\s*(?:@ts-expect-error\b|@vite-ignore\b|[@#]__PURE__|@license\b))/;

export const noCommentsRule = defineRule({
  meta: {
    type: 'suggestion',
    docs: { description: 'Interdit les commentaires : un nom dit la chose, seule une directive lue par un outil reste permise.' },
    messages: { comment: 'Aucun commentaire dans le code. Renomme, ou extrais une fonction dont le nom dit la chose.' },
  },
  createOnce(context) {
    return {
      Program() {
        for (const comment of context.sourceCode.getAllComments()) {
          if (comment.type === 'Shebang' || REQUIRED_DIRECTIVE.test(comment.value)) continue;
          context.report({ loc: comment.loc, messageId: 'comment' });
        }
      },
    };
  },
});
