'use strict'
;(()=>{
  const frame=document.querySelector('iframe'),popup=document.querySelector('#popover')
  const send=(type,extra={})=>window.ipc.postMessage(JSON.stringify({type,...extra}))
  const urlPath=p=>'/files/'+p.split('/').map(encodeURIComponent).join('/')
  let page,active=false,serial=0,timer,rule,offset=0
  const doc=()=>frame.contentDocument
  const win=()=>frame.contentWindow
  const height=()=>Math.max(0,doc().documentElement.scrollHeight-frame.clientHeight)
  const close=()=>popup.hidden=true
  const pop=text=>{popup.querySelector('span').textContent=text.slice(0,4000);popup.hidden=false}
  popup.querySelector('button').onclick=close
  let current=0,pages=1,layout=0,wheelAt=0
  const paged=()=>!!page?.style?.paged
  const rtl=()=>win().getComputedStyle(doc().body).direction==='rtl'
  const viewport=()=>Math.max(1,frame.clientWidth)
  const clamp=(value,a,b)=>Math.min(b,Math.max(a,Number(value)||0))
  function metrics(){
    const body=doc().body
    pages=paged()?Math.max(1,Math.round(body.scrollWidth/viewport())):1
    current=paged()?clamp(Math.round(Math.abs(body.scrollLeft)/viewport()),0,pages-1):0
    offset=paged()?current/Math.max(1,pages-1):clamp(win().scrollY/Math.max(1,height()),0,1)
  }
  function report(){
    if(!active)return
    metrics()
    send('scroll',{index:page.index,ratio:offset,current:current+1,pages})
  }
  function position(){
    if(!active)return
    clearTimeout(timer)
    timer=setTimeout(report,55)
  }
  function moveTo(index){
    const body=doc().body
    body.scrollLeft=(rtl()?-1:1)*viewport()*clamp(index,0,pages-1)
    report()
  }
  function restore(ratio){
    metrics()
    if(paged())moveTo(Math.round((pages-1)*ratio))
    else win().scrollTo(0,height()*ratio)
  }
  function locate(rect){
    if(paged()){
      metrics()
      const x=rtl()?viewport()-rect.right:rect.left
      moveTo(current+Math.floor((x+0.1)/viewport()))
    }else win().scrollBy(0,rect.top-frame.clientHeight/4)
  }
  function turn(delta){
    if(!active||!paged())return
    metrics()
    const next=current+delta
    if(next<0||next>=pages)send('edge',{index:page.index,delta})
    else moveTo(next)
  }
  function wheel(e){
    if(!active||!paged()||e.ctrlKey||!e.deltaY)return
    e.preventDefault()
    const time=performance.now()
    if(time-wheelAt<240)return
    wheelAt=time
    metrics()
    const next=current+(e.deltaY>0?1:-1)
    if(next>=0&&next<pages)moveTo(next)
  }
  // Keep a range in the first visible line to survive changes in line width.
  function capture(){
    const d=doc()
    if(!d.caretRangeFromPoint)return null
    for(let y=28;y<frame.clientHeight/2;y+=16){
      const r=d.caretRangeFromPoint(viewport()/2,y)
      if(r&&r.startContainer.nodeType===3){
        const rect=r.getBoundingClientRect()
        if(rect.bottom>=0&&rect.left>=0&&rect.right<=viewport())return r
      }
    }
    return null
  }
  function relayout(cfg){
    if(!rule||!page)return
    if(!active){style(cfg);return}
    const saved=offset,range=capture(),ticket=++layout
    style(cfg)
    const align=()=>{
      if(ticket!==layout||!active)return
      restore(saved)
      if(range&&range.startContainer.isConnected&&saved>0&&saved<1){
        const rect=range.getBoundingClientRect()
        if(paged())locate(rect)
        else win().scrollBy(0,rect.top-28)
      }
      report()
    }
    align()
    doc().fonts.ready.then(align)
  }
  const sizeObserver=new ResizeObserver(()=>{
    if(!active)return
    const saved=offset
    restore(saved)
    report()
  })
  sizeObserver.observe(frame)
  function anchor(name){return doc().getElementById(name)}
  function click(e){
    const link=e.target.closest('a')
    if(!link)return
    e.preventDefault()
    if(!link.dataset.local)return
    const path=link.dataset.local,id=link.dataset.fragment||''
    if(path!==page.path){send('jump',{path,anchor:id});return}
    const target=anchor(id)
    if(!target)return
    if(page.style.notes!==false&&(link.closest('sup')||link.dataset.note==='1'||/^(fn|note|foot)/i.test(id))){
      pop((target.closest('aside,li')||target).textContent.trim());return
    }
    locate(target.getBoundingClientRect())
  }
  function style(cfg){
    page.style=cfg
    const bg=cfg.sepia?'#f5e8cd':cfg.light?'#fffeff':'#151421'
    const fg=cfg.sepia?'#433219':cfg.light?'#232334':'#e7e4f3'
    frame.style.background=bg
    const size=clamp(cfg.size||22,14,44)
    const font=['Vazir','Tahoma','"Segoe UI"','"Times New Roman"'][cfg.font]||'Vazir'
    const spacing=clamp(cfg.spacing||2.1,1.3,3)
    const width=clamp(cfg.width||850,460,1400)
    const margin='max(5vw, calc((100vw - '+width+'px) / 2))'
    const flow=cfg.paged?`
      :root{overflow:hidden!important;height:100%!important}
      body{box-sizing:border-box!important;overflow:hidden!important;column-count:1!important;
        column-gap:calc(2 * ${margin})!important;column-fill:auto!important;
        padding:24px ${margin}!important;margin:0!important;width:100vw!important;max-width:none!important;
        height:100vh!important;min-height:0!important;scroll-behavior:auto!important}
      img,svg{max-height:calc(100vh - 50px)!important;object-fit:contain}
      p,li{orphans:2;widows:2}h1,h2,h3,h4{break-after:avoid}figure,tr,img,svg{break-inside:avoid}
    `:`
      :root{overflow-x:hidden!important;overflow-y:auto!important}
      body{margin:0 auto!important;padding:32px 0 90px!important;width:89%!important;max-width:${width}px!important}
    `
    rule.textContent=`
      @font-face{font-family:Vazir;src:url('/v.ttf');font-display:swap}
      :root{background:${bg}!important;color:${fg};font-size:${size}px!important;scrollbar-color:#70658e44 transparent;scrollbar-width:thin}
      :where(body){font:1rem/${spacing} ${font},Vazir,sans-serif}
      body{overflow-wrap:anywhere}
      img,svg{max-width:100%!important;height:auto}
      table{max-width:100%;display:block;overflow:auto}a{color:inherit;text-decoration:underline;cursor:pointer}
      ${cfg.original?'':`body,body *{font-family:${font},Vazir,sans-serif!important;color:inherit!important;background-color:transparent!important;line-height:${spacing}!important}p,div,span,li{font-size:1rem!important}`}
      ${flow}
      ::selection{background:#7c56cc;color:white}::highlight(saved){background:#ffcd70;color:#352900}
      ::highlight(found){background:#90f5e6;color:#143f36}
    `
    for(const node of doc().querySelectorAll('[data-book-style]'))node.disabled=!cfg.original
  }
  function ranges(){
    const walk=doc().createTreeWalker(doc().body,NodeFilter.SHOW_TEXT),nodes=[]
    let i=0,n
    while(n=walk.nextNode()){const start=i;i+=n.length;nodes.push({start,end:i,node:n})}
    return (begin,end)=>{
      const a=nodes.find(t=>t.end>begin),b=nodes.find(t=>t.end>=end)
      if(!a||!b||end<=begin||begin<0)return
      const r=doc().createRange();r.setStart(a.node,begin-a.start);r.setEnd(b.node,end-b.start)
      return r
    }
  }
  function highlight(marks){
    page.marks=marks
    if(!win().CSS.highlights)return
    const make=ranges(),group=new (win().Highlight)()
    for(const mark of marks){
      const r=make(mark.at,mark.at+mark.length)
      if(r&&r.toString()===mark.text)group.add(r)
    }
    win().CSS.highlights.set('saved',group)
  }
  function quote(){
    const s=win().getSelection()
    if(!s?.rangeCount||s.isCollapsed||!s.toString().trim()){send('empty');return}
    const r=s.getRangeAt(0),prefix=doc().createRange()
    prefix.selectNodeContents(doc().body);prefix.setEnd(r.startContainer,r.startOffset)
    const text=r.toString().slice(0,1000)
    send('quote',{at:prefix.toString().length,text,length:text.length,index:page.index})
    s.removeAllRanges()
  }
  function find(term){
    if(!term)return
    const clean=s=>s.toLowerCase().replace(/[يى]/g,'ی').replace(/ك/g,'ک')
    const at=clean(doc().body.textContent).indexOf(clean(term))
    if(at<0)return
    const range=ranges()(at,at+term.length)
    if(!range)return
    if(win().CSS.highlights)win().CSS.highlights.set('found',new (win().Highlight)(range))
    locate(range.getBoundingClientRect())
  }
  function onKey(e){
    if(e.key==='Enter'&&e.target.closest?.('a[data-local]')){e.preventDefault();e.target.click();return}
    if(e.key==='Escape'&&!popup.hidden){close();return}
    if(paged()&&['ArrowLeft','ArrowRight','PageDown','PageUp',' '].includes(e.key)){
      e.preventDefault()
      turn(e.key==='PageUp'||e.key==='ArrowRight'||(e.key===' '&&e.shiftKey)?-1:1)
      return
    }
    const key=e.key==='ArrowLeft'?'next':e.key==='ArrowRight'?'prev':e.key==='Escape'?'back':e.ctrlKey&&e.code==='KeyF'?'find':e.ctrlKey&&e.code==='KeyD'?'bookmark':''
    if(key){e.preventDefault();send('key',{key})}
  }
  // Template fragment parsing drops the document wrappers. Copy only the
  // direction, language and CSS hooks from the two wrappers when present.
  function documentStyle(html,d){
    const tag=(name,target)=>{
      const source=html.match(new RegExp('<'+name+'\\b([^>]*)>','i'))
      const tpl=document.createElement('template')
      if(source)tpl.innerHTML='<div '+source[1]+'></div>'
      const attrs=tpl.content.firstElementChild
      for(const key of ['dir','lang','id','class']){
        const value=attrs?.getAttribute(key)||(key==='lang'?attrs?.getAttribute('xml:lang'):null)
        if(value && value.length<512)target.setAttribute(key,value)
        else target.removeAttribute(key)
      }
    }
    tag('html',d.documentElement)
    tag('body',d.body)
    d.documentElement.dir||='rtl'
    d.documentElement.lang||='fa'
  }
  async function display(data){
    const token=++serial
    page=data;active=false;layout++;clearTimeout(timer);close()
    const d=doc()
    // Construct an inert template, sanitize before adopting nodes in the
    // sandboxed frame. The reader's own scripts live only in the parent.
    const tpl=document.createElement('template')
    tpl.innerHTML=data.html
    const safe=DOMPurify.sanitize(tpl.content,{RETURN_DOM_FRAGMENT:true,
      USE_PROFILES:{html:true,svg:true,svgFilters:true,mathMl:true},
      ALLOW_DATA_ATTR:false,ADD_TAGS:['link'],ADD_ATTR:['epub:type','xlink:href'],
      FORBID_TAGS:['base','meta','iframe','script','frame','frameset','object','embed','foreignobject','audio','video','source','picture','input','textarea','select','option','form','button','noscript','animate','set','animateMotion','animateTransform'],
      FORBID_ATTR:['srcset','ping','target','download','formaction','autofocus','contenteditable','srcdoc','http-equiv']})
    if(!safe)throw Error('sanitization failed')
    const local=new URL(urlPath(data.path),location.href)
    const base=d.createElement('base');base.href=local.href
    const csp=d.createElement('meta')
    csp.httpEquiv='Content-Security-Policy'
    csp.content="default-src 'none';script-src 'none';style-src 'self' 'unsafe-inline';img-src 'self' data:;font-src 'self' data:;frame-src 'none';form-action 'none';base-uri 'self';object-src 'none';connect-src 'none'"
    if(!d.head.querySelector('meta'))d.head.append(csp)
    d.head.querySelectorAll('style,link').forEach(n=>n.remove())
    const oldBase=d.head.querySelector('base')
    if(oldBase)oldBase.href=local.href
    else d.head.append(base)
    const loads=[]
    for(const n of [...safe.querySelectorAll('link,style')]){
      if(n.localName==='link'){
        if(n.getAttribute('rel')?.toLowerCase()!=='stylesheet'){n.remove();continue}
        let u;try{u=new URL(n.getAttribute('href'),local)}catch{}
        if(!u||u.origin!==location.origin||!u.pathname.startsWith('/files/')){n.remove();continue}
        n.href=u.href
        if(data.style.original)loads.push(new Promise(resolve=>n.onload=n.onerror=resolve))
      }
      n.dataset.bookStyle='1'
      d.head.append(n)
    }
    for(const n of safe.querySelectorAll('a')){
      const href=n.getAttribute('href')||n.getAttribute('xlink:href')
      n.removeAttribute('href');n.removeAttribute('xlink:href')
      if(!href)continue
      try{
        const u=new URL(href,local)
        if(u.origin!==location.origin||!u.pathname.startsWith('/files/'))continue
        n.dataset.local=decodeURIComponent(u.pathname.slice(7))
        n.dataset.fragment=decodeURIComponent(u.hash.slice(1))
        n.dataset.note=n.getAttribute('epub:type')==='noteref'?'1':'0'
        n.setAttribute('role','link');n.tabIndex=0
      }catch{}
    }
    for(const n of safe.querySelectorAll('img,image,use')){
      for(const attr of ['src','href','xlink:href']){
        const v=n.getAttribute(attr);if(!v||v.startsWith('#'))continue
        if(n.localName==='img'&&/^data:image\/(png|gif|webp|jpe?g);base64,/i.test(v))continue
        n.removeAttribute(attr)
        try{const u=new URL(v,local);if(u.origin===location.origin&&u.pathname.startsWith('/files/'))n.setAttribute(attr,u.href)}catch{}
      }
    }
    documentStyle(data.html,d)
    d.body.replaceChildren(safe)
    for(const el of d.body.querySelectorAll('p,h1,h2,h3,h4,li,blockquote,td'))if(!el.closest('body[dir],body [dir]'))el.setAttribute('dir','auto')
    d.body.onclick=click;d.onkeydown=onKey;win().onscroll=position
    d.body.onscroll=position
    d.addEventListener('wheel',wheel,{passive:false})
    rule=d.createElement('style');d.head.append(rule);style(data.style)
    for(const img of d.images)loads.push(img.decode().catch(()=>{}))
    void d.body.offsetHeight
    loads.push(d.fonts.ready)
    await Promise.race([Promise.allSettled(loads),new Promise(r=>setTimeout(r,1800))])
    if(serial!==token)return
    highlight(data.marks||[])
    win().CSS.highlights?.delete('found')
    win().scrollTo(0,0);d.body.scrollLeft=0
    restore(data.ratio||0)
    const target=data.anchor&&anchor(data.anchor)
    if(target)locate(target.getBoundingClientRect())
    find(data.needle)
    active=true;send('shown',{index:data.index});report()
    win().focus()
  }
  window.reader={
    display:data=>display(data).catch(e=>send('error',{why:String(e)})),
    style:relayout,turn,
    highlight,quote
  }
  window.addEventListener('load',()=>send('ready'),{once:true})
})()
