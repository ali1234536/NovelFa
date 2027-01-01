from base64 import b64encode
from html import escape
from pathlib import Path
import json
import sys
root = Path(__file__).resolve().parents[1]
phases = json.loads((root/'docs/plan.json').read_text())
def emb(filename, mime):
    return 'data:'+mime+';base64,'+b64encode((root/'public'/filename).read_bytes()).decode()
def fa(n):
    return str(n).translate(str.maketrans('0123456789','۰۱۲۳۴۵۶۷۸۹'))
states={'current':'در حال تکمیل','planned':'برنامه‌ریزی شده','done':'انجام شده'}
cards=[]
for i,p in enumerate(phases):
    details=''.join(f'<div><b>{label}</b><p>{escape(p[key])}</p></div>' for key,label in [
        ('delivered','وضعیت فعلی'),('remaining','قدم بعدی'),('accept','معیار تحویل')])
    cards.append(f'''<details data-state="{p['status']}" {'open' if i==1 else ''}>
    <summary><span class="step">{fa(f'{i:02}')}</span><div><h3>{escape(p['name'])}</h3><small>{escape(p['tag'])}</small></div>
    <span class="status">{states[p['status']]}</span><i aria-hidden="true"></i></summary>
    <div class="body"><div class="what">{escape(p['what'])}</div>{details}
    <code dir="ltr">{escape(p['source'])}</code></div></details>''')
html='''<!DOCTYPE html>
<html lang="fa" dir="rtl"><head><meta charset="utf-8"/>
<meta name="viewport" content="width=device-width,initial-scale=1"/>
<title>نقشهٔ راه ناول‌فا | از بتای ۲ تا نسخهٔ ۱٫۰</title>
<style>
@font-face{font-family:V;src:url("@REG@")}@font-face{font-family:V;font-weight:700;src:url("@BOLD@")}
*{box-sizing:border-box}body{margin:0;background:#11101c;color:#f2efff;font:15px/1.95 V,Tahoma,sans-serif}
main{width:min(1050px,93%);margin:auto;padding-bottom:40px}
header,.brand,nav,.tabs,summary,.facts,footer{display:flex;align-items:center;gap:13px}
header,nav,footer{justify-content:space-between}
header{padding:24px 0}.brand{font-size:20px;font-weight:700}.brand img{width:38px;border-radius:10px}
small,footer{color:#b3adca;font-size:13px}
h1,h2,h3,p{margin:0}h1{font-size:clamp(24px,3.6vw,40px);line-height:1.6;margin:8px 0}
h2{font-size:21px}h3{font-size:17px}
button{font:inherit;color:inherit;background:none;border:1px solid #38354d;border-radius:11px;cursor:pointer;padding:6px 14px;font-size:13px}
button:hover,button[aria-pressed=true]{background:#39305e;color:#e5d9ff;border-color:#826ccd}
button:focus-visible,summary:focus-visible{outline:2px solid #cdacff}
.hero{position:relative;background:linear-gradient(100deg,#48377a,#302450 60%,#251e40);border-radius:24px;isolation:isolate;overflow:hidden;padding:39px 44px;border:1px solid #675c8d55}
.hero:before{position:absolute;content:"";background:url("@ART@") left 42%/cover;width:68%;left:0;top:0;bottom:0;mask-image:linear-gradient(90deg,black 45%,transparent);z-index:-1}
.hero>div{width:55%}.hero p{font-size:15px;color:#ddd6f1}
.eyebrow{font-size:13px;color:#dcc7ff}
.eyebrow:before,.status:before{display:inline-block;content:"";width:7px;height:7px;border-radius:50%;margin-left:8px;background:currentColor}
.facts{display:grid;grid-template-columns:repeat(3,1fr);margin-top:15px;align-items:stretch}
.facts div,details{background:#1a1928;border:1px solid #302e46;border-radius:16px}
.facts div{padding:18px 22px}
.facts strong{display:block;font-size:24px;color:#f5eeff}
.facts span{font-size:13px;color:#c6bfd9}.facts strong small{font-weight:400;margin-right:5px}
.caption{color:#a9a2be;margin:10px 2px 22px;font-size:13px}
nav{padding:12px 2px 17px}.tabs{gap:6px;flex-wrap:wrap}
details{margin-bottom:10px;overflow:hidden}
summary{padding:16px 22px;list-style:none;cursor:pointer;gap:18px}
summary::-webkit-details-marker{display:none}
summary small{display:block;line-height:1.5}
.step{font-size:19px;font-weight:700;color:#c9afff;background:#33294c;display:grid;place-items:center;width:47px;height:47px;border-radius:13px;flex-shrink:0}
.status{margin-right:auto;font-size:12px;color:#c8b3ff;background:#33294c;border-radius:9px;padding:4px 12px;white-space:nowrap}
[data-state=done] .status,[data-state=done] .step{color:#8ce0cb;background:#133b3a}
[data-state=planned] .status,[data-state=planned] .step{color:#b9bccf;background:#2b2b40}
summary i{width:9px;height:9px;transform:rotate(-45deg);border-left:2px solid #b3aecf;border-bottom:2px solid #b3aecf;margin:0 7px 5px}
details[open] i{transform:rotate(135deg);margin-bottom:-4px}
details[open]{border-color:#7861b7}
.body{padding:0 89px 21px 34px}
.body>div{display:grid;grid-template-columns:110px auto;margin-top:12px}
.body .what{display:block;background:#262239;border-radius:10px;padding:10px 14px;margin:0 0 19px;color:#e1d5ff}
.body b{color:#bfa3ff;font-size:14px}.body p{color:#d0cbe3;font-size:14px}
code{display:block;color:#a09aba;text-align:left;font:12px/1.7 monospace;margin-top:18px;overflow-wrap:anywhere}
footer{margin-top:26px}.end{border-right:3px solid #af90ff;padding-right:16px;margin-top:25px;color:#ccc5dd;font-size:14px}
@media(max-width:730px){
 header{padding:15px 0}.brand{font-size:16px;gap:7px}.brand small{display:none}
 .hero{padding:22px 20px 112px}.hero>div{width:100%}
 .hero:before{width:100%;top:auto;height:145px;mask-image:linear-gradient(0deg,black,transparent)}
 .facts{grid-template-columns:1fr;gap:6px}
 .facts div{padding:9px 14px;display:flex;align-items:center;gap:14px;flex-wrap:wrap}
 .facts strong{font-size:18px;min-width:85px}.facts small{font-size:11px}
 nav{align-items:flex-start;flex-direction:column}button{padding:5px 10px}
 summary{display:grid;grid-template-columns:39px 1fr 22px;gap:7px 12px;padding:14px}
 summary h3{font-size:15px}summary small{display:none}summary i{grid-row:1 / 3;grid-column:3}
 .step{grid-row:1 / 3;width:39px;height:39px;font-size:16px}
 .status{grid-column:2;margin:0;justify-self:start;font-size:11px;padding:1px 7px}
 .body{padding:0 16px 18px}.body>div{display:block}.body p{margin-top:3px}
}
@media print{
 body{background:white;color:#141523;font-size:11pt}
 .hero:before,button,.tabs,summary i{display:none}
 .hero,.facts div,details,.body .what{background:white;border-color:#bebed1!important}
 .hero>div{width:100%}.hero{padding:14px}
 main{width:100%}details{break-inside:avoid}
 .body{padding:0 18px 15px}.body p,.body b,.hero p,small,.facts strong,.facts span,.caption,footer,code,.end,.body .what,.eyebrow{color:#35334d}
}
</style></head>
<body><main>
<header><div class="brand"><img alt="" src="@ICON@">ناول‌فا<small>نسخهٔ دسکتاپ ویندوز</small></div>
<button onclick="window.print()">چاپ نقشهٔ راه</button></header>
<section class="hero"><div><span class="eyebrow">برنامهٔ توسعهٔ نسخهٔ ۱٫۰</span>
<h1>از بتای دوم تا نسخهٔ کامل</h1>
<p>اولویت با باز شدن سریع کتابخانه و حفظ سوابق مطالعه است. هر فاز را باز کنید تا امکانات فعلی، کارهای باقی‌مانده و معیار تحویل را ببینید.</p></div></section>
<section class="facts">
<div><strong>۳٫۷ <small>ثانیه</small></strong><span>شروع بتای اول از داخل ZIP در فیلم</span></div>
<div><strong>۹۷٫۵٪ <small>کاهش</small></strong><span>حجم دادهٔ فهرست در آزمون ۵۰۰ کتاب</span></div>
<div><strong>زیر ۱ <small>ثانیه</small></strong><span>هدف اجرای تکراری روی ویندوز</span></div>
</section>
<p class="caption">در کتابخانهٔ آزمایشی با ۱۰۰ فصل برای هر کتاب، فهرست از ۳٬۶۳۲٬۴۱۲ به حدود ۹۰ هزار بایت رسید. زمان اجرای نسخهٔ جدید روی ویندوز هنوز اندازه‌گیری نشده است.</p>
<nav><h2>مراحل ساخت</h2><div class="tabs">
<button data-filter="all" aria-pressed="true">همهٔ مراحل</button>
<button data-filter="current" aria-pressed="false">در حال تکمیل</button>
<button data-filter="planned" aria-pressed="false">مراحل بعدی</button>
<button id="expand">باز کردن همه</button></div></nav>
<section id="steps">@CARDS@</section>
<p class="end">نسخهٔ مرجع، پروژهٔ سی‌شارپ ۲۸ است. تا بررسی قفل خصوصی و سازگاری پشتیبان‌ها، فایل‌های اصلی و یک کپی جدا از داده‌های قدیمی نگه‌داری شوند.</p>
<footer><span>ناول‌فا · نقشهٔ انتشار ۱٫۰</span><span dir="ltr">Windows x64 &nbsp; / &nbsp; Beta 2</span></footer>
</main>
<script>
const phases=[...document.querySelectorAll('details')],buttons=[...document.querySelectorAll('[data-filter]')],expand=document.getElementById('expand')
function label(){expand.textContent=phases.every(x=>x.hidden||x.open)?'بستن همه':'باز کردن همه'}
for(const p of phases)p.ontoggle=label
for(const btn of buttons)btn.onclick=()=>{
 for(const b of buttons)b.setAttribute('aria-pressed',String(btn===b))
 const filter=btn.dataset.filter
 for(const p of phases)p.hidden=filter!=='all'&&filter!==p.dataset.state
 label()
}
expand.onclick=()=>{const value=phases.some(x=>!x.hidden&&!x.open);for(const p of phases)if(!p.hidden)p.open=value;label()}
let saved=[]
window.onbeforeprint=()=>{saved=phases.map(x=>[x.hidden,x.open]);for(const p of phases){p.hidden=false;p.open=true}}
window.onafterprint=()=>phases.forEach((x,i)=>{[x.hidden,x.open]=saved[i]})
</script></body></html>'''
for tag,name,mime in [('REG','Vazirmatn-Regular.ttf','font/ttf'),('BOLD','Vazirmatn-Bold.ttf','font/ttf'),('ICON','AppLogo.png','image/png'),('ART','night.svg','image/svg+xml')]:
    html=html.replace('@'+tag+'@',emb(name,mime))
html=html.replace('@CARDS@','\n'.join(cards))
Path(sys.argv[1] if len(sys.argv)>1 else 'NovelFa-Roadmap.html').write_text(html,encoding='utf8')
