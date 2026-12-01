import { expect, test } from '@playwright/test'

test('the library can be narrowed by subject tag and back', async ({ page }) => {
  await page.goto('/library')
  const chips = page.getByTestId('filter-subject').getByRole('button')
  await expect(chips.first()).toHaveText('Tất cả')
  const cards = page.locator('main a[href^="/library/"]')
  const total = await cards.count()

  const subject = (await chips.nth(1).innerText()).trim()
  await chips.nth(1).click()
  await expect(chips.nth(1)).toHaveAttribute('aria-pressed', 'true')
  expect(await cards.count()).toBeGreaterThan(0)
  expect(await cards.count()).toBeLessThanOrEqual(total)
  for (const text of await cards.allInnerTexts()) expect(text).toContain(subject)

  await chips.first().click()
  await expect(cards).toHaveCount(total)
})
