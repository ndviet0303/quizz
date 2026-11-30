import { expect, test } from '@playwright/test'
import { registerAndLogin, seedFile } from './helpers'

test('register, build a bank, import the UML seed and export it', async ({ page }) => {
  await registerAndLogin(page)
  await expect(page.getByText('Bạn chưa có môn học nào.')).toBeVisible()

  await page.getByRole('button', { name: 'Thêm môn học' }).first().click()
  await page.getByLabel('Tên môn học').fill('Kỹ thuật phần mềm')
  await page.getByRole('dialog').getByRole('button', { name: 'Thêm môn học' }).click()
  await page.getByRole('navigation', { name: 'Điều hướng chính' }).getByRole('link', { name: 'Trang chủ' }).click()
  await page.getByRole('link', { name: /Kỹ thuật phần mềm/ }).first().click()

  await page.getByRole('button', { name: 'Ngân hàng mới' }).first().click()
  await page.getByLabel('Tên ngân hàng').fill('Ngân hàng thử')
  await page.getByRole('dialog').getByRole('button', { name: 'Tạo ngân hàng' }).click()
  await expect(page).toHaveURL(/\/bank\//)

  await page.getByRole('tab', { name: 'Quản lý câu hỏi' }).click()
  await page.getByRole('button', { name: 'Thêm câu hỏi mới' }).click()
  const dialog = page.getByRole('dialog')
  await dialog.getByLabel('Câu hỏi', { exact: true }).fill('2 + 2 bằng mấy?')
  await dialog.getByRole('textbox', { name: 'Lựa chọn 1' }).fill('3')
  await dialog.getByRole('textbox', { name: 'Lựa chọn 2' }).fill('4')
  await dialog.getByLabel('Đáp án đúng: lựa chọn 2').check()
  await dialog.getByRole('button', { name: 'Lưu câu hỏi' }).click()
  await expect(page.getByText('2 + 2 bằng mấy?')).toBeVisible()

  await page.getByRole('navigation', { name: 'Điều hướng chính' }).getByRole('link', { name: 'Trang chủ' }).click()
  await page.getByRole('link', { name: /Kỹ thuật phần mềm/ }).first().click()
  await page.getByRole('button', { name: 'Import JSON / Excel' }).click()
  await page.getByTestId('import-file').setInputFiles(seedFile('itss_uml.json'))
  await page.getByRole('dialog').getByRole('button', { name: 'Import', exact: true }).click()
  await expect(page.getByText('76 mục')).toBeVisible()

  await page.getByText('76 mục').click()
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: 'Xuất JSON' }).click()
  expect((await download).suggestedFilename()).toMatch(/\.json$/)
})
