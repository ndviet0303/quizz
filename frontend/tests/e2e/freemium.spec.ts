import { expect, test } from '@playwright/test'
import { uniqueEmail } from './helpers'

test('freemium template and document stay gated until the simulated payment', async ({ page }) => {
  await page.goto('/library')
  await page.getByRole('link', { name: /Kiểm tra toàn bộ \(76 câu\)/ }).click()
  await expect(page.getByTestId('gate-notice')).toContainText('Xem trước 38/76 câu')
  await expect(page.getByTestId('library-question')).toHaveCount(38)

  await page.getByRole('button', { name: 'Mở khóa 10.000 ₫' }).click()
  await expect(page).toHaveURL(/\/login\?next=/)
  await page.goto(`/register?next=${encodeURIComponent(new URL(page.url()).searchParams.get('next')!)}`)
  await page.getByLabel('Email').fill(uniqueEmail('buyer'))
  await page.getByLabel(/Mật khẩu/).fill('secret123')
  await page.getByRole('button', { name: 'Tạo tài khoản' }).click()
  await expect(page).toHaveURL(/\/library\/templates\//)
  await expect(page.getByTestId('library-question')).toHaveCount(38)

  await page.getByRole('button', { name: 'Mở khóa 10.000 ₫' }).click()
  const dialog = page.getByRole('dialog')
  await expect(dialog.getByRole('heading', { name: 'Thanh toán qua VietQR (mô phỏng)' })).toBeVisible()
  await expect(dialog.getByTestId('qr-payload')).toContainText('vietqr-sim')
  await dialog.getByRole('button', { name: 'Tôi đã chuyển khoản (mô phỏng)' }).click()
  await expect(page.getByTestId('library-question')).toHaveCount(76)
  await expect(page.getByText('Đã mở khóa')).toBeVisible()

  await page.goto('/library')
  await page.getByRole('main').getByRole('link').filter({ hasText: /đoạn/ }).first().click()
  // a document is its own item: the template unlock does not cover it
  await expect(page.getByTestId('gate-notice')).toContainText('Xem trước 5/10 đoạn')
  await page.getByRole('button', { name: 'Mở khóa 10.000 ₫' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Tôi đã chuyển khoản (mô phỏng)' }).click()
  await expect(page.getByTestId('gate-notice')).toHaveCount(0)
  await expect(page.getByText('Đã mở khóa')).toBeVisible()
})

test('anonymous document preview shows half the blocks', async ({ page }) => {
  await page.goto('/library')
  await page.getByRole('main').getByRole('link').filter({ hasText: /đoạn/ }).first().click()
  await expect(page.getByTestId('gate-notice')).toHaveText(/Xem trước \d+\/\d+ đoạn/)
  const [, shown, total] = (await page.getByTestId('gate-notice').innerText()).match(/(\d+)\/(\d+)/)!
  expect(Number(shown)).toBe(Math.ceil(Number(total) / 2))
})
