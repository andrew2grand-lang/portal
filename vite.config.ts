import react from '@vitejs/plugin-react'
import { configDefaults, defineConfig } from 'vitest/config'

// https://vite.dev/config/
export default defineConfig({
  plugins: [react()],
  server: {
    port: 5180,
    strictPort: true,
    // Nothing the page is made of: the Rust side, its build folder (many GB) and other
    // checkouts. Watching them kept a small computer busy for minutes.
    watch: { ignored: ['**/target/**', '**/.claude/**', '**/crates/**', '**/src-tauri/**', '**/docs/**'] },
  },
  clearScreen: false,
  // Another checkout under .claude/worktrees (an agent's) must not run here: its
  // tests read this folder's files, not its own.
  test: { exclude: [...configDefaults.exclude, '.claude/**'] },
})
