// SPDX-License-Identifier: Apache-2.0
import {writeFileSync,readFileSync,mkdirSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {join} from 'node:path'
import {assemble,names,read,table} from './lib/edition.mjs'
import assert from 'node:assert/strict'
const esc=x=>String(x).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;')
const p=t=>'<p>'+esc(t)+'</p>'
const link=(u,t)=>'<a href="'+esc(u)+'" target="_blank" rel="noopener noreferrer">'+esc(t)+' ↗</a>'
const duration=n=>Math.floor(Math.round(n)/60)+'m '+String(Math.round(n)%60).padStart(2,'0')+'s'
function article(c){
 const state=c.disposition||'direct'
 const r=c.reg
 return '<article class="pair" data-status="'+state+'" data-area="'+c.id[0]+'" id="'+c.id+'">'+
 '<p class="kicker">'+esc(c.id+'  /  '+names[c.id[0]]+'  /  '+state)+'</p><h2>'+esc(c.topic)+'</h2>'+
 p(c.question)+'<h3>Assessment</h3>'+p(c.decision)+
 (c.review?'<section class="review '+state+'"><div class="stamp">Workbench review</div>'+p(c.review)+link(c.thread,'Open project batch')+'</section>':'')+
 '<details><summary>'+esc(c.studies)+'</summary>'+
 c.trial.map((s,i)=>'<section class="trial">'+p(i?c.second:c.first)+link(s.url,s.author+' · PMID '+s.pmid)+
 '<br><small>'+esc(s.title)+(s.seen?' · Earlier benchmark source':'')+'</small></section>').join('')+
 (r?'<section class="scope"><b>US decision · '+esc(r.date)+'</b>'+p(r.scope)+link(r.url,'FDA decision')+
 (r.related?' &nbsp; '+link(r.related,'Later change'):'')+'</section>':'')+
 '<h3>Alternative explanation</h3>'+p(c.rival)+'<h3>Discriminating test</h3>'+p(c.test)+
 (c.extra.length?'<h3>Additional checks</h3>'+c.extra.map(s=>link(s.url,s.locator)).join('<br>'):'')+
 '</details></article>'
}
function filters(){
 const el=id=>document.getElementById(id),rows=Array.from(document.querySelectorAll('article'))
 function refresh(){
  const words=el('query').value.trim().toLowerCase().split(/\s+/)
  const area=el('project').value,review=el('outcome').value
  for(const r of rows){
   const t=r.textContent.toLowerCase()
   r.hidden=!!((area&&r.dataset.area!==area)||(review&&review!==r.dataset.status)||words.some(w=>!t.includes(w)))
  }
  el('found').textContent=rows.filter(x=>!x.hidden).length+' of '+rows.length+' questions'
 }
 for(const id of ['query','project','outcome'])el(id).addEventListener('input',refresh)
 el('clear').addEventListener('click',()=>{
  for(const id of ['query','project','outcome'])el(id).value=''
  refresh()
 })
 refresh()
}
export function render(x){
 const {timing:t,totals:g}=x
 const {direct,assisted,netSaved}=t.paired
 const script='('+filters.toString()+')()'
 const digest=createHash('sha256').update(script).digest('base64')
 const opts=map=>Object.entries(map).map(([k,v])=>'<option value="'+k+'">'+esc(v)+'</option>').join('')
 const metrics=[['Direct route',direct],['Workbench route',assisted],['Monitoring',t.operations.monitoring],[netSaved<0?'Extra active time':'Active time saved',Math.abs(netSaved)]]
 return ['<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">',
 '<meta name="referrer" content="no-referrer"><meta http-equiv="Content-Security-Policy" content="default-src \'none\'; style-src \'unsafe-inline\'; script-src \'sha256-'+digest+'\'; base-uri \'none\'; form-action \'none\'">',
 '<title>Workbench · Independent evidence check</title><style>'+read('lib/review.css')+'</style><body>',
 '<header><div class="wrap"><p class="kicker">Public research · 18 December 2026</p><h1>What did offloading save?</h1>',
 '<div id="summary">12 matched pairs · 3 Workbench threads · 48 primary publications · 8 FDA decisions</div>',
 '<div class="metrics">'+metrics.map(([k,v])=>'<div><small>'+k+'</small><b>'+duration(v)+'</b></div>').join('')+'</div>',
 p('Workbench answers · '+g.retained+' retained · '+g.qualified+' qualified · '+g.corrected+' corrected')+'</div></header>',
 '<main class="wrap"><section id="catalogue"><details><summary>Timing and interpretation</summary>',
 p('Each project received four public questions in one batch. The direct controls used different trials. The same assistant reviewed both arms. Workbench and direct questions are paired by number and approximate difficulty.'),
 p('Each route includes '+duration(t.paired.commonCollectionPerRoute)+' for the same public collection. Direct synthesis took '+duration(t.paired.directSynthesis)+'. Workbench preparation and monitoring took '+duration(t.paired.operations)+', followed by '+duration(t.paired.verification)+' for checking and corrections.'),
 p('The field experiment took '+duration(t.elapsed)+' including both routes and separate implementation. The estimate excludes synchronous tool waits from active work. It measures assistant time, with no estimate of human labour.'),
 p('The identifiers and extracts were collected separately before reading the generated answers. The reviewer checked the principal comparisons and relevant FDA decisions. Additional claims in the original threads may remain unverified.'),'</details>',
 '<div class="filters" role="search"><label>Search<input type="search" id="query" placeholder="Trial or topic"></label>',
 '<label>Project<select id="project"><option value="">All projects</option>'+opts(names)+'</select></label>',
 '<label>Assessment<select id="outcome"><option value="">All questions</option>'+opts({corrected:'Corrected',qualified:'Qualified',retained:'Retained',direct:'Direct control'})+'</select></label>',
 '<button id="clear">Reset</button></div><p id="found" role="status">24 questions</p>',
 x.cases.map(article).join('\n'),'<footer>'+p('Historical evidence through 31 December 2025. The source records use the original trial publications and selected official decisions. This is a research benchmark. Current regulatory status and clinical advice are outside its scope.')+
 p('The file works offline. Public links require internet access and Workbench threads require project access.')+'</footer></section></main>',
 '<script>'+script+'</script></body></html>\n'].join('\n')
}
if(import.meta.main){
 const [action,dir]=process.argv.slice(2)
 assert.ok(['build','verify'].includes(action)&&dir)
 const x=assemble(),output={'index.html':render(x),'cases.csv':table(x),'cases.json':JSON.stringify(x,null,2)+'\n'}
 if(action==='build')mkdirSync(dir)
 for(const [name,body] of Object.entries(output)){
  if(action==='build')writeFileSync(join(dir,name),body,{flag:'wx'})
  assert.ok(readFileSync(join(dir,name),'utf8')===body,'Mismatch in '+name)
 }
 console.log(x.totals)
}
