import babelParser from "@babel/eslint-parser";
import stylistic from "@stylistic/eslint-plugin";
import prettier from "eslint-plugin-prettier/recommended";

export default [
  { ignores: ["dist/**", "coverage/**", "src/wire/**"] },
  ...["ts", "tsx"].map((extension) => ({
    files: [`**/*.${extension}`],
    languageOptions: {
      // Syntax-only linting does not depend on the native TypeScript compiler.
      parser: babelParser,
      parserOptions: {
        requireConfigFile: false,
        babelOptions: {
          babelrc: false,
          configFile: false,
          parserOpts: {
            plugins:
              extension === "tsx" ? ["typescript", "jsx"] : ["typescript"],
          },
        },
      },
    },
  })),
  prettier,
  {
    plugins: { "@stylistic": stylistic },
    rules: {
      "@stylistic/padding-line-between-statements": [
        "error",
        { blankLine: "always", prev: ["const", "let"], next: "*" },
        { blankLine: "any", prev: ["const", "let"], next: ["const", "let"] },
        { blankLine: "always", prev: "multiline-const", next: "*" },
        { blankLine: "always", prev: "*", next: "multiline-const" },
        { blankLine: "always", prev: "function", next: "*" },
        { blankLine: "always", prev: "*", next: ["function", "return"] },
      ],
    },
  },
];
