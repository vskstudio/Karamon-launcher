import { eslintCompatPlugin } from '@oxlint/plugins';
import { importBoundariesRule } from './rules/import-boundaries.ts';
import { noChainedTypeAssertionsRule } from './rules/no-chained-type-assertions.ts';
import { noCommentsRule } from './rules/no-comments.ts';
import { noConditionalEmptyObjectSpreadRule } from './rules/no-conditional-empty-object-spread.ts';
import { noModuleMockingRule } from './rules/no-module-mocking.ts';
import { noReflectAccessRule } from './rules/no-reflect-access.ts';

export default eslintCompatPlugin({
  meta: { name: 'karamon' },
  rules: {
    'import-boundaries': importBoundariesRule,
    'no-chained-type-assertions': noChainedTypeAssertionsRule,
    'no-comments': noCommentsRule,
    'no-conditional-empty-object-spread': noConditionalEmptyObjectSpreadRule,
    'no-module-mocking': noModuleMockingRule,
    'no-reflect-access': noReflectAccessRule,
  },
});
