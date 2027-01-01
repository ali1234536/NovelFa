import DOMPurify from 'dompurify'
import {type Book,type Mark,bytes,range,decode,normal} from './api'
import type {PDFDocumentProxy} from 'pdfjs-dist'
import worker from 'pdfjs-dist/build/pdf.worker.min.mjs?url'

// Fetch independent PDF byte ranges through the local Rust command. Large files
// no longer need to cross the WebView boundary in their entirety on first paint.
export async function pdfTask(book:Book,cancelled:()=>boolean,failed:(error:unknown)=>void){
  const chunk=256*1024,stream=book.length>4*chunk
  const [pdfjs,head]=await Promise.all([import('pdfjs-dist'),stream?range(book.id,0,chunk):bytes('read',book.id)])
  if(cancelled())return
  pdfjs.GlobalWorkerOptions.workerSrc=worker
  class Source extends pdfjs.PDFDataRangeTransport{
    requestDataRange(begin:number,end:number){
      const send=async()=>{
        const buffer=new Uint8Array(end-begin)
        for(let pos=begin;pos<end;pos+=chunk*4){
          const part=await range(book.id,pos,Math.min(end,pos+chunk*4))
          if(cancelled())return
          buffer.set(new Uint8Array(part),pos-begin)
        }
        this.onDataRange(begin,buffer)
      }
      send().catch(e=>{if(!cancelled())failed(e)})
    }
  }
  const input=stream?{range:new Source(book.length,new Uint8Array(head)),rangeChunkSize:chunk,disableStream:true,disableAutoFetch:true}:{data:head}
  return pdfjs.getDocument({...input,useWasm:false,cMapUrl:new URL('/cmaps/',location.href).href,cMapPacked:true,standardFontDataUrl:new URL('/standard_fonts/',location.href).href})
}

export function displayText(root:HTMLElement,text:string,markdown:boolean){
  if(!markdown){
    const t=document.createElement('div')
    t.textContent=text;t.className='plain';root.append(t)
    return
  }
  const block=document.createDocumentFragment()
  for(const line of text.split(/\r?\n/)){
    const heading=line.match(/^(#{1,6})\s+/)
    const tag=heading?'h'+heading[1].length:line.startsWith('> ')?'blockquote':'p'
    const el=document.createElement(tag)
    el.dir='auto'
    const value=line.slice(heading?.[0].length??(tag==='blockquote'?2:0))
    for(const word of value.split(/(\*\*[^*]+\*\*)/)){
      if(word.startsWith('**')&&word.endsWith('**')&&word.length>4){
        const strong=document.createElement('strong')
        strong.textContent=word.slice(2,-2);el.append(strong)
      }else el.append(word)
    }
    block.append(el)
  }
  root.append(block)
}

export async function textAt(book:Book,index:number,doc?:PDFDocumentProxy){
  if(doc){
    const page=await doc.getPage(index+1)
    const data=await page.getTextContent()
    return data.items.map(item=>'str' in item?item.str:'').join(' ')
  }
  const text=decode(await bytes('read',book.id,index))
  if(book.kind!=='epub')return text
  return DOMPurify.sanitize(text,{RETURN_DOM_FRAGMENT:true,ALLOWED_TAGS:[],ALLOWED_ATTR:[]})?.textContent||''
}
export function excerpt(text:string,term:string){
  const s=text.replace(/\s+/g,' ')
  const pos=normal(s).indexOf(normal(term))
  return pos<0?'':(pos>25?'…':'')+s.slice(Math.max(0,pos-25),pos+term.length+55)+'…'
}

export function selectionRange(root:HTMLElement){
  const sel=getSelection()
  if(!sel||sel.isCollapsed||!sel.rangeCount||!root.contains(sel.anchorNode)||!root.contains(sel.focusNode))return
  const selected=sel.getRangeAt(0)
  const before=document.createRange()
  before.selectNodeContents(root)
  before.setEnd(selected.startContainer,selected.startOffset)
  const text=selected.toString().slice(0,1000)
  return text.trim()?{at:before.toString().length,length:text.length,text}:undefined
}
export function paintHighlights(root:HTMLElement,marks:Mark[],index:number){
  if(!('highlights' in CSS))return
  CSS.highlights.delete('reader')
  const spans=marks.filter(m=>m.kind==='highlight'&&m.index===index&&m.at!=null&&m.length)
  if(!spans.length)return
  const nodes:{node:Node,start:number,end:number}[]=[]
  const walk=document.createTreeWalker(root,NodeFilter.SHOW_TEXT)
  let pos=0,node:Node|null
  while((node=walk.nextNode())){
    const start=pos
    pos+=node.textContent?.length||0
    nodes.push({node,start,end:pos})
  }
  const group=new Highlight()
  for(const m of spans){
    const begin=m.at!,end=begin+m.length!
    const a=nodes.find(n=>n.end>begin),b=nodes.find(n=>n.end>=end)
    if(!a||!b)continue
    const range=document.createRange()
    range.setStart(a.node,begin-a.start);range.setEnd(b.node,end-b.start)
    if(range.toString()===m.text)group.add(range)
  }
  CSS.highlights.set('reader',group)
}

export function quoteCard(mark:Mark,title:string){
  const canvas=document.createElement('canvas')
  canvas.width=1080
  const c=canvas.getContext('2d')!
  c.font='38px Vazir, sans-serif'
  const lines:string[]=[]
  let line=''
  for(const word of mark.text.split(/\s+/)){
    const next=line?line+' '+word:word
    if(c.measureText(next).width>870&&line){lines.push(line);line=word}
    else line=next
  }
  if(line)lines.push(line)
  canvas.height=Math.max(720,420+lines.length*72)
  const bg=c.createLinearGradient(0,0,1080,canvas.height)
  bg.addColorStop(0,'#412e70');bg.addColorStop(1,'#141323')
  c.fillStyle=bg;c.fillRect(0,0,1080,canvas.height)
  c.strokeStyle='#ceb6ff59';c.lineWidth=2;c.strokeRect(42,42,996,canvas.height-84)
  c.fillStyle='#e2cbff';c.textAlign='center';c.font='bold 120px Georgia';c.fillText('“',540,190)
  c.fillStyle='#ffffff';c.direction='rtl';c.font='38px Vazir, sans-serif'
  lines.forEach((s,i)=>c.fillText(s,540,canvas.height/2+(i-(lines.length-1)/2)*72,870))
  c.fillStyle='#ceb6ff';c.font='bold 30px Vazir, sans-serif'
  c.fillText(title,540,canvas.height-135,850)
  c.font='24px Vazir, sans-serif';c.fillText('ناول‌فا',540,canvas.height-83)
  return canvas.toDataURL('image/png')
}
