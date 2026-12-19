import react from '@vitejs/plugin-react'
import { configDefaults, defineConfig } from 'vitest/config'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  server: { port: 5180, strictPort: true },
  clearScreen: false,
  // Another checkout under .claude/worktrees (an agent's) must not run here: its
  // tests read this folder's files, not its own.
  test: { exclude: [...configDefaults.exclude, '.claude/**'] },
})
