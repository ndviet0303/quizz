import { expect, test } from '@playwright/test'

test('a guest practices a free template without signing in and is told nothing is saved', async ({ page }) => {
  // no account: the site opens on the public library instead of the login wall
  await page.goto('/')
  await expect(page).toHaveURL(/\/library/)
  await expect(page.getByTestId('guest-notice')).toContainText('không cần đăng nhập')

  // a free (not freemium) template starts a session straight away
  await page.getByRole('main').getByRole('link').filter({ hasText: 'Miễn phí' }).first().click()
  await page.getByRole('button', { name: 'Luyện tập' }).click()
  await expect(page).toHaveURL(/\/exam\//)
  await expect(page.getByRole('radio').first()).toBeVisible()

  const saved = page.waitForResponse(r => r.request().method() === 'PATCH' && r.url().includes('/sessions/'))
  await page.getByRole('radio').first().check()
  expect((await saved).status()).toBe(200)

  await page.getByRole('button', { name: 'Nộp bài' }).first().click()
  await page.getByRole('dialog').getByRole('button', { name: 'Nộp bài' }).click()
  await expect(page).toHaveURL(/\/result\//)
  await expect(page.getByTestId('score')).toBeVisible()
  await expect(page.getByTestId('guest-save-notice')).toContainText('chưa được lưu')

  // the review still works without an account
  await page.getByRole('button', { name: 'Xem lại bài làm' }).click()
  await expect(page).toHaveURL(/\/review\//)
  await expect(page.getByTestId('review-item').first()).toBeVisible()
})

test('a guest is sent to sign in for a freemium template', async ({ page }) => {
  await page.goto('/library')
  await page.getByRole('main').getByRole('link').filter({ hasText: 'Freemium' }).first().click()
  await page.getByRole('button', { name: 'Luyện tập' }).click()
  await expect(page).toHaveURL(/\/login\?next=/)
})
