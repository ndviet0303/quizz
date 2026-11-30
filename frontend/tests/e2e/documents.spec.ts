import { expect, test } from '@playwright/test'
import { registerAndLogin } from './helpers'

test('create, edit, publish and delete a document', async ({ page }) => {
  await registerAndLogin(page)
  const title = `Tài liệu E2E ${Date.now()}`

  await page.goto('/documents/new')
  await page.getByLabel('Tiêu đề').fill(title)
  await page.getByLabel('Nội dung (Markdown)').fill('# Xin chào\n\nĐoạn một.\n\n## Phần hai\n\nĐoạn hai.')
  await expect(page.getByRole('heading', { name: 'Xin chào' })).toBeVisible()
  await page.getByRole('button', { name: 'Lưu tài liệu' }).click()
  await expect(page).toHaveURL(/\/documents\/.+\/edit/)

  await page.getByLabel('Công khai').check()
  await page.getByLabel('Nội dung (Markdown)').fill('# Xin chào\n\nĐã chỉnh sửa.')
  await page.getByRole('button', { name: 'Lưu tài liệu' }).click()
  await expect(page.getByText('Đã lưu.')).toBeVisible()

  await page.goto('/documents')
  await expect(page.getByRole('link', { name: new RegExp(title) })).toContainText('Công khai')
  await expect(page.locator('main')).not.toContainText('NuxtLink')

  await page.goto('/library')
  await expect(page.getByRole('link', { name: new RegExp(title) })).toBeVisible()
  await expect(page.locator('main')).not.toContainText('NuxtLink')

  await page.goto('/documents')
  await page.getByRole('link', { name: new RegExp(title) }).click()
  await page.getByRole('button', { name: 'Xóa tài liệu' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Xóa tài liệu' }).click()
  await expect(page).toHaveURL(/\/documents$/)
  await expect(page.getByText(title)).toHaveCount(0)
})

test('sidebar is a drawer on mobile', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  await registerAndLogin(page)
  const nav = page.getByRole('navigation', { name: 'Điều hướng chính' })
  await expect(nav).not.toBeInViewport()
  await page.getByRole('button', { name: 'Mở menu' }).click()
  await expect(nav).toBeInViewport()
  await page.keyboard.press('Escape')
  await expect(nav).not.toBeInViewport()
  await page.getByRole('button', { name: 'Mở menu' }).click()
  await nav.getByRole('link', { name: 'Flashcards' }).click()
  await expect(page).toHaveURL(/\/flashcards/)
  await expect(nav).not.toBeInViewport()
})
