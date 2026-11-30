// Precondition for every spec in this folder: `docker compose up -d db` and
// `cargo run --bin seed` (run from backend/) have been executed once.
import { expect, type Page } from '@playwright/test'
import { fileURLToPath } from 'node:url'

/** Absolute path of a file in the backend seed folder. */
export function seedFile(name: string): string {
  return fileURLToPath(new URL(`../../../backend/seed/${name}`, import.meta.url))
}

export function uniqueEmail(prefix = 'e2e'): string {
  return `${prefix}-${Date.now()}-${Math.floor(Math.random() * 1e6)}@example.com`
}

/** Registers a fresh account through the UI and lands on /exams. */
export async function registerAndLogin(page: Page, email = uniqueEmail()): Promise<string> {
  await page.goto('/register')
  await page.getByLabel('Email').fill(email)
  await page.getByLabel(/Mật khẩu/).fill('secret123')
  await page.getByRole('button', { name: 'Tạo tài khoản' }).click()
  await expect(page).toHaveURL(/\/exams/)
  return email
}
