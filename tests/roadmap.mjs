import {chromium} from 'playwright-core'
import assert from 'node:assert/strict'
import {readFileSync} from 'node:fs'
const browser=await chromium.launch({executablePath:process.env.CHROME||'/usr/bin/chromium',args:['--no-sandbox']})
try{
const page=await browser.newPage()
await page.setContent(readFileSync(process.argv[2],'utf8'))
await page.evaluate(()=>document.fonts.ready)
for(const width of [1280,390]){
  await page.setViewportSize({width,height:910})
  assert.equal(await page.locator('details').count(),9)
  await page.screenshot({path:'../scratch/roadmap-'+width+'.png'})
  await page.click('#expand')
  assert.equal(await page.locator('details[open]').count(),9)
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth),width)
  await page.click('[data-filter=planned]')
  assert.equal(await page.locator('details:visible').count(),3)
  await page.click('[data-filter=all]')
  await page.click('#expand')
  await page.locator('summary').nth(1).click()
}
console.log('PASS: roadmap filters, text layout and disclosure at desktop and mobile widths')
} finally {await browser.close()}
