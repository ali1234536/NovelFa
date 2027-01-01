<script lang="ts">
  import {onMount,tick} from 'svelte'
  import Library from "lucide-svelte/icons/library"
  import Heart from "lucide-svelte/icons/heart"
  import BookOpen from "lucide-svelte/icons/book-open"
  import CircleCheckBig from "lucide-svelte/icons/circle-check-big"
  import Clock3 from "lucide-svelte/icons/clock-3"
  import Plus from "lucide-svelte/icons/plus"
  import Target from "lucide-svelte/icons/target"
  import Search from "lucide-svelte/icons/search"
  import Sun from "lucide-svelte/icons/sun"
  import Moon from "lucide-svelte/icons/moon"
  import LayoutGrid from "lucide-svelte/icons/layout-grid"
  import List from "lucide-svelte/icons/list"
  import MoreHorizontal from "lucide-svelte/icons/more-horizontal"
  import X from "lucide-svelte/icons/x"
  import Folder from "lucide-svelte/icons/folder"
  import FolderPlus from "lucide-svelte/icons/folder-plus"
  import Trash2 from "lucide-svelte/icons/trash-2"
  import BookOpenText from "lucide-svelte/icons/book-open-text"
  import ChevronLeft from "lucide-svelte/icons/chevron-left"
  import ChevronDown from "lucide-svelte/icons/chevron-down"
  import ArrowDownWideNarrow from "lucide-svelte/icons/arrow-down-wide-narrow"
  import Settings2 from "lucide-svelte/icons/settings-2"
  import Check from "lucide-svelte/icons/check"
  import Bookmark from "lucide-svelte/icons/bookmark"
  import Inbox from "lucide-svelte/icons/inbox"
  import Sparkles from "lucide-svelte/icons/sparkles"
  import BookMarked from "lucide-svelte/icons/book-marked"
  import UploadCloud from "lucide-svelte/icons/upload-cloud"
  import RotateCcw from "lucide-svelte/icons/rotate-ccw"
  import Keyboard from "lucide-svelte/icons/keyboard"
  import {type Book,type Prefs,num,normal,today,command,defaults,lazyCover,upload} from './api'
  import Pin from 'lucide-svelte/icons/pin'
  import Pencil from 'lucide-svelte/icons/pencil'
  import Chart from 'lucide-svelte/icons/chart-column'
  import HardDrive from 'lucide-svelte/icons/hard-drive'
  import {extensions,accepted} from './api'
  import Stats from './Stats.svelte'
  import {exportRecords,importRecords} from './records'
  let Reader:typeof import('./Reader.svelte').default
  let backupPath=''
  let folder:HTMLInputElement, recordPicker:HTMLInputElement
  let review:Awaited<ReturnType<typeof importRecords>>
  let nativeMs=0,uiMs=0,listMs=0,opening='',shelfTop=0,limit=40,busy=false
  let choosing=false,picked:string[]=[]
  const loadReader=()=>import('./Reader.svelte')
  function resetSelection(){choosing=false;picked=[]}
  function flip(id:string){picked=picked.includes(id)?picked.filter(k=>k!==id):[...picked,id]}
  function pin(){
    prefs.pinned=prefs.pinned.includes(heading)?prefs.pinned.filter(n=>n!==heading):[heading,...prefs.pinned]
    settings()
  }
  function pinned(groups:string[],first:string[]){return [...first.filter(g=>groups.includes(g)),...groups.filter(g=>!first.includes(g))]}

  let books:Book[]=[]
  let current:Book|null=null, selected:Book|null=null
  let prefs:Prefs={...defaults}
  let loading=true, initError='', importing='', drag=false, modal='', notification='', timer:number
  let section='all', search='', order='new', newGroup='', goal=20
  let picker:HTMLInputElement,searchField:HTMLInputElement,shelf:HTMLElement
  let frame:HTMLDialogElement
  let queue=Promise.resolve()
  const sections=[
    {id:'all',label:'همهٔ کتاب‌ها',icon:Library},
    {id:'fav',label:'علاقه‌مندی‌ها',icon:Heart},
    {id:'unread',label:'خوانده‌نشده',icon:BookOpen},
    {id:'reading',label:'در حال مطالعه',icon:BookOpen},
    {id:'done',label:'تمام‌شده',icon:CircleCheckBig},
    {id:'recent',label:'اخیراً بازشده',icon:Clock3},
    {id:'marks',label:'نشانک‌دار',icon:Bookmark},
  ]
  function matches(b:Book,k:string){
    if(k==='trash')return !!b.trashed
    if(b.trashed)return false
    const s=b.state
    if(k==='unread')return !s.opened&&!s.finished
    switch(k){
      case 'all':return true
      case 'reading':return !!s.opened&&!s.finished
      case 'recent':return !!s.opened
      case 'done':return !!s.finished
      case 'fav':return !!s.fav
      case 'marks':return !!s.marks?.length
      default:return !!s.groups?.includes(k.slice(2))
    }
  }
  const byDate=(a:Book,b:Book)=>(b.state.opened||0)-(a.state.opened||0)
  function results(all:Book[],q:string,filter:string,sort:string){
    const term=normal(q)
    const items=all.filter(b=>matches(b,filter)&&(!term||normal([b.title,b.author,b.kind].join(' ')).includes(term)))
    if(sort==='az')items.sort((a,b)=>a.title.localeCompare(b.title,'fa'))
    if(sort==='recent'||filter==='recent'&&sort==='new')items.sort(byDate)
    if(sort==='progress')items.sort((a,b)=>(b.state.progress||0)-(a.state.progress||0))
    return items
  }
  $: shown=results(books,search,section,order)
  $: active=books.filter(b=>!b.trashed)
  $: hero=active.filter(b=>!b.state.finished&&b.state.opened).sort(byDate)[0]||active.find(b=>!b.state.finished)
  $: heading=section==='all'?'کتابخانهٔ من':section==='trash'?'سطل زباله':(sections.find(x=>x.id===section)?.label||section.slice(2))
  $: mins=prefs.date===today()?Math.floor(prefs.seconds/60):0
  function toast(msg:string){notification=msg;clearTimeout(timer);timer=window.setTimeout(()=>notification='',4100)}
  function persist(op:string,id:string,data:unknown){
    const snapshot=JSON.parse(JSON.stringify(data))
    queue=queue.then(async()=>{await command(op,id,snapshot)}).catch(()=>toast('ذخیره نشد. فضای آزاد دستگاه را بررسی کنید.'))
    return queue
  }
  function settings(){prefs=prefs;return persist('prefs','',prefs)}
  function save(b:Book){books=[...books];return persist('save',b.id,b.state)}
  function toggle(b:Book){b.state.fav=!b.state.fav;save(b)}
  function theme(){prefs.theme=prefs.theme==='dark'?'light':'dark';settings()}
  function filter(id:string){resetSelection();section=id;search='';order='new';limit=40;if(shelf)shelf.scrollTop=0}
  function show(name:string,b:Book|null=null){modal=name;selected=b;newGroup=name==='rename'?heading:'';goal=prefs.goal;if(!frame.open)frame.showModal()}
  function hide(){frame.close();modal=''}
  async function read(b:Book){
    if(opening||busy)return
    if(choosing){flip(b.id);return}
    if(b.trashed){show('actions',b);return}
    if(frame.open)hide()
    opening=b.id
    try{
      const [module,details]=await Promise.all([loadReader(),command('details',b.id)])
      Reader=module.default
      shelfTop=shelf.scrollTop
      current={...details,...b}
    }catch(e){toast('باز شدن کتاب ممکن نشد. '+String(e))}
    finally{opening=''}
  }
  async function back(){
    const book=current
    if(book)books=books.map(b=>b.id===book.id?{...b,state:book.state,cover:book.cover}:b)
    current=null
    await tick()
    if(shelf)shelf.scrollTop=shelfTop
  }
  async function applyBatch(data:{books:Pick<Book,'id'|'state'>[],prefs:Prefs}){
    await queue
    await command('batch','',data)
    const updates=new Map(data.books.map(b=>[b.id,b.state]))
    books=books.map(b=>({...b,state:updates.get(b.id)||b.state}))
    prefs=data.prefs
  }
  async function updateGroup(remove=false){
    const old=heading,next=newGroup.trim()
    if(!remove&&(!next||prefs.groups.includes(next)))return
    const replace=(items:string[])=>items.flatMap(n=>n!==old?[n]:remove?[]:[next])
    const changed=books.filter(b=>b.state.groups?.includes(old)).map(b=>({id:b.id,state:{...b.state,groups:replace(b.state.groups||[])}}))
    busy=true
    try{
      await applyBatch({books:changed,prefs:{...prefs,groups:replace(prefs.groups),pinned:replace(prefs.pinned)}})
      filter(remove?'all':'g:'+next);hide()
    }catch(e){hide();toast(String(e))}finally{busy=false}
  }
  async function move(ids:string[],restore=false){
    if(!ids.length||busy)return
    busy=true
    try{
      await queue;await command(restore?'restore':'trash','',ids)
      const moved=new Set(ids)
      books=books.map(b=>moved.has(b.id)?{...b,trashed:!restore}:b)
      resetSelection();hide()
      toast(num(ids.length)+(restore?' کتاب بازیابی شد.':' کتاب به سطل زباله منتقل شد.'))
    }catch(e){hide();toast(String(e))}finally{busy=false}
  }
  async function backup(){
    busy=true;backupPath=''
    try{
      await queue
      backupPath=(await command('snapshot')).path
    }catch(e){hide();toast('پشتیبان‌گیری کامل نشد. '+String(e))}finally{busy=false}
  }
  async function previewRecords(){
    const f=recordPicker.files?.[0]
    if(!f)return
    try{review=await importRecords(f,active,prefs);show('review')}
    catch{hide();toast('فایل سوابق معتبر نیست.')}
    finally{recordPicker.value=''}
  }
  async function merge(){
    busy=true
    try{await applyBatch(review);hide();toast('سوابق مطالعه ادغام شد.')}
    catch(e){hide();toast(String(e))}finally{busy=false}
  }
  function group(){
    const name=newGroup.trim()
    if(!name||prefs.groups.includes(name))return
    prefs.groups=[...prefs.groups,name];settings()
    if(selected)membership(selected,name)
    else {filter('g:'+name);hide()}
    newGroup=''
  }
  function membership(b:Book,g:string){
    const old=b.state.groups||[]
    b.state.groups=old.includes(g)?old.filter(x=>x!==g):[...old,g]
    selected=b;save(b)
  }
  async function remove(){
    if(!selected)return
    const id=selected.id
    try{await queue;await command('remove',id);books=books.filter(b=>b.id!==id);hide();toast('از کتابخانه برداشته شد.')}catch(e){toast(String(e))}
  }
  async function init(){
    loading=true;initError=''
    try{
      const result=await command('start')
      listMs=result.listMs
      prefs={...defaults,...result.prefs}
      if(!result.prefs.history&&prefs.seconds>0){
        prefs.history={[prefs.date]:prefs.seconds};prefs.lifetime=prefs.seconds
      }
      if(prefs.date!==today()){prefs.date=today();prefs.seconds=prefs.history[today()]||0}
      books=result.books
      requestAnimationFrame(()=>requestAnimationFrame(()=>{
        uiMs=Math.round(performance.now())
        command('painted').then(ms=>nativeMs=ms).catch(()=>{})
      }))
    }catch(e){initError=String(e)}
    finally{loading=false}
  }
  async function add(files:File[],series=''){
    if(importing||!files.length||loading||current)return
    let count=0,dups=0,errors:string[]=[]
    const added=new Set<string>()
    const target=series||(section.startsWith('g:')?heading:'')
    importing='آماده‌سازی کتاب‌ها…'
    try{
      await queue
      for(const [i,f] of files.entries()){
        importing='در حال افزودن کتاب '+num(i+1)+' از '+num(files.length)
        try{
          if(f.size>96*1024*1024)throw Error('حداکثر حجم ۹۶ مگابایت است.')
          if(!accepted(f))throw Error('فرمت پشتیبانی نمی‌شود.')
          const item=await upload(f.name,await f.arrayBuffer())
          for(const result of item.items||[item]){
            added.add(result.id)
            if(result.fresh)count++;else dups++
          }
          errors.push(...(item.errors||[]))
        }catch(e){errors.push(f.name+' — '+String(e))}
      }
      books=(await command('library')).books
      if(target&&added.size){
        const rows=books.filter(b=>added.has(b.id)&&!b.trashed).map(b=>({id:b.id,state:{...b.state,groups:Array.from(new Set([...(b.state.groups||[]),target]))}}))
        await applyBatch({books:rows,prefs:{...prefs,groups:Array.from(new Set([...prefs.groups,target]))}})
        filter('g:'+target)
      }else if(count)filter('all')
      toast([count?num(count)+' کتاب اضافه شد':'',dups?num(dups)+' کتاب تکراری بود':'',errors.length?num(errors.length)+' خطا · '+errors[0]:''].filter(Boolean).join('، '))
    }catch(e){toast(String(e))}finally{importing='';picker.value=''}
  }
  function keys(e:KeyboardEvent){
    if(current||frame.open||loading||importing)return
    if(e.ctrlKey&&e.code==='KeyO'){e.preventDefault();picker.click()}
    if(e.ctrlKey&&e.code==='KeyF'){e.preventDefault();searchField.focus();searchField.select()}
    if(e.key==='Escape'){resetSelection();search='';searchField.blur()}
  }
  function addFolder(){
    const files=Array.from(folder.files||[]).filter(accepted)
    folder.value=''
    if(!files.length){toast('در این پوشه کتاب پشتیبانی‌شده پیدا نشد.');return}
    add(files,files[0].webkitRelativePath.split('/')[0].trim().slice(0,40))
  }
  onMount(()=>{folder.setAttribute('webkitdirectory','');init()})
</script>
<svelte:window on:keydown={keys} on:dragover|preventDefault={()=>{if(!current&&!frame.open&&!loading)drag=true}} on:dragleave={(e)=>{if(!e.relatedTarget)drag=false}} on:drop|preventDefault={(e)=>{drag=false;if(!frame.open)add(Array.from(e.dataTransfer?.files||[]))}}/>
<div class="app" class:light={prefs.theme==='light'}>
<input type="file" accept={extensions} multiple hidden bind:this={picker} on:change={()=>add(Array.from(picker.files||[]))}/>
<input type="file" multiple hidden bind:this={folder} on:change={addFolder}/>
<input type="file" accept=".json" hidden bind:this={recordPicker} on:change={previewRecords}/>
{#if current}
  <Reader book={current} bind:prefs {save} {settings} {toast} {back}/>
{:else if loading||initError}
  <div class="loading"><img src="/AppLogo.png" alt="" width="70"/>{initError||'در حال آماده‌سازی کتابخانه…'}{#if initError}<button class="primary" on:click={init}>تلاش دوباره</button>{/if}</div>
{:else}
  <aside class="sidebar">
    <div class="brand"><img src="/AppLogo.png" alt="" width="42"/><strong>ناول‌فا</strong><span>بتا ۲</span></div>
    <div class="navscroll">
      <h4>کتابخانه</h4>
      {#each sections as item}
      <button class="nav" class:active={section===item.id} on:click={()=>filter(item.id)}>
        <svelte:component this={item.icon} size={19}/>{item.label}<small>{num(books.filter(b=>matches(b,item.id)).length)}</small>
      </button>
      {/each}
      <button class="nav" on:click={()=>show('stats')}><Chart size={19}/>گزارش مطالعه</button>
      <button class="nav" class:active={section==='trash'} on:click={()=>filter('trash')}><Trash2 size={18}/>سطل زباله<small>{num(books.length-active.length)}</small></button>
      <div class="between grouphead"><h4>مجموعه‌ها</h4><button class="icon" title="مجموعهٔ جدید" on:click={()=>show('group')}><Plus size={18}/></button></div>
      {#each pinned(prefs.groups,prefs.pinned) as g}
        <button class="nav" class:active={section==='g:'+g} on:click={()=>filter('g:'+g)}>{#if prefs.pinned.includes(g)}<Pin size={17}/>{:else}<Folder size={18}/>{/if}<span class="ellipsis">{g}</span><small>{num(books.filter(b=>matches(b,'g:'+g)).length)}</small></button>
      {:else}
        <button class="nav muted" on:click={()=>show('group')}><FolderPlus size={18}/>ساخت مجموعه</button>
      {/each}
    </div>
    <button class="goal" title="تغییر هدف روزانه" on:click={()=>show('goal')}>
      <div class="row"><Target size={19}/><b>هدف امروز</b><Settings2 size={16} style="margin-right:auto"/></div>
      <progress value={Math.min(mins,prefs.goal)} max={prefs.goal}></progress>
      <div class="between"><span>{num(mins)} از {num(prefs.goal)} دقیقه</span><span>{num(Math.min(100,Math.floor(mins/prefs.goal*100)))}٪</span></div>
    </button>
    <button class="nav muted storage" on:click={()=>show('data')}><HardDrive size={18}/>سوابق و پشتیبان</button>
    <button class="nav muted help" on:click={()=>show('help')}><Keyboard size={18}/>راهنما و میانبرها</button>
  </aside>
  <main class="shelf" bind:this={shelf}>
    <header class="top">
      <h1 class="ellipsis">{heading}</h1>
      <label class="search"><Search size={19}/><input type="search" bind:this={searchField} bind:value={search} on:input={()=>{limit=40;resetSelection();shelf.scrollTop=0}} placeholder="جست‌وجوی کتاب یا نویسنده…" aria-label="جست‌وجو"/>{#if !search}<kbd>Ctrl F</kbd>{/if}</label>
      <button class="icon border" on:click={theme} title="تغییر حالت روشن و تاریک">{#if prefs.theme==='dark'}<Sun size={20}/>{:else}<Moon size={20}/>{/if}</button>
      <button class="icon border" title="افزودن پوشه به‌عنوان مجموعه" on:click={()=>folder.click()}><FolderPlus size={19}/></button>
      <button class="primary" on:click={()=>picker.click()}><Plus size={20}/>افزودن کتاب</button>
    </header>
    <div class="inside">
    {#if hero&&!search&&section==='all'&&!choosing}
      <section class="hero">
        <div class="art"></div>
        <div class="feature">
          <div class="row eyebrow">{#if hero.state.opened}<BookOpen size={17}/>ادامهٔ مطالعه{:else}<Sparkles size={17}/>پیشنهاد برای شروع{/if}</div>
          <h2 class="ellipsis" dir="auto">{hero.title}</h2>
          <div class="row byline">
            {#if hero.author}<span class="ellipsis">{hero.author}</span><i></i>{/if}
            <span>{hero.kind.toUpperCase()}</span>
            {#if hero.count}<i></i><span>{num(hero.count)} {hero.kind==='cbz'?'صفحه':'بخش'}</span>{/if}
          </div>
          {#if hero.state.opened}<div class="row heroProgress"><progress value={hero.state.progress||0} max="100"></progress>{num(hero.state.progress||0)}٪</div>{/if}
          <button class="reading" on:click={()=>read(hero)}><BookOpenText size={18}/>{hero.state.opened?'ادامهٔ خواندن':'شروع مطالعه'}<ChevronLeft size={16}/></button>
        </div>
      </section>
    {/if}
    <div class="tools">
      <h3 class="ellipsis">{search?'نتایج جست‌وجو':section==='all'?'همهٔ کتاب‌ها':heading}</h3><span class="count">{num(shown.length)}</span>
      {#if section.startsWith('g:')}
      <button class="icon" title="تغییر نام مجموعه" on:click={()=>show('rename')}><Pencil size={16}/></button>
      <button class="icon" title="سنجاق مجموعه" class:active={prefs.pinned.includes(heading)} on:click={pin}><Pin size={16}/></button>
      <button class="icon" title="حذف مجموعه" on:click={()=>show('eraseGroup')}><Trash2 size={17}/></button>{/if}
      {#if shown.length}<button class="choose" class:active={choosing} on:click={()=>{if(choosing)resetSelection();else choosing=true}}>{choosing?'لغو':'انتخاب'}</button>{/if}
      <label class="sort"><ArrowDownWideNarrow size={17}/><select aria-label="مرتب‌سازی" bind:value={order}>
        <option value="new">{section==='recent'?'آخرین مطالعه':'جدیدترین'}</option><option value="az">نام کتاب</option><option value="recent">آخرین مطالعه</option><option value="progress">پیشرفت</option>
      </select><ChevronDown size={15}/></label>
      <div class="modes"><button class:active={!prefs.list} title="نمای شبکه‌ای" on:click={()=>{prefs.list=false;settings()}}><LayoutGrid size={17}/></button><button class:active={prefs.list} title="نمای فهرست" on:click={()=>{prefs.list=true;settings()}}><List size={19}/></button></div>
    </div>
    {#if choosing}
    <div class="batch row">
      <b>{num(picked.length)} انتخاب</b>
      <button class="soft" on:click={()=>picked=picked.length===shown.length?[]:shown.map(b=>b.id)}>{picked.length===shown.length?'لغو همه':'انتخاب همه'}</button>
      {#if section==='trash'}<button class="soft" disabled={!picked.length||busy} on:click={()=>move(picked,true)}>بازیابی انتخاب‌ها</button>
      {:else}<button class="soft danger" disabled={!picked.length} on:click={()=>show('bulk')}>انتقال به سطل زباله</button>{/if}
    </div>
    {/if}
    <div class="books" class:list={prefs.list}>
      {#each shown.slice(0,limit) as b (b.id)}
        <article class="card" class:picked={picked.includes(b.id)}>
          <button class="open" title={b.title} on:click={()=>read(b)}>
            <div class="cover">
              <div class="fallback"><BookMarked size={32}/><strong>{b.title}</strong><small>{b.kind.toUpperCase()}</small></div>
              {#if b.cover}<img alt="" use:lazyCover={b.id} on:error={(e)=>e.currentTarget.hidden=true}/>{/if}
              {#if b.state.finished}<span class="done"><Check size={15}/></span>{/if}
            </div>
            <div class="meta">
              <b class="ellipsis" dir="auto">{b.title}</b><small class="ellipsis">{b.author||b.kind.toUpperCase()}</small>
            </div>
          </button>
          {#if choosing}<span class="pickbox">{#if picked.includes(b.id)}<Check size={18}/>{/if}</span>
          {:else}
          <button class="more icon" on:click={()=>show('actions',b)} title="گزینه‌های کتاب"><MoreHorizontal size={19}/></button>
          {#if !b.trashed}<button class="love icon" class:on={b.state.fav} title="علاقه‌مندی" on:click={()=>toggle(b)}><Heart size={16} fill={b.state.fav?'currentColor':'none'}/></button>{/if}{/if}
          {#if b.state.opened||b.state.finished}<div class="row bar"><progress max="100" value={b.state.progress||0}></progress><small>{num(b.state.progress||0)}٪</small></div>{/if}
        </article>
      {:else}
        <div class="empty">
          <Inbox size={42}/><h3 class="ellipsis">{search?'کتابی پیدا نشد':'اینجا هنوز کتابی نیست'}</h3>
          {#if search}<button class="soft" on:click={()=>search=''}>پاک کردن جست‌وجو</button>
          {:else if section==='all'}<p>فایل‌های EPUB، PDF، TXT، DOCX، FB2، Markdown، CBZ و ZIP را اینجا رها کنید.</p><button class="primary" on:click={()=>picker.click()}>افزودن کتاب</button>
          {:else}{#if section.startsWith('g:')}<p>از منوی سه‌نقطهٔ هر کتاب، «افزودن به مجموعه» را انتخاب کنید.</p>{/if}<button class="soft" on:click={()=>filter('all')}>همهٔ کتاب‌ها</button>{/if}
        </div>
      {/each}
    </div>
    {#if shown.length>limit}<button class="soft morebooks" on:click={()=>limit+=40}>نمایش کتاب‌های بیشتر</button>{/if}
    </div>
  </main>
{/if}
<dialog on:cancel={e=>{if(busy)e.preventDefault()}} bind:this={frame} on:close={()=>modal=''} aria-label="گزینه‌ها">
  <button class="icon close" aria-label="بستن" disabled={busy} on:click={hide}><X size={19}/></button>
  {#if modal==='stats'}<Stats books={active} {prefs}/>
  {:else if modal==='bulk'}
    <h3>انتقال به سطل زباله</h3><p>{num(picked.length)} کتاب از کتابخانه کنار گذاشته می‌شود. می‌توانید آن‌ها را بعداً بازیابی کنید.</p>
    <button class="soft danger" disabled={busy} on:click={()=>move(picked)}>تأیید انتقال</button>
  {:else if modal==='rename'}
    <h3>تغییر نام مجموعه</h3>
    <form class="row" on:submit|preventDefault={()=>updateGroup()}><input aria-label="نام جدید" maxlength="40" bind:value={newGroup}/><button class="primary" disabled={busy||!newGroup.trim()||prefs.groups.includes(newGroup.trim())}>ذخیره</button></form>
  {:else if modal==='data'}
    <h3>سوابق و پشتیبان</h3>
    <button class="nav" disabled={busy} on:click={backup}><FolderPlus size={18}/>{busy?'در حال کپی…':'ساخت پشتیبان کامل در رایانه'}</button>
    {#if backupPath}<p>نسخهٔ کامل اینجا ذخیره شد. می‌توانید این مسیر را کپی کنید.</p><div class="path" dir="ltr">{backupPath}</div>
    {:else}<p>این نسخه شامل کتاب‌ها، سطل زباله و تنظیمات است. به اندازهٔ کتابخانه فضای خالی لازم دارید. راهنمای بازیابی داخل بسته است.</p>{/if}
    <p>جای مطالعه، مجموعه‌ها، علاقه‌مندی‌ها، یادداشت‌ها و نشانک‌های کتاب‌های فعال در فایل JSON ذخیره می‌شوند. فایل شامل خود کتاب‌ها نیست.</p>
    <button class="nav" disabled={busy} on:click={()=>exportRecords(active,prefs)}><HardDrive size={18}/>ذخیرهٔ سوابق مطالعه</button>
    <button class="nav" disabled={busy} on:click={()=>recordPicker.click()}><RotateCcw size={18}/>بازیابی سوابق یا ورود از نسخهٔ ۲۸</button>
    <p>برای انتقال از نسخهٔ ۲۸، ابتدا فایل‌های همان کتاب‌ها را اضافه کنید. بعد فایل <bdi>reading_records.json</bdi> را انتخاب کنید. فقط کتاب‌های با محتوای یکسان تطبیق داده می‌شوند.</p>
    <button class="nav" disabled={busy} on:click={async()=>{hide();try{await command('clearCache');books=books.map(b=>b.kind==='pdf'?{...b,cover:''}:b);toast('حافظهٔ جلدها پاک شد.')}catch(e){toast(String(e))}}}><Trash2 size={18}/>پاک‌سازی حافظهٔ جلدها</button>
  {:else if modal==='review'}
    <h3>پیش‌نمایش بازیابی</h3>
    <p>{num(review.books.length)} کتاب مطابق و {num(review.skipped)} رکورد بدون تطبیق. پیشرفت بیشتر حفظ می‌شود و علاقه‌مندی‌ها و مجموعه‌ها ادغام می‌شوند.</p>
    <div class="row"><button class="primary" disabled={busy||!review.books.length} on:click={merge}>ادغام سوابق</button><button class="soft" on:click={hide}>انصراف</button></div>
  {:else if modal==='help'}
    <h3>راهنمای ناول‌فا · بتا ۲</h3>
    <div class="timing"><b>زمان شروع این اجرا</b>
    {#if nativeMs}<div class="between">از شروع برنامه تا نمایش کتابخانه<b>{num(nativeMs)} میلی‌ثانیه</b></div>{/if}
    <div class="between">از شروع بارگذاری رابط تا نمایش<b>{num(uiMs)} میلی‌ثانیه</b></div>
    <div class="between">آماده‌سازی فهرست در Rust<b>{num(Math.round(listMs*10)/10)} میلی‌ثانیه</b></div>
    <small>بازه‌ها هم‌پوشانی دارند. زمان استخراج ZIP و بارگیری نهایی جلدها محاسبه نمی‌شود.</small></div>
    <p>فایل‌های EPUB، PDF، TXT، DOCX، FB2، Markdown، CBZ و ZIP را روی کتابخانه رها کنید یا دکمهٔ افزودن کتاب را بزنید. حداکثر حجم هر کتاب ۹۶ مگابایت است. کتاب‌ها روی همین رایانه ذخیره می‌شوند.</p>
    {#each [['افزودن کتاب','Ctrl + O'],['جست‌وجو','Ctrl + F'],['بخش بعدی و قبلی','← / →'],['ثبت نشانک','Ctrl + D'],['حالت تمرکز','F'],['بازگشت','Esc']] as item}<div class="between shortcut">{item[0]}<kbd>{item[1]}</kbd></div>{/each}
    <p>پنج داستان کوتاه برای امتحان کردن کتاب‌خوان همراه نسخهٔ بتا ارائه شده‌اند.</p>
  {:else if modal==='goal'}
    <h3>هدف روزانهٔ مطالعه</h3><p>مدت مطالعه در پنجرهٔ فعال کتاب‌خوان شمرده می‌شود.</p>
    <b>{num(goal)} دقیقه در روز</b><input aria-label="هدف روزانه" type="range" min="5" max="120" step="5" bind:value={goal}/>
    <button class="primary" on:click={()=>{prefs.goal=goal;settings();hide()}}>ذخیره</button>
  {:else if modal==='group'}
    <h3>{selected?'افزودن به مجموعه':'مجموعهٔ جدید'}</h3>
    {#if selected}
      {#each prefs.groups as g}
        <button class="nav" class:active={selected.state.groups?.includes(g)} on:click={()=>selected&&membership(selected,g)}><Folder size={18}/>{g}{#if selected.state.groups?.includes(g)}<Check size={16}/>{/if}</button>
      {/each}
    {/if}
    <form class="row" on:submit|preventDefault={group}><input aria-label="نام مجموعه" placeholder="نام مجموعهٔ جدید" maxlength="40" bind:value={newGroup}/><button class="primary" disabled={!newGroup.trim()||prefs.groups.includes(newGroup.trim())}>ساختن</button></form>
    {#if selected}<button class="soft" on:click={hide}>انجام شد</button>{/if}
  {:else if modal==='eraseGroup'}
    <h3>حذف مجموعه</h3><p>مجموعهٔ «{heading}» حذف شود؟ کتاب‌هایش در کتابخانه می‌مانند.</p>
    <button class="soft danger" disabled={busy} on:click={()=>updateGroup(true)}>حذف مجموعه</button>
  {:else if selected}
    {@const b=selected}
    <h3 class="ellipsis">{b.title}</h3>
    {#if modal==='delete'&&!b.trashed}
      <p>کتاب به سطل زباله منتقل شود؟ جای مطالعه و نشانک‌ها قابل بازیابی خواهند بود.</p>
      <button class="soft danger" disabled={busy} on:click={()=>move([b.id])}>انتقال به سطل زباله</button>
    {:else if modal==='delete'}
      <p>نسخهٔ داخل برنامه و نشانک‌های این کتاب حذف شوند؟ فایل اصلی روی رایانه باقی می‌ماند.</p>
      <div class="row"><button class="soft danger" on:click={remove}>حذف از کتابخانه</button><button class="soft" on:click={hide}>انصراف</button></div>
    {:else if b.trashed}
      <button class="nav" disabled={busy} on:click={()=>move([b.id],true)}><RotateCcw size={17}/>بازیابی کتاب</button>
      <button class="nav danger" on:click={()=>modal='delete'}><Trash2 size={17}/>حذف دائمی</button>
    {:else}
      <button class="nav" on:click={()=>read(b)}><BookOpen size={18}/>خواندن کتاب</button>
      <button class="nav" on:click={()=>{toggle(b);hide()}}><Heart size={18}/>{b.state.fav?'حذف از علاقه‌مندی‌ها':'افزودن به علاقه‌مندی‌ها'}</button>
      <button class="nav" on:click={()=>show('group',b)}><FolderPlus size={18}/>افزودن به مجموعه</button>
      <button class="nav" on:click={()=>{b.state.finished=!b.state.finished;b.state.progress=b.state.finished?100:0;if(!b.state.finished){b.state.index=0;b.state.ratio=0}save(b);hide()}}>{#if b.state.finished}<RotateCcw size={18}/>شروع دوباره{:else}<CircleCheckBig size={18}/>علامت‌گذاری به‌عنوان تمام‌شده{/if}</button>
      <button class="nav danger" on:click={()=>modal='delete'}><Trash2 size={18}/>حذف از کتابخانه</button>
    {/if}
  {/if}
</dialog>
{#if drag||importing}<div class="drop"><UploadCloud size={56}/>{importing||'کتاب‌ها را اینجا رها کنید'}<small>EPUB · PDF · TXT · CBZ</small></div>{/if}
{#if opening}<div role="status" class="notice">در حال باز کردن کتاب…</div>{/if}
{#if notification}<div role="status" class="notice">{notification}</div>{/if}
</div>
