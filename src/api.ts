import {invoke} from '@tauri-apps/api/core'

export type Mark = {index:number,ratio:number,text:string,kind?:"quote"|"mark"|"highlight",at?:number,length?:number,note?:string}
export type Style={font:string,size:number,spacing:number,width:number,paper:string,gap:number}
export type Book={
  count:number,length:number,trashed?:boolean,title:string, author:string, id:string, cover:string, kind:string, chapters:{path:string,label:string}[],
  state:{style?:Style,index?:number,ratio?:number,fav?:boolean,progress?:number,opened?:number,groups?:string[],marks?:Mark[],finished?:boolean,pages?:number}
}
export type Prefs={
  history:Record<string,number>,lifetime:number,pinned:string[],gap:number,notes:boolean,continuous:boolean,theme:string, paper:string, font:string, size:number, spacing:number, width:number,
  groups:string[], goal:number, date:string, seconds:number, initialized:boolean, list:boolean
}
export const defaults:Prefs={
  history:{},lifetime:0,pinned:[],gap:1,notes:true,continuous:false,
  theme:'dark',paper:'dark',font:'Vazir',size:22,spacing:2.1,width:760,
  groups:[],goal:20,date:'',seconds:0,initialized:false,list:false
}
export const num=(n:number)=>n.toLocaleString('fa-IR')
export const normal=(s:string)=>s.normalize('NFKC').toLowerCase().replaceAll('ي','ی').replaceAll('ك','ک').replace(/[\u064b-\u065f\u200c\s]+/g,'')
export const today=()=>new Date().toDateString()
export const extensions='.epub,.txt,.text,.pdf,.cbz,.zip,.md,.markdown,.mdown,.docx,.fb2,.fbz'
export const accepted=(file:File)=>extensions.split(',').some(ext=>file.name.toLowerCase().endsWith(ext))
export const range=(id:string,begin:number,end:number)=>invoke<ArrayBuffer>('action',{req:{op:'range',id,begin,end}})
export const bytes=(op:string,id:string,index=0,src='')=>invoke<ArrayBuffer>('action',{req:{op,id,index,src}})
const decoder=new TextDecoder()
export const decode=(a:ArrayBuffer)=>decoder.decode(a)
export async function command(op:string,id='',state:unknown=null){
  return JSON.parse(decode(await invoke<ArrayBuffer>('action',{req:{op,id,state}})))
}
export async function upload(name:string,data:ArrayBuffer){
  const response=await invoke<ArrayBuffer>('import_book',new Uint8Array(data),{headers:{'x-book':encodeURIComponent(name)}})
  return JSON.parse(decode(response)) as {fresh:boolean,id:string,name?:string,items?:{fresh:boolean,id:string}[],errors?:string[]}
}
export function imageUrl(data:ArrayBuffer){
  const b=new Uint8Array(data)
  const type=b[0]===255?'jpeg':b[0]===137?'png':b[0]===71?'gif':b[0]===82?'webp':b[0]===66?'bmp':'avif'
  return URL.createObjectURL(new Blob([data],{type:'image/'+type}))
}
export function lazyCover(node:HTMLImageElement,id:string){
  let disposed=false, url=''
  const io=new IntersectionObserver(entries=>{
    if(!entries.some(e=>e.isIntersecting))return
    io.disconnect()
    bytes('cover',id).then(data=>{if(!disposed){
      if(new Uint8Array(data)[0]===100){
        const source=decode(data)
        if(source.startsWith('data:image/jpeg;base64,'))node.src=source
      }else{url=imageUrl(data);node.src=url}
    }}).catch(()=>node.hidden=true)
  },{rootMargin:'150px'})
  io.observe(node)
  return {destroy(){disposed=true;io.disconnect();if(url)URL.revokeObjectURL(url)}}
}

