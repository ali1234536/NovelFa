import {phase2} from './phase2.mjs'
import {chromium} from 'playwright-core'
import {readFileSync as read,mkdtempSync} from 'node:fs'
import {tmpdir} from 'node:os'
import {join,extname} from 'node:path'
import {spawnSync} from 'node:child_process'
import {createServer} from 'node:http'
import assert from 'node:assert/strict'

const folder=mkdtempSync(join(tmpdir(),'novelfa-'))
const probe=process.env.PROBE||'src-tauri/target/debug/examples/probe'
const csp=JSON.parse(read('src-tauri/tauri.conf.json')).app.security.csp
const server=createServer((req,res)=>{
  try{
    let pathname=new URL(req.url,'http://127.0.0.1').pathname
    if(pathname==='/')pathname='/index.html'
    const types={'.html':'text/html','.css':'text/css','.js':'text/javascript','.mjs':'text/javascript','.png':'image/png','.svg':'image/svg+xml','.ttf':'font/ttf','.wasm':'application/wasm'}
    res.setHeader('Content-Security-Policy',csp)
    res.setHeader('Content-Type',types[extname(pathname)]||'application/octet-stream')
    res.end(read('dist'+pathname))
  }catch{res.writeHead(404).end()}
})
await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve))
const browser=await chromium.launch({executablePath:process.env.CHROME||'/usr/bin/chromium',args:['--no-sandbox']})
const page=await browser.newPage({viewport:{width:1240,height:800}})
page.setDefaultTimeout(30000)
let failures=[]
page.on('pageerror',e=>{failures.push(e);console.error(e)})
page.on('console',m=>{if(m.type()!=='debug')console.log(m.type(),m.text().slice(0,250))})
await page.exposeFunction('callRust',(name,encoded)=>{
  const result=spawnSync(probe,name?[folder,name]:[folder],{input:Buffer.from(encoded,'base64'),maxBuffer:128e6})
  if(result.status!==0)throw Error(String(result.stderr||result.error))
  return result.stdout.toString('base64')
})
await page.addInitScript(()=>{
  window.__TAURI_INTERNALS__={invoke:async(cmd,args,opts)=>{
    if(args?.req?.op==='painted')return new TextEncoder().encode('0').buffer
    const raw=cmd==='import_book'
    const input=raw?args:new TextEncoder().encode(JSON.stringify(args.req))
    const encoded=await new Promise(resolve=>{const r=new FileReader();r.onload=()=>resolve(r.result.split(',')[1]);r.readAsDataURL(new Blob([input]))})
    const bytes=await window.callRust(raw?decodeURIComponent(opts.headers['x-book']):'',encoded)
    return Uint8Array.from(atob(bytes),s=>s.charCodeAt(0)).buffer
  }}
})
const click=sel=>page.locator(sel).first().click()
const wait=sel=>page.locator(sel).first().waitFor()
const shot=name=>page.screenshot({path:join(tmpdir(),name+'.png')})
const key=k=>page.keyboard.press(k)
try{
  await page.goto('http://127.0.0.1:'+server.address().port+'/')
  await wait('.cover img[src]')
  await page.waitForFunction(()=>document.querySelectorAll('.cover img[src]').length===5)
  await page.evaluate(()=>document.fonts.ready);await page.waitForTimeout(300);await shot('library')
  await click('.reading');await wait('.pages h2');await shot('reading')
  assert.match(await page.innerText('.pages'),/چراغی میان کاج‌ها/)
  await key('Control+f');await page.locator('.panel input').fill('چراغ');await wait('.pages mark')
  await key('Escape')
  await click('.readerfoot button:last-child')
  await page.getByText('صدای پارو',{exact:true}).first().waitFor()
  await click('[title="ثبت نشانک"]');await wait('[title="ثبت نشانک"].active')
  await click('[title="تنظیمات مطالعه"]');await click('.papers .sepia');await click('[title="بزرگ‌تر"]')
  await shot('prefs')
  await click('.library')
  await click('.love')
  await click('.more');await click('dialog button:has-text("افزودن به مجموعه")')
  await page.locator('dialog input').fill('خواندنی');await click('dialog form button');await click('dialog button:has-text("انجام شد")')
  await click('button.nav:has-text("خواندنی")');assert.equal(await page.locator('.open').count(),1)
  await page.waitForTimeout(500);await page.reload();await wait('.reading')
  await click('.reading');await wait('.pages h2')
  assert.match(await page.innerText('.pages'),/صدای پارو/)
  assert.equal(await page.locator('.area.sepia').count(),1)
  assert.equal(await page.locator('[title="ثبت نشانک"].active').count(),1)
  await click('.library')
  console.log('PASS: library / EPUB / search / style / bookmarks / resume / groups')
  await page.locator('input[accept*=epub]').setInputFiles([{name:'برگ.txt',mimeType:'text/plain',buffer:Buffer.from('این یک آزمون است.\n'.repeat(5000))}])
  await wait('.open[title="برگ"]');await click('.open[title="برگ"]')
  await wait('.plain');await page.locator('.area').evaluate(n=>n.scrollTop=4200);await page.waitForTimeout(300)
  await click('.library');await click('.open[title="برگ"]');await wait('.plain')
  assert.ok(await page.locator('.area').evaluate(n=>n.scrollTop>4000))
  await click('.library')
  await page.locator('input[accept*=epub]').setInputFiles([join(tmpdir(),'pages.pdf'),join(tmpdir(),'comic.cbz'),join(tmpdir(),'mixed.epub')])
  await wait('.open[title="pages"]')
  await click('.open[title="pages"]');await wait('.pages canvas');await shot('pdf')
  await click('.readerfoot button:last-child');await wait('.pages canvas')
  assert.match(await page.innerText('.range'),/۲ از ۲/)
  await click('.library')
  await click('.open[title="comic"]');await wait('.pages img');await click('.library')
  await click('.open[title="mixed"]');await wait('.pages img[src]')
  assert.equal(await page.locator('.pages script, .pages iframe, .pages [onclick]').count(),0)
  assert.equal(await page.locator('.pages img[src]').count(),1)
  await click('.library');await click('.more');await click('dialog button:has-text("حذف از کتابخانه")');await click('dialog .danger')
  await page.locator('.open[title="mixed"]').waitFor({state:'detached'})
  await page.setViewportSize({width:850,height:570});await click('.border');await page.waitForTimeout(400);await shot('compact')
  assert.equal(failures.length,0)
  console.log('PASS: TXT scroll resume / PDF / CBZ / EPUB image and sanitization / remove')
  await phase2({page,click,wait,shot,key});assert.equal(failures.length,0)
} catch(e){
  console.log((await page.locator('body').innerText()).slice(0,580))
  await shot('error');throw e
} finally {await browser.close();server.close()}
