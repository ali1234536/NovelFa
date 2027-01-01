const { chromium } =require('playwright-core')
const fs=require('node:fs')
const assert=require('node:assert/strict')
const origin='http://nfbook.localhost'
;(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROME||'/usr/bin/chromium',args:['--no-sandbox']})
 try{
 const page=await browser.newPage({viewport:{width:930,height:665}})
 const messages=[],blocked=[],errors=[],files=[]
 page.on('pageerror',e=>{errors.push(String(e));console.log('Page error',String(e))})
 page.on('console',m=>{if(m.type()==='error')console.log('CSP or rendering:',m.text().slice(0,180))})
 await page.exposeFunction('post',s=>{messages.push(JSON.parse(s))})
 await page.addInitScript(()=>{window.ipc={postMessage:s=>window.post(s)}})
 await page.route('**/*',r=>{
   const url=new URL(r.request().url())
   if(url.origin!==origin){blocked.push(url.href);return r.abort()}
   files.push(url.pathname)
   const f={
    '/':['text/html','ui/reader.html'],'/reader.js':['text/javascript','ui/reader.js'],'/purify.js':['text/javascript','assets/purify.min.js'],
    '/v.ttf':['font/ttf','assets/Vazirmatn-Regular.ttf'],
    '/files/O/font.ttf':['font/ttf','assets/Vazirmatn-Bold.ttf'],
    '/files/O/logo.png':['image/png','assets/AppLogo.png']
   }[url.pathname]
   if(url.pathname==='/files/O/text.css')return r.fulfill({contentType:'text/css',body:"@font-face{font-family:Custom;src:url('./font.ttf')} .bookTheme .colored{color:rgb(40, 175, 111);font-family:Custom} body{background-image:url(https://blocked.invalid/style.png)}"})
   if(f)return r.fulfill({contentType:f[0],body:fs.readFileSync(f[1])})
   return r.fulfill({status:404})
 })
 await page.goto(origin+'/')
 const waitFor=async f=>{for(let i=0;i<100;i++){if(f())return;await page.waitForTimeout(90)}throw Error(JSON.stringify({messages,files,blocked,errors}))}
 await waitFor(()=>messages.some(x=>x.type==='ready'))
 const send=(data)=>page.evaluate(data=>window.reader.display(data),data)
 const html=`<html><head><link rel="stylesheet" href="../text.css"><style>.inline{font-weight:bold}</style><script>window.parent.bad=true</script></head><body class="bookTheme" dir="rtl" onload="window.parent.bad=true"><p class="colored">سلام جهان</p><p class="inline">در کنار دریاچه <sup><a href="#fn1">۱</a></sup></p><aside id="fn1">پاورقی درست</aside><a id="next" href="../next.xhtml#note">بعدی</a><svg width="75" height="65"><circle cx="35" cy="32" r="28" fill="#e98"/><script>alert(1)</script></svg><img id="logo" width="90" src="../logo.png" onload="window.parent.bad=true"><img src="https://blocked.invalid/pic"><iframe src="https://blocked.invalid/page"></iframe><a id="bad" href="javascript:alert(1)">bad</a><div>${'<p>داستان تست است.</p>'.repeat(60)}</div></body></html>`
 const cfg={html,path:'O/ch/1.xhtml',style:{size:23,original:true,light:false,sepia:false},index:0,marks:[],ratio:0}
 await send(cfg)
 await waitFor(()=>messages.some(x=>x.type==='shown'))
 const info=await page.evaluate(()=>{
   const d=document.querySelector('iframe').contentDocument
   if(d.body.hasAttribute('onload')||d.body.dir!=='rtl')throw Error('unsafe body')
   return {tag:d.body.innerHTML.slice(0,450),script:d.querySelectorAll('script,iframe,[onload],#bad[href]').length,svg:d.querySelectorAll('svg circle').length,css:d.defaultView.getComputedStyle(d.querySelector('.colored')).color,font:d.fonts.check('16px Custom'),bold:d.defaultView.getComputedStyle(d.querySelector('.inline')).fontWeight,width:d.querySelector('#logo').naturalWidth,bad:!!window.bad}
 })
 console.log(info,files)
 assert.equal(info.script,0);assert.equal(info.bad,false);assert.equal(info.svg,1);assert.equal(info.css,'rgb(40, 175, 111)');assert.equal(info.bold,'700');assert(info.width>0);assert(files.includes('/files/O/font.ttf'))
 await page.evaluate(()=>document.querySelector('iframe').contentDocument.querySelector('sup a').click())
 assert.match(await page.innerText('#popover span'),/پاورقی درست/)
 await page.evaluate(()=>{const d=document.querySelector('iframe').contentDocument;d.querySelector('#next').click();const r=d.createRange();r.selectNodeContents(d.querySelector('.colored'));d.getSelection().addRange(r);window.reader.quote()})
 await waitFor(()=>messages.some(x=>x.type==='quote'))
 assert.equal(messages.find(m=>m.type==='jump').path,'O/next.xhtml')
 const quote=messages.find(m=>m.type==='quote')
 assert.equal(quote.text,'سلام جهان')
 await send({...cfg,index:1,marks:[quote],ratio:.55,style:{size:23,original:false,sepia:true}})
 await waitFor(()=>messages.some(m=>m.type==='scroll'&&m.index===1&&m.ratio>.5))
 assert.equal(await page.evaluate(()=>document.querySelector('iframe').contentWindow.CSS.highlights.get('saved').size),1)
 const turn=delta=>page.evaluate(delta=>window.reader.turn(delta),delta)
 const latest=(index,type='scroll')=>messages.findLast(m=>m.index===index&&m.type===type)
 for(const [index,dir] of [[2,'rtl'],[3,'ltr']]){
   const pagedStyle={paged:true,size:22,spacing:1.9,width:620,font:0}
   const body=Array.from({length:75},(_,i)=>'<p id="p'+i+'">'+i+' '+(dir==='rtl'?'در راه خانه باران گرفته بود. ':'Walking home in the rain. ').repeat(4)+'</p>').join('')
   const sample={...cfg,html:'<html dir="'+dir+'"><body>'+body+'</body></html>',index,style:pagedStyle}
   await send(sample)
   await waitFor(()=>latest(index))
   const initial=latest(index)
   console.log('paging',dir,initial)
   assert(initial.pages>5);assert.equal(initial.current,1)
   const firstLine=()=>page.evaluate(()=>{
     const d=document.querySelector('iframe').contentDocument
     return [...d.querySelectorAll('p')].find(n=>[...n.getClientRects()].some(r=>r.left>=-1&&r.right<=d.defaultView.innerWidth+1))?.id
   })
   assert.equal(await firstLine(),'p0')
   await turn(1)
   await waitFor(()=>latest(index)?.current===2)
   assert.notEqual(await firstLine(),'p0')
   await turn(-1);await turn(-1)
   await waitFor(()=>latest(index,'edge')?.delta===-1)
   await send({...sample,index:index+10,ratio:1})
   await waitFor(()=>latest(index+10))
   assert.equal(latest(index+10).current,initial.pages)
   await turn(1)
   await waitFor(()=>latest(index+10,'edge')?.delta===1)
   await send({...sample,index:index+20,anchor:'p44'})
   await waitFor(()=>latest(index+20))
   const inView=()=>page.evaluate(()=>{
     const d=document.querySelector('iframe').contentDocument
     return [...d.querySelector('#p44').getClientRects()].some(r=>r.left>=-1&&r.right<=d.defaultView.innerWidth+1)
   })
   assert(await inView())
   const last=latest(index+20).ratio
   await page.setViewportSize({width:720,height:595})
   await page.waitForTimeout(220)
   assert(Math.abs(latest(index+20).ratio-last)<.12)
   await page.evaluate(s=>window.reader.style({...s,size:32,font:1,spacing:2.4}),pagedStyle)
   await page.waitForTimeout(150)
   assert(latest(index+20).pages>initial.pages)
   assert(Math.abs(latest(index+20).ratio-last)<.15)
   await page.evaluate(s=>window.reader.style({...s,paged:false}),pagedStyle)
   await page.waitForTimeout(120)
   assert.equal(latest(index+20).pages,1)
   assert(Math.abs(latest(index+20).ratio-last)<.15)
   await page.setViewportSize({width:930,height:665})
 }
 console.log('PASS RTL and LTR pagination, navigation, restoration, resizing and text reflow')
 assert.deepEqual(blocked,[]);assert.deepEqual(errors,[])
 console.log('PASS: local CSS, font, image, SVG, footnote, internal navigation, quotes, highlights, resume, script and network isolation')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
