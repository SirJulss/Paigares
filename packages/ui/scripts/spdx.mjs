// @ts-check
// SPDX licence expressions as package.json and Cargo.toml use them: AND binds tighter than OR,
// parentheses group, and `X WITH E` names an exception that only adds permissions to X.

/**
 * Whether the licences in `allowed` satisfy an SPDX expression: one side of an OR is enough, both
 * sides of an AND are needed. `X+` (or later) is satisfied by X. Throws a SyntaxError for anything
 * that is not an expression, such as "SEE LICENSE IN LICENSE.md".
 *
 * @param {string} expression
 * @param {ReadonlySet<string>} allowed
 * @returns {boolean}
 */
export function satisfies(expression, allowed) {
  const tokens = expression.match(/[()]|[^\s()]+/g) ?? [];
  const operators = new Set(['AND', 'OR', 'WITH', '(', ')']);
  let at = 0;

  /** @param {string} what */
  const fail = (what) => new SyntaxError(`${what} in licence expression "${expression}"`);

  /** @returns {boolean} */
  const atom = () => {
    const token = tokens[at++];
    if (token === '(') {
      const inner = anyOf();
      if (tokens[at++] !== ')') throw fail('missing ")"');
      return inner;
    }
    if (token === undefined || operators.has(token)) throw fail(`unexpected ${token ?? 'end'}`);
    if (tokens[at] === 'WITH') {
      const exception = tokens[at + 1];
      if (exception === undefined || operators.has(exception)) throw fail('missing exception');
      at += 2;
    }
    return allowed.has(token.replace(/\+$/, ''));
  };

  /** @returns {boolean} */
  const allOf = () => {
    let result = atom();
    while (tokens[at] === 'AND') {
      at += 1;
      result = atom() && result;
    }
    return result;
  };

  /** @returns {boolean} */
  const anyOf = () => {
    let result = allOf();
    while (tokens[at] === 'OR') {
      at += 1;
      result = allOf() || result;
    }
    return result;
  };

  const result = anyOf();
  if (at !== tokens.length) throw fail(`unexpected ${tokens[at]}`);
  return result;
}
