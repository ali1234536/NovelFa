<script lang="ts">
  import {onMount,tick} from 'svelte'
  import ArrowRight from "lucide-svelte/icons/arrow-right"
  import ChevronRight from "lucide-svelte/icons/chevron-right"
  import ChevronLeft from "lucide-svelte/icons/chevron-left"
  import Bookmark from "lucide-svelte/icons/bookmark"
  import BookOpen from "lucide-svelte/icons/book-open"
  import Search from "lucide-svelte/icons/search"
  import Maximize2 from "lucide-svelte/icons/maximize-2"
  import Minimize2 from "lucide-svelte/icons/minimize-2"
  import List from "lucide-svelte/icons/list"
  import Settings2 from "lucide-svelte/icons/settings-2"
  import X from "lucide-svelte/icons/x"
  import Plus from "lucide-svelte/icons/plus"
  import Minus from "lucide-svelte/icons/minus"
  import Trash2 from "lucide-svelte/icons/trash-2"
  import Check from "lucide-svelte/icons/check"
  import Highlighter from "lucide-svelte/icons/highlighter"
  import {type Book,type Prefs,type Mark,bytes,decode,imageUrl,today,num,normal} from './api'
  import {chapter,markMatches} from './content'
  import {displayText,excerpt,paintHighlights,pdfTask,quoteCard,selectionRange,textAt} from './reading'
  import {download} from './records'
  import Volume from 'lucide-svelte/icons/volume-2'
  import Square from 'lucide-svelte/icons/square'
  import ImageIcon from 'lucide-svelte/icons/image'
  import Pencil from 'lucide-svelte/icons/pencil'
  import {type Style,command,upload} from './api'
  import type {PDFDocumentProxy,RenderTask,PDFDocumentLoadingTask} from 'pdfjs-dist'
  export let book:Book
  export let prefs:Prefs
  export let back:()=>void
  export let save:(book:Book)=>Promise<void>
  export let settings:()=>Promise<void>
  export let toast:(msg:string)=>void
  let pos=book.state.index||0,ratio=book.state.ratio||0,total=book.chapters.length
  const pdf=book.kind==='pdf', visual=pdf||book.kind==='cbz'
  const unit=visual?'صفحه':'بخش'
  let pane='',zoom=100,focus=false,loading=true,error='',sectionFilter='',query='',findField:HTMLInputElement
  let area:HTMLElement,content:HTMLElement,seq=0
  let matches:HTMLElement[]=[],match=0
  let cleanup=()=>{},storeTimer:number,lastRead=Date.now()
  let doc:PDFDocumentProxy, render:RenderTask|undefined,task:PDFDocumentLoadingTask|undefined
  let moving=false,savedText='',picked:ReturnType<typeof selectionRange>
  let locked=false,fontPicker:HTMLInputElement,fonts:{name:string,id:string}[]=[]
  const registered=new Map<string,FontFace>()
  async function fontLoad(font:string,source?:ArrayBuffer){
    if(!font.startsWith('NF')||registered.has(font))return
    const data=source||await bytes('font',font.slice(2))
    if(dead)return
    const face=await new FontFace(font,data).load()
    if(dead)return
    registered.set(font,face)
    document.fonts.add(face)
    resize()
  }
  async function setFont(){
    try{await fontLoad(style.font)}
    catch{style.font='Vazir';toast('قلم قابل خواندن نیست.')}
    changePrefs()
  }
  async function addFont(){
    const f=fontPicker.files?.[0]
    if(!f)return
    fontPicker.value=''
    try{
      if(!/\.(ttf|otf)$/i.test(f.name)||f.size>8*1024*1024)throw Error('فایل TTF یا OTF تا ۸ مگابایت انتخاب کنید.')
      const data=await f.arrayBuffer()
      await new FontFace('TestFont',data).load()
      const result=await upload(f.name,data)
      fonts=await command('fonts')
      style.font='NF'+result.id
      await setFont()
    }catch(e){toast('افزودن قلم ممکن نشد. '+String(e))}
  }
  async function forgetFont(){
    const old=style.font
    if(!old.startsWith('NF'))return
    try{
      await command('forgetFont',old.slice(2))
      fonts=fonts.filter(f=>'NF'+f.id!==old)
      style.font='Vazir';changePrefs()
    }catch(e){toast(String(e))}
  }
  function thumbnail(canvas:HTMLCanvasElement){
    if(locked||book.cover||pos!==0||canvas.width<=0||canvas.height<=0)return
    const mini=document.createElement('canvas')
    const factor=Math.min(250/canvas.width,360/canvas.height)
    mini.width=Math.max(1,Math.round(canvas.width*factor));mini.height=Math.max(1,Math.round(canvas.height*factor))
    mini.getContext('2d')?.drawImage(canvas,0,0,mini.width,mini.height)
    command('thumb',book.id,mini.toDataURL('image/jpeg',.78)).then(()=>book.cover='thumb').catch(()=>{})
  }
  let password='',passwordError=false,confirmPassword:((pw:string)=>void)|undefined
  let passDialog:HTMLDialogElement,info:HTMLDialogElement,detail='',card='',editing:Mark|undefined,noteText=''
  let results:{i:number,s:string}[]=[],scanning=false,scanSeq=0,scanned=0,wholeQuery=''
  let speaking=false,utterance:SpeechSynthesisUtterance|undefined,voiceSeq=0
  let edgeTime=0
  const defaultStyle=():Style=>({paper:prefs.paper,size:prefs.size,width:prefs.width,font:prefs.font,spacing:prefs.spacing,gap:prefs.gap})
  let style={...(book.state.style||defaultStyle())}
  function annotate(m:Mark){editing=m;noteText=m.note||'';detail='';card='';info.showModal()}
  function storeNote(){
    if(!editing)return
    editing.note=noteText.trim()
    book.state.marks=[...marks];save(book);info.close()
  }
  function share(m:Mark){editing=undefined;card=quoteCard(m,book.title);info.showModal()}
  function footnote(text:string){
    if(!prefs.notes||!text||text.length>3000)return false
    editing=undefined;card='';detail=text;info.showModal();return true
  }
  function stopSpeech(){
    voiceSeq++
    if(speaking)window.speechSynthesis?.cancel()
    speaking=false;utterance=undefined
  }
  function speak(){
    if(speaking){stopSpeech();return}
    const text=(savedText||content.innerText).trim()
    const lang=/[آ-ی]/.test(text)?'fa':'en'
    const voice=window.speechSynthesis?.getVoices().find(v=>v.localService&&v.lang.toLowerCase().startsWith(lang))
    if(!voice||!text){toast('صدای محلی مناسب این زبان روی سیستم در دسترس نیست.');return}
    let offset=0
    const token=++voiceSeq
    const next=()=>{
      if(token!==voiceSeq)return
      if(offset>=text.length){speaking=false;return}
      const end=Math.min(text.length,offset+190)
      const space=text.lastIndexOf(' ',end)
      const to=end===text.length||space<=offset?end:space
      const part=text.slice(offset,to);offset=to
      utterance=new SpeechSynthesisUtterance(part)
      utterance.voice=voice;utterance.lang=voice.lang
      utterance.onend=next
      utterance.onerror=()=>{if(token===voiceSeq){speaking=false;toast('پخش صدا متوقف شد.')}}
      speaking=true
      window.speechSynthesis.speak(utterance)
    }
    next()
  }
  function stopScan(){scanSeq++;scanning=false}
  async function scan(){
    if(!query.trim()||loading)return
    const token=++scanSeq
    results=[];scanned=0;scanning=true;wholeQuery=query.trim()
    let missed=0
    for(let i=0;i<total&&results.length<250;i++){
      try{
        const text=await textAt(book,i,pdf?doc:undefined)
        if(token!==scanSeq)return
        const s=excerpt(text,wholeQuery)
        if(s)results=[...results,{i,s}]
      }catch{missed++}
      if(token!==scanSeq)return
      scanned=i+1
      if(i%12===0)await new Promise(resolve=>setTimeout(resolve,0))
      if(token!==scanSeq)return
    }
    scanning=false
    if(missed)toast(num(missed)+' بخش خوانده نشد.')
  }
  async function found(i:number){
    stopScan()
    const text=wholeQuery
    await load(i)
    if(dead||error)return
    query=text
    if(!pdf)find()
  }
  function highlight(){
    if(!picked)return
    const entry:Mark={...picked,index:pos,ratio,kind:'highlight'}
    book.state.marks=[entry,...marks];save(book)
    getSelection()?.removeAllRanges();savedText=''
    paintHighlights(content,book.state.marks,pos)
    toast('هایلایت ذخیره شد.')
  }
  function changeQuery(){
    stopScan();wholeQuery='';results=[]
    if(!pdf)find()
  }
  function wheel(e:WheelEvent){
    if(!prefs.continuous||loading||error||moving||!e.deltaY||Math.abs(e.deltaY)<8)return
    const forward=e.deltaY>0
    if((forward&&area.scrollHeight-area.clientHeight-area.scrollTop>2)||(!forward&&area.scrollTop>2)){edgeTime=0;return}
    if(!edgeTime){edgeTime=Date.now();return}
    if(Date.now()-edgeTime<350)return
    edgeTime=0;jump(pos+(forward?1:-1),forward?0:1)
  }
  function submitPassword(){
    const send=confirmPassword
    confirmPassword=undefined;passDialog.close();send?.(password);password=''
  }

  const label=(i:number)=>book.chapters[i]?.label||unit+' '+num(i+1)
  $: marks=book.state.marks||[]
  $: marked=marks.find(m=>!['highlight','quote'].includes(m.kind||'')&&m.index===pos&&Math.abs(m.ratio-ratio)<.015)
  $: pieces=Array.from({length:total},(_,i)=>i).filter(i=>!sectionFilter||normal(label(i)).includes(normal(sectionFilter))||String(i+1).includes(sectionFilter))
  function track(){
    const now=Date.now()
    if(!document.hidden&&document.hasFocus()&&!loading&&!error){
      if(prefs.date!==today()){prefs.date=today();prefs.seconds=0}
      const seconds=Math.max(0,Math.min((now-lastRead)/1000,16))
      prefs.seconds+=seconds
      prefs.lifetime+=seconds
      prefs.history[prefs.date]=prefs.seconds
    }
    lastRead=now
  }
  function remember(immediate=false){
    if(error||loading||!total)return
    clearTimeout(storeTimer)
    const percent=Math.floor(100*(pos+ratio)/total)
    book.state={...book.state,index:pos,ratio,pages:total,opened:Date.now(),progress:book.state.finished?100:Math.min(99,percent)}
    if(immediate)save(book)
    else storeTimer=window.setTimeout(()=>save(book),240)
  }
  function scroll(){
    if(moving||loading||error||!area)return
    const h=area.scrollHeight-area.clientHeight
    ratio=h>0?Math.min(1,Math.max(0,area.scrollTop/h)):0
    remember()
  }
  async function resize(){
    moving=true;await tick()
    if(area)area.scrollTop=ratio*(area.scrollHeight-area.clientHeight)
    moving=false
  }
  function changePrefs(){
    book.state.style={...style};save(book)
    Object.assign(prefs,style);settings();resize()
  }
  function adjust(n:number){
    if(visual){zoom=Math.max(45,Math.min(200,zoom+n*10));resize()}
    else {style.size=Math.min(44,Math.max(14,style.size+n*2));changePrefs()}
  }
  function togglePane(name:string){
    if(pane==='find'){query='';changeQuery()}
    pane=pane===name?'':name
    sectionFilter=''
    if(pane==='style'&&!visual)command('fonts').then(list=>fonts=list).catch(()=>{})
    if(pane==='toc')tick().then(()=>document.querySelector('.sections .active')?.scrollIntoView({block:'center'}))
    if(pane==='find')tick().then(()=>findField?.focus())
    resize()
  }
  async function openPdf(){
    task=await pdfTask(book,()=>dead,()=>{task?.destroy();loading=false;error='بخشی از فایل PDF خوانده نشد.'})
    if(!task||dead){task?.destroy();return}
    task.onPassword=(update:(password:string)=>void,reason:number)=>{
      if(dead)return
      locked=true;confirmPassword=update;passwordError=reason===2;password=''
      passDialog.showModal()
      tick().then(()=>passDialog.querySelector('input')?.focus())
    }
    doc=await task.promise
    total=doc.numPages
  }
  let dead=false
  async function load(i:number,r=0,anchor=''){
    const token=++seq
    edgeTime=0;stopSpeech();stopScan()
    if('highlights' in CSS)CSS.highlights.delete('reader')
    loading=true;error='';savedText='';matches=[];query='';match=0
    cleanup();cleanup=()=>{};render?.cancel()
    content.replaceChildren()
    try{
      if(pdf&&!doc)await openPdf()
      if(token!==seq||dead)return
      pos=Math.min(total-1,Math.max(0,i));ratio=r
      if(pdf){
        const page=await doc.getPage(pos+1)
        if(token!==seq)return
        const initial=page.getViewport({scale:1})
        const target=Math.min(2600,Math.max(1100,area.clientWidth*devicePixelRatio*zoom/100*1.15))
        const viewport=page.getViewport({scale:Math.min(target/initial.width,3600/initial.height,Math.sqrt(7000000/(initial.width*initial.height)))})
        const canvas=document.createElement('canvas')
        canvas.width=Math.ceil(viewport.width);canvas.height=Math.ceil(viewport.height)
        render=page.render({canvas,viewport})
        await render.promise
        render=undefined
        if(token!==seq)return
        content.append(canvas)
        requestAnimationFrame(()=>{if(!dead&&token===seq)thumbnail(canvas)})
        cleanup=()=>{canvas.width=0;canvas.height=0;page.cleanup()}
      }else{
        const data=await bytes('read',book.id,pos)
        if(token!==seq)return
        if(visual){
          const el=document.createElement('img'),src=imageUrl(data)
          el.src=src;cleanup=()=>URL.revokeObjectURL(src)
          await el.decode()
          if(token!==seq)return
          content.append(el)
        }else if(book.kind!=='epub'){
          displayText(content,decode(data),book.kind==='md')
        }else{
          const body=chapter(content,decode(data),book,pos,(next,a)=>load(next,0,a),footnote)
          cleanup=body.clear
          await body.load()
          if(token!==seq)return
          if(anchor)r=Math.max(0,Math.min(1,((body.anchors.get(anchor)?.getBoundingClientRect().top||0)-content.getBoundingClientRect().top)/Math.max(1,area.scrollHeight-area.clientHeight)))
        }
      }
      if(token!==seq)return
      ratio=r;await resize()
      if(token!==seq)return
      loading=false
      lastRead=Date.now()
      paintHighlights(content,marks,pos)
      remember(true)
      if(pane==='toc')document.querySelector('.sections .active')?.scrollIntoView({block:'nearest'})
    }catch(e){
      if(token!==seq)return
      loading=false
      error=pdf?'این PDF قابل نمایش نیست. ممکن است خراب یا رمزدار باشد.':String(e)
    }
  }
  function jump(i:number,r=0){if(i>=0&&i<total&&!loading)load(i,r)}
  function finish(){
    if(loading||error)return
    if(pos+1<total)jump(pos+1)
    else {book.state.finished=true;book.state.progress=100;exit()}
  }
  function exit(){
    track();settings();remember(true);back()
  }
  function bookmark(text=''){
    if(loading||error)return
    const entry:Mark={index:pos,ratio,text:text||label(pos),kind:text?'quote':'mark'}
    if(!text&&marked){removeMark(marked);toast('نشانک برداشته شد.');return}
    book.state.marks=[entry,...marks];save(book);toast(text?'نقل‌قول ذخیره شد.':'نشانک ذخیره شد.')
    savedText='';getSelection()?.removeAllRanges()
  }
  function removeMark(m:Mark){book.state.marks=marks.filter(t=>t!==m);save(book);paintHighlights(content,book.state.marks,pos)}
  function selection(){
    if(!content||visual)return
    picked=selectionRange(content);savedText=picked?.text||''
  }
  function changeMatch(step:number){
    if(!matches.length)return
    matches[match]?.classList.remove('found')
    match=(match+step+matches.length)%matches.length
    matches[match]?.classList.add('found');matches[match]?.scrollIntoView({block:'center'})
  }
  function find(){
    matches=markMatches(content,query)
    match=0;changeMatch(0);paintHighlights(content,marks,pos)
  }
  function key(e:KeyboardEvent){
    if(passDialog?.open||info?.open)return
    if(e.key==='Escape'){if(pane)togglePane(pane);else if(focus)focus=false;else exit();return}
    if(e.ctrlKey&&e.code==='KeyF'&&book.kind!=='cbz'){e.preventDefault();togglePane('find');return}
    if(e.ctrlKey&&e.code==='KeyD'){e.preventDefault();bookmark();return}
    if((e.target as HTMLElement)?.matches('input,select,textarea'))return
    if(e.code==='KeyB'&&!e.ctrlKey)bookmark()
    if(e.key==='ArrowLeft')jump(pos+1)
    if(e.key==='ArrowRight')jump(pos-1)
    if(e.code==='KeyF'&&!e.ctrlKey)focus=!focus
    if(e.key==='PageDown'||e.key==='PageUp'){e.preventDefault();area.scrollBy(0,area.clientHeight*(e.key==='PageUp'?-.85:.85))}
  }
  onMount(()=>{
    window.speechSynthesis?.getVoices()
    if(!visual)fontLoad(style.font).catch(()=>{style.font='Vazir'})
    load(pos,ratio)
    const every=window.setInterval(()=>{track();settings()},15000)
    const watcher=new ResizeObserver(()=>{if(!loading)resize()})
    watcher.observe(area)
    return ()=>{dead=true;seq++;for(const font of registered.values())document.fonts.delete(font);stopSpeech();stopScan();if('highlights' in CSS)CSS.highlights.delete('reader');watcher.disconnect();clearInterval(every);clearTimeout(storeTimer);cleanup();render?.cancel();task?.destroy()}
  })
</script>
<svelte:window on:keydown={key} on:blur={()=>{remember(true);track();settings()}} on:focus={()=>{lastRead=Date.now()}}/>
<svelte:document on:selectionchange={selection}/>
<section class="reader" class:focus>
  <dialog bind:this={passDialog} on:cancel|preventDefault={exit}>
    <h3>رمز PDF</h3><p>{passwordError?'رمز درست نبود. دوباره امتحان کنید.':'برای باز کردن این فایل رمز لازم است. رمز ذخیره نمی‌شود.'}</p>
    <form class="row" on:submit|preventDefault={submitPassword}>
      <input type="password" aria-label="رمز PDF" autocomplete="off" bind:value={password}/>
      <button class="primary">باز کردن</button>
      <button type="button" class="soft" on:click={exit}>بازگشت</button>
    </form>
  </dialog>
  <dialog bind:this={info}>
    <button class="close icon" aria-label="بستن" on:click={()=>info.close()}><X size={18}/></button>
    {#if editing}<h3>یادداشت من</h3>
      <textarea maxlength="500" aria-label="متن یادداشت" bind:value={noteText}></textarea>
      <button class="primary" on:click={storeNote}>ذخیرهٔ یادداشت</button>
    {:else if card}<h3>کارت نقل‌قول</h3>
      <img class="preview" src={card} alt="پیش‌نمایش کارت نقل‌قول"/>
      <button class="primary" on:click={()=>download(card,'NovelFa-Quote.png')}>ذخیرهٔ تصویر PNG</button>
    {:else}<h3>پاورقی</h3><p>{detail}</p>{/if}
  </dialog>
  <header class="readerhead">
    <button class="library" on:click={exit}><ArrowRight size={18}/>کتابخانه</button>
    <span class="sep"></span><b class="ellipsis">{book.title}</b>
    <div class="row buttons">
      <button class="icon" class:active={pane==='toc'} title="فهرست" on:click={()=>togglePane('toc')}><List size={21}/></button>
      {#if !visual}<button class="icon" class:active={speaking} title={speaking?'توقف خواندن':'خواندن با صدای محلی'} disabled={loading||!!error} on:click={speak}>{#if speaking}<Square size={16}/>{:else}<Volume size={19}/>{/if}</button>{/if}
      {#if book.kind!=='cbz'}<button class="icon" class:active={pane==='find'} title="جست‌وجو در کتاب" on:click={()=>togglePane('find')}><Search size={19}/></button>{/if}
      <button class="icon" class:active={marked} title="ثبت نشانک" on:click={()=>bookmark()}><Bookmark size={20} fill={marked?'currentColor':'none'}/></button>
      <button class="icon" class:active={pane==='marks'} title="نشانک‌ها و نقل‌قول‌ها" on:click={()=>togglePane('marks')}><BookOpen size={20}/></button>
      <button class="icon" class:active={pane==='style'} title="تنظیمات مطالعه" on:click={()=>togglePane('style')}><Settings2 size={20}/></button>
      <button class="icon" title="حالت تمرکز" on:click={()=>focus=true}><Maximize2 size={18}/></button>
    </div>
  </header>
  <div class="pagewrap">
    {#if pane&&!focus}
    <aside class="panel">
      <div class="between"><h3>{{toc:'فهرست',marks:'نشانک‌ها و نقل‌قول‌ها',style:'تنظیمات مطالعه',find:'جست‌وجو در کتاب'}[pane]}</h3><button class="icon" title="بستن پنل" on:click={()=>togglePane(pane)}><X size={18}/></button></div>
      {#if pane==='toc'}
        <input type="search" bind:value={sectionFilter} placeholder="شماره یا عنوان…" />
        <div class="sections">
        {#each pieces as i}
          <button class="nav" class:active={pos===i} on:click={()=>jump(i)}><small>{num(i+1)}</small><span class="ellipsis" dir="auto">{label(i)}</span></button>
        {:else}<p>موردی پیدا نشد.</p>{/each}
        </div>
      {:else if pane==='marks'}
        {#each marks as m}
          <div class="row markrow"><button class="marktext" on:click={()=>jump(m.index,m.ratio)}><small>{m.kind==='highlight'?'هایلایت · ':m.kind==='quote'?'نقل‌قول · ':''}{unit} {num(m.index+1)}</small>{m.text}{#if m.note}<em>{m.note}</em>{/if}</button>
          <div class="row">
          <button class="icon" title="ویرایش یادداشت" on:click={()=>annotate(m)}><Pencil size={16}/></button>
          {#if m.kind==='highlight'||m.kind==='quote'}<button class="icon" title="کارت نقل‌قول" on:click={()=>share(m)}><ImageIcon size={17}/></button>{/if}
          <button class="icon danger" title="حذف نشانک" on:click={()=>removeMark(m)}><Trash2 size={16}/></button></div></div>
        {:else}<p>برای ذخیرهٔ محل مطالعه از دکمهٔ نشانک استفاده کنید.{visual?'':' برای ثبت نقل‌قول، متن را انتخاب کنید.'}</p>{/each}
      {:else if pane==='find'}
        <form on:submit|preventDefault={scan}><input type="search" bind:this={findField} bind:value={query} on:input={()=>tick().then(changeQuery)} placeholder="عبارت مورد نظر…" /></form>
        {#if query&&!pdf}<small>در بخش باز</small><div class="between"><span>{num(matches.length?match+1:0)} از {num(matches.length)}</span><button class="icon" title="قبلی" on:click={()=>changeMatch(-1)}><ChevronRight size={20}/></button><button class="icon" title="بعدی" on:click={()=>changeMatch(1)}><ChevronLeft size={20}/></button></div>{/if}
        <button class="soft full" disabled={!query.trim()||loading} on:click={()=>scanning?stopScan():scan()}>{scanning?'توقف جست‌وجو':'جست‌وجو در کل کتاب'}</button>
        {#if wholeQuery}<p>{num(results.length)} {unit} مطابق · {num(scanned)} از {num(total)} بررسی شد</p>
          {#each results as hit}<button class="marktext hit" on:click={()=>found(hit.i)}><small>{label(hit.i)}</small>{hit.s}</button>{/each}
          {#if results.length>=250}<small>۲۵۰ نتیجهٔ اول</small>{/if}
        {/if}
      {:else}
        {#if !visual}<h4>رنگ صفحه</h4>
        <div class="row papers">
        {#each [['dark','شب'],['sepia','کاغذی'],['day','روز']] as theme}
          <button class={theme[0]} class:chosen={style.paper===theme[0]} on:click={()=>{style.paper=theme[0];changePrefs()}}>{theme[1]}</button>
        {/each}
        </div>
        {/if}
        <h4>{visual?'بزرگ‌نمایی':'اندازهٔ متن'}</h4>
        <div class="between adjust"><button class="icon" title="بزرگ‌تر" on:click={()=>adjust(1)}><Plus size={18}/></button><b>{visual?num(zoom)+'٪':num(style.size)}</b><button class="icon" title="کوچک‌تر" on:click={()=>adjust(-1)}><Minus size={18}/></button></div>
        {#if !visual}
          <h4>قلم</h4>
          <select bind:value={style.font} aria-label="قلم" on:change={()=>tick().then(setFont)}><option value="Vazir">وزیرمتن</option><option value="Tahoma">تاهوما</option><option value="Segoe UI">Segoe UI</option><option value="serif">سریف</option>
            {#each fonts as font}<option value={'NF'+font.id}>{font.name}</option>{/each}
          </select>
          <input hidden type="file" accept=".ttf,.otf" bind:this={fontPicker} on:change={addFont}/>
          <div class="row font-tools"><button class="soft" on:click={()=>fontPicker.click()}><Plus size={16}/>افزودن قلم</button>
            {#if style.font.startsWith('NF')}<button class="icon danger" title="حذف قلم شخصی از برنامه" on:click={forgetFont}><Trash2 size={16}/></button>{/if}
          </div>
          <h4>فاصلهٔ خطوط</h4><input aria-label="فاصلهٔ خط" type="range" min="1.45" max="2.9" step=".05" bind:value={style.spacing} on:input={()=>tick().then(changePrefs)}/>
          <h4>عرض متن</h4><input aria-label="عرض متن" type="range" min="420" max="1080" step="20" bind:value={style.width} on:input={()=>tick().then(changePrefs)}/>
          <h4>فاصلهٔ بندها</h4>
          <input aria-label="فاصلهٔ بندها" type="range" min="0" max="2.5" step=".1" bind:value={style.gap} on:input={()=>tick().then(changePrefs)}/>
          {#if book.kind==='epub'}<label class="setting"><input type="checkbox" bind:checked={prefs.notes} on:change={()=>tick().then(settings)}/>پاورقی در پنجره</label>{/if}
        {/if}
        <label class="setting"><input type="checkbox" bind:checked={prefs.continuous} on:change={()=>tick().then(settings)}/>ورق زدن با چرخ ماوس در انتهای {unit}</label>
      {/if}
    </aside>
    {/if}
    <div class={'area '+style.paper} bind:this={area} on:scroll={scroll} on:wheel|passive={wheel}>
      <article bind:this={content} class="pages" class:visual style:--type={style.font} style:--limit={style.width+'px'} style:--size={style.size+'px'} style:--lh={style.spacing} style:--gap={style.gap+'em'} style:--zoom={zoom+'%'}></article>
      {#if error}<div class="empty"><p>{error}</p><button class="soft" on:click={exit}>بازگشت به کتابخانه</button></div>{/if}
    </div>
    {#if loading}<div class="wait">در حال باز کردن کتاب…</div>{/if}
    {#if focus}<button class="icon border leave" title="خروج از تمرکز" on:click={()=>focus=false}><Minimize2 size={18}/></button>{/if}
    {#if savedText&&!visual}<div class="quote row"><button class="soft" on:mousedown|preventDefault on:click={highlight}><Highlighter size={16}/>هایلایت</button><button class="primary" on:mousedown|preventDefault on:click={()=>bookmark(savedText)}>ذخیرهٔ نقل‌قول</button></div>{/if}
  </div>
  <footer class="readerfoot">
    <button disabled={!pos||loading} on:click={()=>jump(pos-1)}><ChevronRight size={18}/>{unit} قبل</button>
    <div class="range"><span class="ellipsis">{unit} {num(pos+1)} از {num(total)}</span>
      <input aria-label="انتخاب بخش یا صفحه" type="range" min="1" max={Math.max(1,total)} disabled={total<=1||loading} value={pos+1} on:change={(e)=>jump(Number(e.currentTarget.value)-1)}/>
      <span>{num(book.state.progress||0)}٪</span>
    </div>
    <button disabled={loading||!!error&&pos+1>=total} on:click={finish}>{#if pos+1<total}{unit} بعد <ChevronLeft size={18}/>{:else}پایان کتاب <Check size={18}/>{/if}</button>
  </footer>
  {#if focus}<button class="icon border next" title="بعدی" on:click={finish}><ChevronLeft size={20}/></button><button class="icon border prev" title="قبلی" disabled={!pos} on:click={()=>jump(pos-1)}><ChevronRight size={20}/></button>{/if}
</section>
<style>
  .reader{display:flex;flex-direction:column;width:100%;background:var(--side)}
  .readerhead,.readerfoot,.range{display:flex;align-items:center;gap:18px}
  .readerhead,.readerfoot{padding:0 24px;min-height:66px;border-bottom:1px solid var(--line)}
  .readerfoot{border:none;border-top:1px solid var(--line);min-height:60px;justify-content:space-between}
  .range{flex:1;max-width:570px;color:var(--muted);font-size:13px;white-space:nowrap}
  .range input{flex:1;direction:rtl}
  .readerfoot button,.library{font-weight:600;color:var(--accent);padding:9px;white-space:nowrap}
  .readerfoot button:hover,.library:hover{background:var(--active)}
  .sep{height:20px;border-left:1px solid var(--line)}
  .buttons{margin-right:auto;gap:6px}
  .pagewrap{display:flex;position:relative;min-height:0;flex:1}
  .panel{padding:14px 17px;border-left:1px solid var(--line);width:271px;flex-shrink:0;overflow:auto}
  .panel h3{font-size:16px}.panel h4{padding:20px 0 9px}
  .panel p{line-height:2;color:var(--muted);padding-top:15px}
  .panel input[type=search],.adjust,.panel select{padding:9px 11px;border:1px solid var(--line);border-radius:10px;width:100%;background:var(--back)}
  .panel input[type=search]{margin:15px 0}
  .panel .nav{padding:9px 12px}
  .panel .nav small{margin:0}
  .adjust{padding:3px 8px}
  .markrow{border-bottom:1px solid var(--line);padding:10px 0}
  .marktext{flex-direction:column;align-items:start;text-align:right;overflow-wrap:anywhere;flex:1;min-width:0}
  .marktext:hover{color:var(--accent)}
  .area{flex:1;overflow:auto;min-width:0;overflow-anchor:none}
  .pages{font-family:var(--type),Vazir,sans-serif;font-size:var(--size);line-height:var(--lh);padding:38px 0 68px;width:min(var(--limit),90%);margin:0 auto;overflow-wrap:anywhere;user-select:text}
  .pages.visual{width:var(--zoom);padding:14px 0}
  .pages :global(h1),.pages :global(h2),.pages :global(h3){margin:0 0 1em;text-align:start;line-height:1.7}
  .pages :global(h3){font-size:1.15em}
  .pages :global(p){margin:0 0 var(--gap)}
  .pages :global(p:last-child){margin-bottom:0}
  .pages :global(a){color:inherit;text-decoration:underline;text-underline-offset:4px}
  .pages :global(blockquote){margin:1em;padding-inline-start:1em;border-inline-start:3px solid var(--btn)}
  .pages :global(.plain){white-space:pre-wrap;unicode-bidi:plaintext;text-align:start}
  .pages :global(pre){white-space:pre-wrap}
  .pages :global(img:not([hidden])),.pages :global(canvas){max-width:100%;height:auto;margin:0 auto;display:block}
  .visual :global(canvas),.visual :global(img){width:100%}
  .pages :global(.found){background:orange}
  .pages :global(table){max-width:100%;overflow:auto;display:block}
  .dark{background:#14131e;color:#e2dfef}.sepia{background:#f3e8ce;color:#483825}.day{background:#fff;color:#20202b}
  .papers button{flex:1;padding:10px 0;border:1px solid var(--line)}
  .papers .chosen{outline:2px solid var(--accent);outline-offset:2px}
  .wait,.quote{position:absolute;bottom:25px;left:50%;transform:translateX(-50%);padding:10px 20px;border-radius:12px}
  .wait{background:var(--soft)}
  .focus header,.focus footer{display:none}
  .leave,.prev,.next{position:absolute;top:18px;left:14px;opacity:.55}
  .prev{left:auto;right:14px}.next,.prev{top:48%}
  .leave:hover,.prev:hover,.next:hover{opacity:1}
  .markrow{display:block}.markrow .row{gap:0;justify-content:flex-end}
  .marktext em{border-right:2px solid var(--btn);padding-right:9px;font-style:normal;color:var(--accent)}
  .preview{width:100%;max-height:50vh;object-fit:contain;margin-bottom:15px}
  .hit{padding:12px 0;border-bottom:1px solid var(--line);width:100%;line-height:1.9}
  .full{width:100%;margin-top:10px}
  .setting{display:flex;gap:8px;align-items:center;padding:12px 0;cursor:pointer}
  .setting input{accent-color:var(--btn)}
  textarea{border:1px solid var(--line);background:var(--back);border-radius:11px;font:inherit;padding:12px;width:100%;height:120px;color:var(--text);margin-bottom:12px}
  :global(::highlight(reader)){background:#ffc66a;color:#362703}
  .quote{background:var(--side);border:1px solid var(--line);box-shadow:0 8px 26px #0003;padding:8px}
  .readerhead,.readerfoot{flex-shrink:0}
  .reader{min-width:0}
  .font-tools{margin-top:12px}.font-tools .soft{font-size:13px;flex:1}
</style>
