import { expect, test, type Page } from '@playwright/test'
import { registerAndLogin, seedFile } from './helpers'

async function importBank(page: Page, file: string) {
  await page.getByRole('button', { name: 'Import JSON / Excel' }).click()
  await page.getByTestId('import-file').setInputFiles(seedFile(file))
  await page.getByRole('dialog').getByRole('button', { name: 'Import', exact: true }).click()
}

test('practice, resume, submit, history, mistake drill and interleaved mix', async ({ page }) => {
  await registerAndLogin(page)
  await page.getByRole('button', { name: 'Thêm môn học' }).first().click()
  await page.getByLabel('Tên môn học').fill('Học tập')
  await page.getByRole('dialog').getByRole('button', { name: 'Thêm môn học' }).click()
  await page.getByRole('navigation', { name: 'Điều hướng chính' }).getByRole('link', { name: 'Trang chủ' }).click()
  await page.getByRole('link', { name: /Học tập/ }).first().click()

  await importBank(page, 'itss_uml.json')
  await page.getByText('76 mục').click()
  await expect(page.getByRole('heading', { name: 'UML Trắc nghiệm' })).toBeVisible()

  // start the quick template and answer until two answers are given and at least one is wrong
  await page.getByRole('button', { name: /Luyện tập nhanh \(10 câu\)/ }).click()
  await expect(page).toHaveURL(/\/exam\//)
  await expect(page.getByRole('radio').first()).toBeVisible()
  let answered = 0
  let wrong = 0
  for (let i = 0; i < 10 && (answered < 2 || wrong < 1); i++) {
    const saved = page.waitForResponse(r => r.request().method() === 'PATCH' && r.url().includes('/sessions/'))
    await page.getByRole('radio').first().check()
    await saved
    await page.getByRole('button', { name: 'Kiểm tra đáp án' }).click()
    answered++
    if (await page.getByText('Chưa đúng.').isVisible()) wrong++
    await page.getByRole('button', { name: 'Câu tiếp' }).click()
  }
  expect(wrong).toBeGreaterThan(0)

  // the first answer survives a reload
  await page.reload()
  await expect(page.getByRole('radio').first()).toBeChecked()

  // flag and Feynman note live in the inspector
  await page.getByRole('button', { name: 'Đánh dấu câu này' }).click()
  await expect(page.getByRole('button', { name: 'Bỏ đánh dấu câu này' })).toBeVisible()
  await page.getByLabel('Giải thích theo cách của bạn').fill('ghi chú thử')
  await page.getByText('Thời gian đã làm').click()
  await expect(page.getByText('Đã lưu')).toBeVisible()

  // submit
  await page.getByRole('button', { name: 'Nộp bài' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Nộp bài' }).click()
  await expect(page).toHaveURL(/\/result\//)
  await expect(page.getByRole('heading', { name: 'Kết quả bài thi' })).toBeVisible()
  await expect(page.getByText('Chưa làm')).toBeVisible()

  // review page lists every question of the session
  await page.getByRole('button', { name: 'Xem lại bài làm' }).click()
  await expect(page.getByTestId('review-item')).toHaveCount(10)

  // history
  await page.getByRole('link', { name: 'Lịch sử thi' }).first().click()
  await page.getByRole('button', { name: 'Đã hoàn thành' }).click()
  await expect(page.getByText(/Điểm: \d+% \(\d+\/10\)/)).toBeVisible()

  // wrong answers feed the drill
  await page.getByRole('navigation', { name: 'Điều hướng chính' }).getByRole('link', { name: 'Trang chủ' }).click()
  await page.getByRole('link', { name: /Học tập/ }).first().click()
  await page.getByText('UML Trắc nghiệm').click()
  await page.getByRole('tab', { name: 'Câu hay sai' }).click()
  await expect(page.getByText(/Sai \d+\/\d+ lượt/).first()).toBeVisible()
  await page.getByRole('button', { name: /^Ôn tập \d+ câu hay sai$/ }).click()
  await expect(page).toHaveURL(/\/exam\//)
  await expect(page.getByRole('heading', { name: /^Ôn tập \d+ câu hay sai$/ })).toBeVisible()

  // interleaved mix on the multi-chapter bank
  await page.goto('/exams')
  await page.getByRole('link', { name: /Học tập/ }).first().click()
  await importBank(page, 'ITNihongo2.json')
  await page.getByText('56 mục').click()
  await page.getByRole('button', { name: 'Trộn xen kẽ' }).click()
  await page.getByRole('dialog').getByRole('button', { name: 'Bắt đầu' }).click()
  await expect(page).toHaveURL(/\/exam\//)
  await expect(page.getByRole('heading', { name: 'Trộn xen kẽ 20 câu · 13 chương' })).toBeVisible()
})
