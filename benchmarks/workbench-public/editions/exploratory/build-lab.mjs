// SPDX-License-Identifier: Apache-2.0
import {scenarios,panels} from './lib/lab.mjs'
import {align} from './lib/align.mjs'
import {json,save,refs,html,esc,table} from './lib/html.mjs'
const cite=refs(['M','R','A'].flatMap(k=>json('data/'+k+'-direct.json').sources).concat(json('data/analysis-sources.json')))
const scenariosData=scenarios(),items=panels(scenariosData)
const contrasts=json('examples/align.json'),results=align(contrasts)
const idToRow=new Map(contrasts.rows.map(r=>[r.id,r]))
const titles=['Two pain outcomes in the same trial','VAPOUR and VERTOS IV','Pain interference at different visits','Randomised and external controls','COBALT and the US safety analysis']
const renderEffect=id=>{
 const x=idToRow.get(id)
 return '<p><b>'+esc(x.population)+'</b> · '+esc(x.endpoint)+' · '+esc(x.time??'time unresolved')+' · '+esc(x.analysis)+'<br>'+esc(x.metric)+' '+x.value+' (95% CI '+x.interval.join(' to ')+') · '+cite([x.source])+'</p>'
}
const details=results.map((r,i)=>`<details><summary>${titles[i]}</summary>
${r.pair.map(renderEffect).join('')}
<p>Differences in ${r.differences.join(', ')}.${r.unknown.length?' Unresolved fields include '+r.unknown.join(', ')+'.':''}
${r.shared.length?'Shared cohort · '+r.shared.join(', '):'No shared cohort declared.'}</p>
<p class="checked">${r.oppositePointDirections?'The point estimates point in opposite directions.':'These point estimates do not oppose one another.'} ${esc(r.caution)}</p></details>`).join('')
const sections=items.map(p=>`<article id="${p.id}"><div class="kicker">${p.kicker}</div><h2>${p.title}</h2>
<p>${p.intro}</p><div class="choose"><label for="control-${p.id}">${p.control}</label><b id="value-${p.id}"></b></div>
<input id="control-${p.id}" type="range" min="0" max="${p.points.length-1}" value="${p.initial}">
<div class="reading" aria-live="polite"><small>${p.measure}</small><strong></strong><p></p></div>
<p class="muted">${p.caveat}</p>${p.id==='score'?'<p>The published mean reduction was 4.2 versus 3.0 at 14 days. Change from baseline is a different measure from the final mean.</p>':''}
<div class="sources">${cite(p.refs)}</div><button type="button">Reset example</button></article>`).join('')
const body=`<header><div class="wrap"><p class="kicker">Public evidence · Research tools</p><h1>What can the data establish?</h1>
<p id="summary">Move a slider to test a claim. All calculations run from fixed local examples. No individual records are used.</p></div></header>
<main class="wrap"><div class="tabs"><a href="index.html">Investigation review</a> · <a href="#alignment">Compare outcomes</a> · <a href="#reuse">Check cohort reuse</a></div>
<div class="tools">${sections}</div>
<section id="alignment"><h2>Do the studies disagree?</h2>${details}</section>
<section id="reuse"><h2>Where do studies share participants?</h2><p>Each pair below has a study or cohort in common. The maximum counts rows that can be selected together without reusing a declared cohort. Different identifiers cannot rule out overlap.</p>
${scenariosData.reuseResults.map((r,i)=>`<details><summary>${['Methods laboratory','RareBurden','Medicines Atlas'][i]} · up to ${r.maxDisjoint} of ${r.rows} rows without declared reuse</summary>
<p>One possible set includes ${r.example.join(', ')}. There are ${r.optimalSets} largest sets. This calculation makes no judgement about study quality.</p>
${r.pairs.map(p=>'<p>'+p.left+' and '+p.right+' share '+p.shared.join(', ')+'.</p>').join('')}
<p>${cite([...new Set(r.pairs.flatMap(p=>[p.left,p.right]).map(t=>t.split('-')[0]))])}</p></details>`).join('')}</section>
<footer>Historical public research through 31 December 2025. The fictional examples illustrate sensitivity to assumptions. No treatment guidance. <a href="align.csv">Download the comparisons</a></footer></main>`
const css=`
.tabs{padding:1.4rem 0}.tools{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:1rem}
.tools h2{font-size:1.75rem}.choose{display:flex;align-items:center;justify-content:space-between;gap:1rem;margin-top:1rem}
.choose b{white-space:nowrap;color:var(--teal)}input[type=range]{accent-color:var(--teal);padding:0;cursor:pointer;margin:0}
.reading{background:#e7f4f0;border-left:3px solid var(--teal);padding:1rem;margin-bottom:1rem}
.reading strong{display:block;font-size:1.3rem;padding:.3rem 0;color:#065a50}
.sources{font-size:.85rem;margin-bottom:.8rem}section{margin:2.2rem 0 1rem}
details p{margin-top:.8rem}summary{padding:.25rem 0}button{font-size:.86rem}
@media(max-width:800px){.tools{grid-template-columns:1fr}}
`
const js=`for(const {id,initial,points} of ${JSON.stringify(items).replaceAll('<','\\u003c')}){
 const root=document.getElementById(id),input=root.querySelector('input')
 function show(){
   const p=points[Number(input.value)]
   root.querySelector('.choose b').textContent=p.label
   input.setAttribute('aria-valuetext',p.label)
   root.querySelector('strong').textContent=p.value
   root.querySelector('.reading p').textContent=p.detail
 }
 input.addEventListener('input',show)
 root.querySelector('button').addEventListener('click',()=>{input.value=initial;show()})
 show()
}`
save('review/lab.html',html({title:'Public evidence laboratory',body,css,js}))
table('align',results.map((r,i)=>({title:titles[i],pair:r.pair.join(' / '),differences:r.differences.join(', '),unknown:r.unknown.join(', '),shared:r.shared.join(', '),opposite:r.oppositePointDirections,caution:r.caution})))
