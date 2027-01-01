<script lang="ts">
  import {num,today,type Prefs,type Book} from './api'
  export let books:Book[]
  export let prefs:Prefs
  const days=Array.from({length:91},(_,i)=>{
    const date=new Date()
    date.setDate(date.getDate()-i)
    const k=date.toDateString()
    return {label:date.toLocaleDateString('fa-IR',{weekday:'short'}),minutes:Math.floor((k===prefs.date?prefs.seconds:prefs.history[k]||0)/60)}
  })
  const week=days.slice(0,7).reverse()
  const peak=Math.max(...week.map(d=>d.minutes),1)
  const start=days[0].minutes?0:1
  const gap=days.slice(start).findIndex(d=>!d.minutes)
  const streak=gap===-1?days.length-start:gap
  const total=week.reduce((acc,d)=>acc+d.minutes,0)
</script>
<h3>گزارش مطالعه</h3>
<div class="summary">
  <span>هفت روز اخیر<b>{num(total)} دقیقه</b></span>
  <span>مطالعهٔ پیاپی<b>{num(streak)} روز</b></span>
  <span>کتاب‌های تمام‌شده<b>{num(books.filter(b=>b.state.finished).length)}</b></span>
  <span>کل زمان ثبت‌شده<b>{num(Math.floor(prefs.lifetime/60))} دقیقه</b></span>
</div>
<div class="chart">
  {#each week as day,i}
    <div class:last={i===6}><b>{num(day.minutes)}</b><i style:height={4+day.minutes/peak*78+'px'}></i>{i===6?'امروز':day.label}</div>
  {/each}
</div>
<p>زمان به دقیقه در پنجرهٔ فعال ثبت می‌شود. یک روز با دست‌کم یک دقیقه مطالعه در شمار روزهای پیاپی می‌آید.</p>
<style>
  .summary{display:grid;grid-template-columns:1fr 1fr;gap:9px}
  .summary span{background:var(--soft);color:var(--muted);border-radius:13px;padding:12px;font-size:13px}
  .summary b{display:block;font-size:19px;color:var(--text);margin-top:6px}
  .chart{display:flex;align-items:flex-end;justify-content:space-between;margin-top:25px}
  .chart div{display:grid;justify-items:center;font-size:11px;gap:5px;color:var(--muted)}
  .chart i{background:var(--active);width:25px;border-radius:7px}.chart .last i{background:var(--btn)}
  .chart b{color:var(--accent);font-size:13px}
</style>
