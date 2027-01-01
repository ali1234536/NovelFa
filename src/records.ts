import type {Book,Prefs,Mark} from './api'

export function download(url:string,name:string){
  const a=document.createElement('a')
  a.href=url;a.download=name;document.body.append(a);a.click();a.remove()
}
export function exportRecords(books:Book[],prefs:Prefs) {
  const data={
    v:1,app:'novelfa-desktop-2',history:prefs.history,lifetime:prefs.lifetime,
    books:books.map(b=>({sha256:b.id,title:b.title,chapter:b.state.index||0,
      chapters:b.state.pages||b.count,percent:b.state.progress||0,ratio:b.state.ratio||0,
      finished:!!b.state.finished,favorite:!!b.state.fav,collection:b.state.groups?.[0]||'',
      groups:b.state.groups||[],updatedAt:b.state.opened||0,marks:b.state.marks||[]}))
  }
  const url=URL.createObjectURL(new Blob([JSON.stringify(data)],{type:'application/json'}))
  download(url,'NovelFa-'+new Date().toISOString().slice(0,10)+'.json')
  window.setTimeout(()=>URL.revokeObjectURL(url),30000)
}

const positive=(v:unknown,max:number)=>typeof v==='number'&&Number.isFinite(v)&&v>=0?Math.min(max,v):0
const group=(v:unknown):v is string=>typeof v==='string'&&v.trim().length>0&&v.length<=40
export async function importRecords(file:File,books:Book[],prefs:Prefs){
  if(file.size>32*1024*1024)throw Error('حداکثر حجم سوابق ۳۲ مگابایت است.')
  const source=JSON.parse((await file.text()).replace(/^\uFEFF/,''))
  if(source?.v!==1||!Array.isArray(source.books)||source.books.length>10000)throw Error('ساختار فایل سوابق معتبر نیست.')
  const own=source.app==='novelfa-desktop-2'
  const map=new Map(books.map(b=>[b.id,b]))
  const rows:Pick<Book,'id'|'state'>[]=[]
  const groups=new Set(prefs.groups)
  const history={...prefs.history}
  if(own&&source.history){
    for(const [k,seconds] of Object.entries(source.history)){
      const date=new Date(k)
      if(!isNaN(date.getTime())&&date.toDateString()===k)
        history[k]=Math.max(history[k]||0,positive(seconds,86400))
    }
  }
  for(const record of source.books){
    if(typeof record?.sha256!=='string')continue
    const b=map.get(record.sha256.toLowerCase())
    if(!b)continue
    map.delete(b.id)
    const state={...b.state}
    const progress=Math.floor(positive(record.percent,100))
    const stamp=positive(record.updatedAt,Date.now())
    if((record.finished===true&&!state.finished)||(!state.finished&&
      (progress>(state.progress||0)||(!state.opened&&stamp>0)))){
      state.index=Math.floor(positive(record.chapter,Math.max(0,(b.count||b.state.pages||100000)-1)))
      state.opened=stamp||state.opened
      state.ratio=own?positive(record.ratio,1):0
      state.finished=record.finished===true
      state.progress=state.finished?100:Math.min(99,progress)
    }
    if(record.favorite===true)state.fav=true
    const names=(own&&Array.isArray(record.groups)?record.groups:[record.collection]).filter(group).slice(0,128) as string[]
    names.forEach(n=>groups.add(n))
    state.groups=Array.from(new Set([...(state.groups||[]),...names]))
    if(own&&Array.isArray(record.marks)){
      const marks=[...(state.marks||[])]
      const key=(m:Mark)=>JSON.stringify([m.index,m.ratio,m.kind,m.text,m.at,m.note])
      const seen=new Set(marks.map(key))
      for(const v of record.marks){
        if(typeof v?.text!=='string'||!Number.isInteger(v.index)||v.index<0||v.index>100000)continue
        const m:Mark={index:v.index,ratio:positive(v.ratio,1),text:v.text.slice(0,1000)}
        if(['mark','highlight','quote'].includes(v.kind))m.kind=v.kind
        if(typeof v.note==='string')m.note=v.note.slice(0,500)
        if(v.at!=null){m.at=Math.floor(positive(v.at,10000000));m.length=Math.floor(positive(v.length,1000))}
        const k=key(m)
        if(!seen.has(k)){marks.push(m);seen.add(k)}
      }
      state.marks=marks
    }
    rows.push({id:b.id,state})
  }
  const merged={...prefs,history,groups:[...groups],lifetime:Math.max(prefs.lifetime,own?positive(source.lifetime,1e10):0)}
  merged.seconds=Math.max(prefs.seconds,history[prefs.date]||0)
  return {books:rows,prefs:merged,skipped:source.books.length-rows.length}
}
