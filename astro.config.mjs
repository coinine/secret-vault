import { defineConfig } from 'astro/config';

export default defineConfig({
  site: 'https://coinine.github.io',
  base: '/secret-vault',
  output: 'static',
  trailingSlash: 'always',
  markdown: {
    shikiConfig: {
      themes: {
        light: 'github-light',
        dark: 'github-dark-dimmed',
      },
      wrap: false,
    },
  },
});
