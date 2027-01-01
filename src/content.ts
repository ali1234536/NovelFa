import DOMPurify from 'dompurify'
import {bytes, imageUrl, type Book} from './api'

const tags='article aside section h1 h2 h3 h4 h5 h6 p span div ul ol li table tbody thead tfoot tr th td sup sub strong em small b i u s bdi br hr pre code q blockquote img a ruby rt dd dl dt figure figcaption'.split(' ')
export function chapter(container:HTMLElement,html:string,book:Book,index:number,go:(i:number,anchor:string)=>void,note?:(text:string)=>boolean){
  // No book-supplied styles, active resources, event handlers or navigation.
  const fragment=DOMPurify.sanitize(html,{RETURN_DOM_FRAGMENT:true,ALLOWED_TAGS:tags,ALLOWED_ATTR:['lang','dir','alt','src','href','id','colspan','rowspan'],ALLOW_DATA_ATTR:false,ALLOW_ARIA_ATTR:false})
  if(!fragment)throw Error("این بخش قابل نمایش نیست.")
  const anchors=new Map<string,HTMLElement>()
  for(const el of fragment.querySelectorAll<HTMLElement>('[id]')){
    anchors.set(el.id,el)
    el.removeAttribute('id')
  }
  for(const el of fragment.querySelectorAll('p,li,h1,h2,h3,h4,h5,h6,td,blockquote,div')){
    if(!el.hasAttribute('dir')){
      if(el.tagName==='DIV' && el.childElementCount>12)continue
      const txt=(el.textContent||'').slice(0,1500)
      const latin=txt.match(/[a-zA-Z\u00c0-\u024f]/g)?.length||0
      const fa=txt.match(/[\u0590-\u08ff\ufb1d-\ufeff]/g)?.length||0
      el.setAttribute('dir',fa&&fa*4>latin?'rtl':latin?'ltr':'auto')
    }
  }
  const url=(path:string)=>new URL(path,'https://book.invalid/')
  for(const link of fragment.querySelectorAll<HTMLAnchorElement>('a')){
    const href=link.getAttribute('href')
    link.removeAttribute('href')
    if(!href)continue
    try{
      const target=new URL(href,url(book.chapters[index].path))
      if(target.origin!=='https://book.invalid')continue
      const p=decodeURIComponent(target.pathname)
      const destination=book.chapters.findIndex(c=>'/'+c.path===p)
      if(destination<0)continue
      link.href='#'
      const anchor=decodeURIComponent(target.hash.slice(1))
      link.addEventListener('click',e=>{
        e.preventDefault()
        if(destination===index&&anchor){
          const dest=anchors.get(anchor)
          const foot=dest?.closest('aside,li')||dest
          if(foot&&(link.closest('sup')||/^(fn|note|foot)/i.test(anchor))&&note?.((foot.textContent||'').trim()))return
        }
        if(destination===index)anchors.get(anchor)?.scrollIntoView()
        else go(destination,anchor)
      })
    }catch{}
  }
  const urls:string[]=[]
  let stopped=false
  const images=Array.from(fragment.querySelectorAll('img')).map(el=>{
    const src=el.getAttribute('src')||''
    el.removeAttribute('src')
    el.alt=el.alt||''
    return {el,src}
  })
  container.replaceChildren(fragment)
  async function load(){
    for(const {el,src} of images.slice(0,120)){
      if(stopped)break
      try{
        if(/^data:image\/(png|jpe?g|gif|webp);base64,/i.test(src))el.src=src
        else if(src&&!/^([a-z]+:|\/\/)/i.test(src)){
          const data=await bytes('image',book.id,index,src)
          if(stopped)break
          el.src=imageUrl(data);urls.push(el.src)
        }
        if(el.src)await el.decode()
      }catch{el.hidden=true}
    }
  }
  return {anchors,load,clear(){stopped=true;urls.forEach(s=>URL.revokeObjectURL(s))}}
}

export function markMatches(container:HTMLElement,term:string){
  for(const old of container.querySelectorAll('mark'))old.replaceWith(old.textContent||'')
  container.normalize()
  const result:HTMLElement[]=[]
  if(!term.trim())return result
  const simplify=(s:string)=>s.replaceAll('ي','ی').replaceAll('ك','ک').toLowerCase()
  const key=simplify(term.trim())
  const walk=document.createTreeWalker(container,NodeFilter.SHOW_TEXT)
  let node:Node|null
  const nodes:Node[]=[]
  while((node=walk.nextNode()))nodes.push(node)
  for(const n of nodes){
    const text=n.textContent||'',normalized=simplify(text)
    let pos=0,at=normalized.indexOf(key)
    if(at<0)continue
    const f=document.createDocumentFragment()
    while(at>=0 && result.length<1000){
      const mark=document.createElement('mark')
      mark.append(text.slice(at,at+key.length))
      result.push(mark)
      f.append(text.slice(pos,at),mark)
      pos=at+key.length
      at=normalized.indexOf(key,pos)
    }
    f.append(text.slice(pos))
    n.parentNode?.replaceChild(f,n)
    if(result.length>=1000)break
  }
  return result
}
