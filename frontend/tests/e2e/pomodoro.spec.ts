import { expect, test } from '@playwright/test'
import { registerAndLogin } from './helpers'

test('pomodoro counts down, survives a reload and resets', async ({ page }) => {
  await registerAndLogin(page)
  await page.getByRole('button', { name: 'Pomodoro' }).click()
  await expect(page.getByRole('button', { name: /^(25:00|24:5\d)$/ })).toBeVisible()
  await expect(page.getByRole('button', { name: '24:59' })).toBeVisible()

  await page.reload()
  await expect(page.getByRole('button', { name: /^24:\d\d$/ })).toBeVisible()
  await expect(page.getByRole('button', { name: 'Đặt lại' })).toBeVisible()

  await page.getByRole('button', { name: 'Đặt lại' }).click()
  await expect(page.getByRole('button', { name: 'Pomodoro' })).toBeVisible()
})
