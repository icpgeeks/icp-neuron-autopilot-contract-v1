const ts = require('typescript');

function unwrapExpression(node) {
    while (ts.isParenthesizedExpression(node) || ts.isAsExpression(node) || ts.isTypeAssertionExpression(node) || ts.isSatisfiesExpression(node) || ts.isNonNullExpression(node)) {
        node = node.expression;
    }
    return node;
}

module.exports = {
    meta: {
        type: 'problem',
        docs: {description: 'Report unused leaf keys in the typed rawI18 object.'},
        schema: [],
        messages: {
            unused: 'The i18 key "{{key}}" is not referenced in the TypeScript project.',
            missing: 'Unused i18 keys cannot be checked: the rawI18 object was not found.',
            unsupported: 'Unused i18 keys cannot be checked: use explicit, statically named object properties in rawI18.'
        }
    },
    create(context) {
        const {program, esTreeNodeToTSNodeMap, tsNodeToESTreeNodeMap} = context.sourceCode.parserServices;
        if (!program || !esTreeNodeToTSNodeMap || !tsNodeToESTreeNodeMap) {
            throw new Error('local/no-unused-i18-keys requires @typescript-eslint/parser with parserOptions.project.');
        }
        const checker = program.getTypeChecker();
        let found = false;

        return {
            VariableDeclarator(node) {
                if (node.id.type !== 'Identifier' || node.id.name !== 'rawI18' || !node.init) {
                    return;
                }
                found = true;

                const definition = unwrapExpression(esTreeNodeToTSNodeMap.get(node.init));
                const leaves = [];
                const declarations = new Set();
                let unsupported = !ts.isObjectLiteralExpression(definition);

                function collect(object, prefix) {
                    for (const property of object.properties) {
                        if (
                            (!ts.isPropertyAssignment(property) && !ts.isShorthandPropertyAssignment(property) && !ts.isMethodDeclaration(property)) ||
                            (!ts.isIdentifier(property.name) && !ts.isStringLiteral(property.name))
                        ) {
                            unsupported = true;
                            continue;
                        }
                        declarations.add(property.name);
                        const key = [...prefix, property.name.text];
                        const value = ts.isPropertyAssignment(property) ? unwrapExpression(property.initializer) : undefined;
                        if (value && ts.isObjectLiteralExpression(value)) {
                            collect(value, key);
                        } else {
                            const symbol = checker.getSymbolAtLocation(property.name);
                            if (!symbol) {
                                unsupported = true;
                                continue;
                            }
                            leaves.push({key: key.join('.'), node: property.name, symbol});
                        }
                    }
                }

                if (!unsupported) {
                    collect(definition, []);
                }
                if (unsupported) {
                    context.report({node: node.init, messageId: 'unsupported'});
                    return;
                }

                const unused = new Set(leaves.map((leaf) => leaf.symbol));
                const names = new Set(leaves.map((leaf) => leaf.node.text));
                function visit(sourceNode) {
                    // Match symbols, not text: comments and unrelated objects are not uses.
                    if (!declarations.has(sourceNode) && ((ts.isIdentifier(sourceNode) && names.has(sourceNode.text)) || ts.isElementAccessExpression(sourceNode))) {
                        const symbol =
                            ts.isElementAccessExpression(sourceNode) && ts.isStringLiteralLike(sourceNode.argumentExpression)
                                ? checker.getPropertyOfType(checker.getTypeAtLocation(sourceNode.expression), sourceNode.argumentExpression.text)
                                : checker.getSymbolAtLocation(sourceNode);
                        if (symbol) {
                            for (const root of checker.getRootSymbols(symbol)) {
                                unused.delete(root);
                            }
                        }
                    }
                    ts.forEachChild(sourceNode, visit);
                }

                // Recompute per validation: another file can add or remove the last use.
                for (const source of program.getSourceFiles()) {
                    if (!source.isDeclarationFile && !program.isSourceFileFromExternalLibrary(source)) {
                        visit(source);
                    }
                }
                for (const leaf of leaves) {
                    if (unused.has(leaf.symbol)) {
                        context.report({node: tsNodeToESTreeNodeMap.get(leaf.node), messageId: 'unused', data: {key: leaf.key}});
                    }
                }
            },
            'Program:exit'(node) {
                if (!found) {
                    context.report({node, messageId: 'missing'});
                }
            }
        };
    }
};
