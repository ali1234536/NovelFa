import fs from "node:fs"
import {chromium} from "playwright-core"
let seed=314
const rand=()=>(seed=seed*16807%2147483647)/2147483647
const many=(n,f)=>Array.from({length:n},(_,i)=>f(i)).join('')
const svg=(w,h,t)=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}">${t}</svg>`
const circle=(x,y,r,c,o=1)=>`<circle cx="${x}" cy="${y}" r="${r}" fill="${c}" opacity="${o}"/>`
const rect=(x,y,w,h,c)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${c}"/>`
const p=(d,c,o=1)=>`<path d="M${d}" fill="${c}" opacity="${o}"/>`
const g=(id,colors)=>`<linearGradient id="${id}" x2="0" y2="1">${colors.map((c,i)=>`<stop offset="${i/(colors.length-1)}" stop-color="${c}"/>`).join("")}</linearGradient>`
const stars=(w,h,n)=>many(n,()=>{let x=~~(w*rand()),y=~~(h*rand());return rand()<.95?circle(x,y,(rand()*1.55+.34).toFixed(1),'#fff',(rand()*.8+.18).toFixed(1)):p(`${x} ${y}l1 5 4 1-4 1-1 5-1-5-4-1 4-1z`,'#fff8c9',.93)})
function pine(x,y,h,c){
 let d=`${x} ${y-h}`
 for(let s of [1,-1]){
    for(let i=1;i<8;i++){d+=` L${x+s*h*(i+1)*.020} ${y-h+i*h*.13} l${-s*i*h*.014} ${-h*.04}`}
    d+=` L${x} ${y} L${x} ${y-h}`
 }
 return p(d,c)
}
function ridge(w,h,f,c,tree=0){
 let d=`0 ${h} `,trees=""
 for(let i=0;i<=w;i+=4){
  let y=~~(f(i)+rand()*5)
  d+='L'+i+' '+y+' '
  if(tree && rand()<.65)trees+=pine(i,y+6,~~(tree*(rand()+.2)),c)
 }
 return p(d+'L'+w+' '+h+'Z',c)+trees
}
const glow=(x,y,r,c)=>many(6,i=>circle(x,y,r*(1+i*.27),c,.048))+circle(x,y,r,c)
const cabin=(x,y)=>`<g transform="translate(${x} ${y})">${rect(0,0,60,28,'#1b1231')}${p('-6 2L15 -20L34 2H65L45 -20H15L-6 2','#120f28')}${p('0 1L15 -17L30 1V28H0','#332042')}${rect(8,6,10,12,'#ffbd73')}${rect(41,9,13,9,'#ffbd73')}${rect(38,-24,5,12,'#171329')}${circle(12,10,14,'#ffc595',.1)}</g>`
let hero=g('sky',['#21194f','#6851ad','#f1a7c6'])+g('water',['#c798e2','#654ba2','#332666'])+rect(0,0,1000,290,'url(#sky)')+stars(1000,210,210)+glow(342,115,62,'#fff1d7')+circle(362,93,11,'#ecd3c2',.44)+circle(319,123,16,'#eed5cc',.35)+circle(317,87,6,'#ebcabb',.38)
hero+=p('0 140L89 176 130 143 215 204 260 181 359 228 501 137 579 194 667 142 772 196 845 102 1000 201 V310H0','#8964b2')+p('282 267L435 178 455 186 501 137 484 192 520 186 498 214Z','#a579c9')
hero+=ridge(1000,290,i=>195+Math.sin(i/57)*24-Math.cos(i/120)*28,'#594692')+ridge(1000,290,i=>222+Math.sin((i-170)/107)*37+Math.sin(i/35)*9,'#403270',16)+rect(0,281,1000,120,'url(#water)')
hero+=many(210,i=>{let x=rand()*815,y=rand()*118;return rect(x,281+y,rand()*58,rand()*1.8,Math.abs(x-322)<48+y*.3?'#ffdcc78a':'#4736726c')})
hero+=ridge(276,300,i=>160+i*.5,'#251c50',57)+p('457 290Q550 245 675 254L795 174 1000 220V399L768 327Z','#241d50')
hero+=many(63,i=>pine(520+i*7,281-i*1.1,rand()*80+25,'#241d50'))+cabin(479,251)+many(32,i=>rect(487+rand()*48,292+rand()*53,rand()*15,2,'#ffca707e'))
hero+=ridge(1000,425,i=>390-Math.max(0,224-i)*.43-Math.max(0,i-525)*.38+9*Math.sin(i/67),'#15132e',0)+many(40,i=>pine(i*5,319+i*2.3,rand()*125+57,'#15132e'))+many(31,i=>pine(i*8+626,372-i*2.2,rand()*133+52,'#15132e'))
hero+=p('173 85l134 -56 -126 57z','#faf4fe',.64)
const ss=svg(1000,400,hero)
fs.writeFileSync("public/night.svg",ss.replace(/\.\d\d\d+/g,t=>t.slice(0,3)))
const browser=await chromium.launch({executablePath:process.env.CHROME||'/usr/bin/chromium',args:['--no-sandbox']})
const page=await browser.newPage({viewport:{width:440,height:620}})
const font=fs.readFileSync("public/Vazirmatn-Bold.ttf").toString("base64")
let titles=['آن سوی دریاچه','قطار ساعت پنج','باغ انار','فانوسِ جزیره','شهر کاغذی']
for (let i=0;i<5;i++){
 let [a,b,c,d]=[['#131237','#6749ad','#eba2dd','#1e1746'],['#522836','#d95838','#ffce76','#491f32'],['#052f33','#137067','#ffca68','#092f37'],['#0f2748','#338fa0','#92e6ce','#102637'],['#592d49','#be5677','#f5b88b','#482443']][i]
 let t=g('s',[a,b,c])+rect(0,0,440,620,'url(#s)')+stars(440,350,90)
 if(i===0)t+=glow(219,323,80,'#ffeed6')+ridge(440,459,x=>373+Math.sin(x/58-2)*45,b)+ridge(440,457,x=>401+Math.sin(x/94-1)*40,d,36)+rect(0,453,440,200,'url(#s)')+many(70,j=>rect(rand()*431,453+rand()*137,rand()*48,rand()*3,'#d6b2ef66'))+p('143 492H282L255 509H176Z',a)+p('220 491V373L157 477Z M228 489V403L268 477Z',a)+many(16,j=>pine(j*6,622,rand()*155+65,'#110e30'))+many(12,j=>pine(440-j*7,642,rand()*181+120,'#110e30'))
 if(i===1)t+=glow(281,301,93,'#ffdf8e')+ridge(440,620,x=>329+42*Math.sin(x/96-.95),b)+ridge(440,620,x=>382+35*Math.sin(x/60-1),d,13)+p('0 436L440 400V480L0 517Z','#281924')+many(9,j=>rect(j*48+10,454-4*j,27,22,'#ffbc62'))+p('0 525L440 489V508L0 545Z M40 510H72V620H40 M277 507H305V620H277','#221522')+p('0 383Q288 477 440 338 M0 369Q300 442 440 318','none').replace('fill="none"','fill="none" stroke="#251429" stroke-width="3"')+rect(108,327,9,210,'#251429')+rect(76,344,75,7,'#251429')
 if(i===2){
 t+=p('0 291Q300 320 396 620H330Q220 366 0 307Z',d)
 t+=many(14,j=>`<g transform="translate(${j*32} ${310+j*16}) rotate(${j%2?36:146})">${p('0 0Q-30 -80 15 -120Q64 -45 0 0','#1e9882')}${p('0 0L16 -103L5 -11','#9ece8b')}</g>`)
 for(let [x,y,r] of [[277,345,77],[112,446,84],[352,527,90]]) t+=circle(x,y,r,'#a3233c')+circle(x+9,y-8,r-11,'#e95440')+p(`${x-15} ${y-r+10}l-12 -40 22 16 10 -25 8 25 20 -10 -15 40`,'#c63635')+circle(x+r/3,y-r/3,r*.22,'#ff9669',.65)
 }
 if(i===3)t+=glow(130,307,62,'#efe5c8')+p('0 520L250 482L440 349V620H0','#123047')+p('233 477L260 272H306L335 459Z','#f8e0c0')+p('258 288H308L311 316H254Z M247 366H321L326 398H243Z M236 442H335V467H234Z','#da5e44')+p('239 270H326V278H239Z M242 231L282 203L324 231Z M251 231H315V270H251Z',a)+rect(260,236,46,27,'#ffda81')+p('264 235L0 176V308L264 264Z','#fff5c4',.37)+many(6,j=>p(`0 ${510+j*25}q90 -60 196 -5t260 -20v160H0`,[b,d][j%2]))
 if(i===4)t+=glow(176,346,85,'#ffdb9f')+many(27,j=>{let x=(j%9)*53,y=306+rand()*108+~~(j/9)*94;return p(`${x} ${y}l33 -61 35 61V640H${x}Z`,[b,d,a][~~(j/9)])+rect(x+26,y+14,15,25,c)})+p('35 243L286 203L85 280 69 259 248 213 80 256 97 264 89 301 115 268Z','#ffe8ce')
 t+=`<g fill="#fff4d7" font-family="Vaz" text-anchor="middle" direction="rtl"><text x="220" y="63" font-size="19">داستان کوتاه</text><text x="220" y="154" font-size="${i===0?51:55}">${titles[i]}</text></g>`
 await page.setContent(`<style>body{margin:0}@font-face{font-family:Vaz;src:url(data:font/ttf;base64,${font})}</style>${svg(440,620,t)}`)
 await page.evaluate(()=>document.fonts.ready)
 await page.screenshot({path:'tools/'+i+'.jpg',quality:93})
}
await browser.close()
