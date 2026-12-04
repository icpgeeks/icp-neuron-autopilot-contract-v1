const expressionWrappers = new Set(['ChainExpression', 'TSAsExpression', 'TSTypeAssertion', 'TSNonNullExpression', 'TSSatisfiesExpression']);

function isI18Reference(node) {
    if (!node) {
        return false;
    }
    if (expressionWrappers.has(node.type)) {
        return isI18Reference(node.expression);
    }
    if (node.type === 'MemberExpression') {
        return isI18Reference(node.object);
    }
    return node.type === 'Identifier' && node.name === 'i18';
}

module.exports = {
    meta: {
        type: 'problem',
        docs: {description: 'Keep localization references as full dotted paths from i18.'},
        schema: [],
        messages: {
            alias: 'Do not alias or destructure i18 values. Use the full i18 path at the point of use.',
            import: 'Import the named i18 export without renaming it.',
            export: 'Do not rename the i18 export.',
            computed: 'Use a full dotted i18 path instead of computed key access.'
        }
    },
    create(context) {
        return {
            VariableDeclarator(node) {
                if (isI18Reference(node.init)) {
                    context.report({node, messageId: 'alias'});
                }
            },
            AssignmentExpression(node) {
                if (isI18Reference(node.right)) {
                    context.report({node, messageId: 'alias'});
                }
            },
            ImportSpecifier(node) {
                if ((node.imported.name ?? node.imported.value) === 'i18' && node.local.name !== 'i18') {
                    context.report({node, messageId: 'import'});
                }
            },
            'ImportNamespaceSpecifier, ImportDefaultSpecifier'(node) {
                if (/(?:^|\/)i18(?:\.[cm]?[jt]sx?)?$/.test(node.parent.source.value)) {
                    context.report({node, messageId: 'import'});
                }
            },
            ExportSpecifier(node) {
                if ((node.local.name ?? node.local.value) === 'i18' && (node.exported.name ?? node.exported.value) !== 'i18') {
                    context.report({node, messageId: 'export'});
                }
            },
            MemberExpression(node) {
                if (node.computed && isI18Reference(node.object)) {
                    context.report({node, messageId: 'computed'});
                }
            }
        };
    }
};
