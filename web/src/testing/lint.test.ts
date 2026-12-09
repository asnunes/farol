// @vitest-environment node
import { ESLint } from "eslint";
import { fileURLToPath } from "node:url";
import { expect, it } from "vitest";

it("rejects compressed JSX and missing separation before a return", async () => {
  const eslint = new ESLint({
    cwd: fileURLToPath(new URL("../../", import.meta.url)),
  });

  const [result] = await eslint.lintText(
    'export function Example(){const label="Return";return <button onClick={()=>{return label;}}>{label}</button>}',
    { filePath: "src/Example.tsx" },
  );

  expect(result.messages.map((message) => message.ruleId)).toEqual(
    expect.arrayContaining([
      "prettier/prettier",
      "@stylistic/padding-line-between-statements",
    ]),
  );
  expect(result.fatalErrorCount).toBe(0);
});

it("automatically fixes compressed code into a form that passes lint", async () => {
  const cwd = fileURLToPath(new URL("../../", import.meta.url));
  const fixer = new ESLint({ cwd, fix: true });

  const [fixed] = await fixer.lintText(
    "export function Example(){const value=1;return <span>{value}</span>}",
    { filePath: "src/Example.tsx" },
  );

  expect(fixed.output).toBeDefined();
  expect(fixed.output).toContain("\n\n  return");

  const checker = new ESLint({ cwd });

  const [checked] = await checker.lintText(fixed.output!, {
    filePath: "src/Example.tsx",
  });

  expect(checked.messages).toEqual([]);
});
