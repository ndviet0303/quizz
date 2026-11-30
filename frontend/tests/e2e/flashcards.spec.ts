import { expect, test } from '@playwright/test'
import { registerAndLogin } from './helpers'

test('review the seed deck, then import an Excel deck', async ({ page }) => {
  await registerAndLogin(page)
  await page.goto('/flashcards')
  await expect(page.getByRole('heading', { name: 'Bộ thẻ mẫu' })).toBeVisible()
  await page.getByRole('link', { name: /Từ vựng IT cơ bản/ }).click()
  await expect(page).toHaveURL(/\/flashcards\/.+/)

  const box1 = page.getByTestId('box-1')
  const before = await box1.innerText()
  await page.getByRole('button', { name: 'Hiện đáp án' }).click()
  await page.getByRole('button', { name: /^Nhớ/ }).click()
  await expect(box1).not.toHaveText(before)

  await page.goto('/flashcards')
  await page.getByRole('button', { name: 'Import JSON / Excel' }).click()
  await page.getByTestId('import-file').setInputFiles('tests/e2e/fixtures/Tong_hop_tu_vung_IT_Nihongo.xlsx')
  await page.getByRole('dialog').getByRole('button', { name: 'Import', exact: true }).click()
  const own = page.getByRole('heading', { name: 'Bộ thẻ của tôi' }).locator('xpath=following-sibling::div')
  await expect(own.getByText(/^[1-9]\d* thẻ/)).toBeVisible()
})
