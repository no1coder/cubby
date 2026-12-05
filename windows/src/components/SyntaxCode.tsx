import React from "react";

const KEYWORDS = new Set([
  "fn", "pub", "let", "mut", "struct", "enum", "impl", "use", "match", "if", "else", "for", "while", "return", "async", "await",
  "function", "const", "var", "class", "interface", "type", "export", "import", "from", "default", "new", "try", "catch", "throw",
  "def", "lambda", "with", "as", "pass", "yield", "True", "False", "None", "true", "false", "null", "undefined",
  "func", "guard", "protocol", "extension", "private", "static", "package", "go", "defer", "SELECT", "FROM", "WHERE", "INSERT", "INTO", "UPDATE", "SET", "CREATE", "TABLE",
]);

export const SyntaxCode: React.FC<{ code: string }> = ({ code }) => {
  const tokenRegex = /(\/\/[^\n]*|#[^\n]*|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|\b[A-Za-z_][A-Za-z0-9_]*\b|\b\d+(?:\.\d+)?\b)/g;
  const parts: React.ReactNode[] = [];
  let lastIndex = 0;
  let match: RegExpExecArray | null;
  let key = 0;

  while ((match = tokenRegex.exec(code)) !== null) {
    if (match.index > lastIndex) {
      parts.push(<span key={key++}>{code.slice(lastIndex, match.index)}</span>);
    }
    const tok = match[0];
    let color: string | undefined;
    if (tok.startsWith("//") || tok.startsWith("#")) {
      color = "#6b7280";
    } else if (tok.startsWith('"') || tok.startsWith("'") || tok.startsWith("`")) {
      color = "#fb923c"; // orange strings
    } else if (KEYWORDS.has(tok)) {
      color = "#f472b6"; // pink keywords
    } else if (/^\d/.test(tok)) {
      color = "#38bdf8"; // cyan numbers
    } else if (/^[A-Z][A-Za-z0-9_]*$/.test(tok)) {
      color = "#38bdf8"; // cyan types
    }
    parts.push(
      <span key={key++} style={color ? { color } : undefined}>
        {tok}
      </span>
    );
    lastIndex = tokenRegex.lastIndex;
  }
  if (lastIndex < code.length) {
    parts.push(<span key={key++}>{code.slice(lastIndex)}</span>);
  }
  return <>{parts}</>;
};
