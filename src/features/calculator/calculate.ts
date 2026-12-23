const tokensPattern = /(?:\d+(?:\.\d*)?|\.\d+)(?:e[+-]?\d+)?|[()+*/%\-]/gi

export function calculate(expression: string): string {
  const input = expression.replace(/\s/g, '').replaceAll('×', '*').replaceAll('÷', '/').replaceAll('−', '-')
  const tokens = input.match(tokensPattern) ?? []
  if (!tokens.length || input.length > 120 || tokens.join('') !== input) {
    throw new Error('Enter a valid expression.')
  }

  let cursor = 0
  function atom(): number {
    const token = tokens[cursor++]
    if (token === '(') {
      const value = sum()
      if (tokens[cursor++] !== ')') throw new Error('Close the parenthesis.')
      return value
    }
    const value = Number(token)
    if (!Number.isFinite(value)) throw new Error('Enter a number.')
    return value
  }

  function factor(): number {
    if (tokens[cursor] === '+' || tokens[cursor] === '-') {
      const sign = tokens[cursor++] === '-' ? -1 : 1
      return sign * factor()
    }
    let value = atom()
    while (tokens[cursor] === '%') { cursor++; value /= 100 }
    return value
  }

  function product(): number {
    let value = factor()
    while (tokens[cursor] === '*' || tokens[cursor] === '/') {
      const operator = tokens[cursor++]
      const right = factor()
      if (operator === '/' && right === 0) throw new Error('Cannot divide by zero.')
      value = operator === '*' ? value * right : value / right
    }
    return value
  }

  function sum(): number {
    let value = product()
    while (tokens[cursor] === '+' || tokens[cursor] === '-') {
      const operator = tokens[cursor++]
      const right = product()
      value = operator === '+' ? value + right : value - right
    }
    return value
  }

  const result = sum()
  if (cursor !== tokens.length) throw new Error('Check the operators and parentheses.')
  if (!Number.isFinite(result)) throw new Error('Result is outside the supported range.')
  return Number(result.toPrecision(12)).toString()
}
