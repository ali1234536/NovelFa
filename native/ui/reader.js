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
  const position=()=>{
    if(!active)return
    const max=height()
    offset=max?Math.max(0,Math.min(1,win().scrollY/max)):0
    clearTimeout(timer)
    timer=setTimeout(()=>send('scroll',{index:page.index,ratio:offset}),60)
  }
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
    if(link.closest('sup')||link.dataset.note==='1'||/^(fn|note|foot)/i.test(id)){
      pop((target.closest('aside,li')||target).textContent.trim());return
    }
    target.scrollIntoView()
  }
  function style(cfg){
    const bg=cfg.sepia?'#f5e8cd':cfg.light?'#fffeff':'#151421'
    const fg=cfg.sepia?'#433219':cfg.light?'#232334':'#e7e4f3'
    frame.style.background=bg
    const size=Math.max(14,Math.min(44,Number(cfg.size)||22))
    rule.textContent=`
      @font-face{font-family:Vazir;src:url('/v.ttf');font-display:swap}
      :root{background:${bg}!important;color:${fg};font-size:${size}px!important;overflow-x:hidden!important;scrollbar-color:#70658e44 transparent;scrollbar-width:thin}
      body{margin:0 auto!important;padding:32px 0 90px!important;width:88%!important;max-width:850px!important;overflow-wrap:anywhere;font:1rem/2 Vazir,Segoe UI,sans-serif}
      img,svg,video{max-width:100%!important;height:auto}
      table{max-width:100%;display:block;overflow:auto}a{color:inherit;text-decoration:underline;cursor:pointer}
      ${cfg.original?'':'body,body *{font-family:Vazir,Segoe UI,sans-serif!important;color:inherit!important;background-color:transparent!important;line-height:2.1!important}p,div,span,li{font-size:1rem!important}'}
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
    win().scrollBy(0,range.getBoundingClientRect().top-frame.clientHeight/3)
  }
  function onKey(e){
    if(e.key==='Enter'&&e.target.closest?.('a[data-local]')){e.preventDefault();e.target.click();return}
    if(e.key==='Escape'&&!popup.hidden){close();return}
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
    page=data;active=false;clearTimeout(timer);close()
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
    d.head.querySelectorAll('style,link,base').forEach(n=>n.remove())
    d.head.append(base)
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
    rule=d.createElement('style');d.head.append(rule);style(data.style)
    for(const img of d.images)loads.push(img.decode().catch(()=>{}))
    void d.body.offsetHeight
    loads.push(d.fonts.ready)
    await Promise.race([Promise.allSettled(loads),new Promise(r=>setTimeout(r,1800))])
    if(serial!==token)return
    highlight(data.marks||[])
    win().CSS.highlights?.delete('found')
    win().scrollTo(0,height()*data.ratio)
    if(data.anchor)anchor(data.anchor)?.scrollIntoView()
    find(data.needle)
    active=true;position();send('shown',{index:data.index})
  }
  window.reader={
    display:data=>display(data).catch(e=>send('error',{why:String(e)})),
    style:cfg=>{if(rule){const last=offset;style(cfg);win().scrollTo(0,last*height())}},
    highlight,quote
  }
  window.addEventListener('load',()=>send('ready'),{once:true})
})()
