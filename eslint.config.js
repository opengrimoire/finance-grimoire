import js from "@eslint/js";
import svelte from "eslint-plugin-svelte";
import globals from "globals";
import tseslint from "typescript-eslint";
import svelteConfig from "./apps/client/svelte.config.js";

export default tseslint.config(
  { ignores: ["**/dist/", "**/target/", "**/gen/", "**/fixtures/", "pipeline/", "goal/"] },
  js.configs.recommended,
  tseslint.configs.strictTypeChecked,
  svelte.configs.recommended,
  {
    languageOptions: {
      globals: { ...globals.browser, ...globals.node },
      parserOptions: {
        projectService: { allowDefaultProject: ["*.js", "apps/client/svelte.config.js"] },
        extraFileExtensions: [".svelte"],
      },
    },
    rules: { "@typescript-eslint/explicit-module-boundary-types": "error" },
  },
  {
    files: ["**/*.svelte", "**/*.svelte.ts"],
    languageOptions: { parserOptions: { parser: tseslint.parser, svelteConfig } },
  },
  { files: ["**/*.js"], extends: [tseslint.configs.disableTypeChecked] },
);
