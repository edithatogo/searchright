// SPDX-License-Identifier: Apache-2.0
import './build-lab.mjs'
import {snapshot} from './lib/review.mjs'
import {save,refs,html,esc,table} from './lib/html.mjs'
const {overall:o,groups:g,cards,direct,sources,timing:t,plan,log}=snapshot()
const cite=refs(sources)
const clock=v=>{const s=Math.round(Math.abs(v));return (v<0?'−':'')+Math.floor(s/60)+'m '+String(s%60).padStart(2,'0')+'s'}
const format=v=>v.map(clock).join(' – ')
const status={added:'Added',overlap:'Overlap',held:'Held'}
const e=esc
const metric=(key,val)=>'<div><small>'+key+'</small><b>'+val+'</b></div>'
const directView=d=>`<div class="trial"><div class="tag">Direct · ${d.id} · ${d.category}</div><b>${e(d.title)}</b><p>${e(d.basis)}</p><p>${e(d.decision)}</p><p class="sources">${cite(d.refs)}</p></div>`
const render=c=>`<article id="${c.id}" class="pair" data-project="${c.project}" data-lane="${c.id[1]}" data-status="${c.status}" data-correction="${c.correction}">
<div class="ref"><span>${e(c.name)} &nbsp; / &nbsp; ${c.category} · ${c.id.slice(1)}</span><span class="${c.status}">${status[c.status]}${c.correction?' · corrected':''}</span></div>
<h2>${e(c.title)}</h2>
<p class="lead">${e(c.native)}</p><div class="review ${c.correction?'corrected':c.status==='held'?'unresolved':''}"><div class="stamp">Review decision</div><p>${e(c.decision)}</p></div>
<p class="sources">${cite(c.refs)}</p>
<details><summary>Closest direct findings · ${c.matched.length}</summary>${c.matched.map(id=>directView(direct.find(r=>r.id===id))).join('')||'No matching direct proposal.'}</details>
<a class="thread" href="${e(c.url)}" rel="noreferrer">Open original Workbench answer ↗</a></article>`
const summaryTable=`<div class="scroll"><table><thead><tr><th>Breakdown</th><th>Added</th><th>Overlap</th><th>Held</th><th>Corrected¹</th></tr></thead><tbody>${g.map((r,i)=>`<tr class="${i===3?'split':''}"><th scope="row">${r.label}</th><td>${r.added} / ${r.slots}</td><td>${r.overlap}</td><td>${r.held}</td><td>${r.corrections}</td></tr>`).join('')}</tbody></table></div>
<p class="muted">¹ A correction flags a material qualification or repair in the retained interpretation. It can apply to any result. The two breakdowns cover the same 18 proposals.</p>`
const body=`<header><div class="wrap">
<p class="kicker">Public research &nbsp; / &nbsp; 18 December 2026</p>
<h1>What did Workbench add?</h1>
<p id="summary">Three projects · Six proposals each · Evidence through 31 December 2025</p>
<div class="metrics">${metric('Distinct additions',o.added+' / 18')}${metric('Direct research',clock(t.direct))}${metric('Workbench with review',clock(t.workbenchWithChecks))}${metric('Net active time saved',clock(t.substitutionNet))}</div>
</div></header>
<main class="wrap">
<div class="jump"><a href="lab.html">Explore the five calculators →</a><a href="#leads">Review proposals ↓</a><a href="#sources">Source catalogue ↓</a></div>
<section class="overview"><div><h2>What changed</h2>${summaryTable}</div>
<div class="note"><h3>Use as a second search</h3>
<p>Each retained idea changes a test, interpretation or evidence search. Hypotheses still need testing. A reused cohort can suggest a new analysis without adding participants.</p>
<p>Adding this pass to direct research cost ${clock(t.workbenchWithChecks)} of active time, about ${clock(t.secondsPerAddition)} per addition. Excluding all additions that needed a material correction leaves ${o.added-o.addedWithCorrection}.</p>
<p>Two added hypotheses and two added contradictions needed correction. Four of the five extra evidence leads needed repair.</p><p><b>${clock(t.activeImplementation)}</b> of implementation proceeded during the field run. Parallel work is reported separately from net savings.</p></div></section>
<details id="methods"><summary>How the timing and novelty comparison worked</summary>
<p>One Workbench thread per project. The same assistant assembled and fingerprinted a separate public-source comparison before reading answers. Each side had two hypotheses, two apparent contradictions and two evidence leads. A new citation for an existing decision earned no extra credit. Evaluation was unblinded, with no separate reviewer. Novelty is relative to the frozen answers.</p>
<p>Dates, counts, endpoints and causal limits were checked for the decisions shown here. Descriptions paraphrase the responses. Peripheral assertions and proposed numeric thresholds in the linked chats carry no endorsement. A shared database flags possible dependence, and shared participants require specific evidence.</p>
<p>Elapsed field time was ${clock(t.elapsed)}. The observed Workbench completion window was ${format(t.batchElapsedBracket)} after dispatch, based on sampled user-interface states. The observed window includes pauses. The implementation overlap estimate was ${clock(t.implementationDuringOneOrMore[0])} with at least one thread and ${format(t.implementationDuringAllThree)} with all three. Busy indicators cannot prove compute time.</p>
<p>Active time is elapsed phase time less measured blocking waits and an estimated ${clock(t.estimatedInterruption)} interruption. Workbench used ${clock(t.access)} for initial access, ${clock(t.briefAndSend)} to prepare and submit, ${clock(t.controlChecks)} for separate status and extension checks and ${clock(t.phases.V.active)} for retrieval, source checks, adjudication and corrections. The verification phase includes any checks made alongside retrieval.</p>
<p>Subtracting Workbench plus verification from direct effort gives ${clock(t.substitutionNet)} at equal slot capacity. The outputs differ. Making standalone checks free yields ${clock(t.ifMonitoringFree)}. Removing all setup and checks except verification yields ${clock(t.ifAllSetupFree)}. Charging the entire direct evidence search to the assisted route yields ${clock(t.chargingFullDirectVerification)}. Shared planning, independent implementation and measurement tools were excluded from both routes.</p>
<p>Charging the estimated interruption to direct work still gives ${clock(t.ifRecoveryCountedAsDirect)}. Control checks include two skipped extension offers. After the baseline freeze, live search traces informed verification before all answers finished.</p>
<p><a href="../trial/plan.json">Frozen questions and rules</a> · <a href="../trial/log.json">UTC observations</a> · <a href="../trial/results.json">Detailed calculation</a></p>
</details>
<details><summary>All 18 independent comparison proposals</summary>${plan.topics.map(([id,name,q])=>'<h3>'+e(name)+'</h3><p>'+e(q)+'</p>'+direct.filter(r=>r.project===id).map(directView).join('')).join('')}</details>
<div id="leads" class="filters"><label>Project<select id="project"><option value="">All projects</option>${g.slice(0,3).map(r=>'<option value="'+r.id+'">'+r.label+'</option>').join('')}</select></label>
<label>Task<select id="lane"><option value="">All tasks</option>${g.slice(3).map(r=>'<option value="'+r.id+'">'+r.label+'</option>').join('')}</select></label>
<label>Outcome<select id="status"><option value="">All outcomes</option><option value="added">Added</option><option value="overlap">Overlap</option><option value="held">Held</option><option value="correction">Corrected</option><option value="strict">Added without correction</option></select></label>
<button id="clear">Clear filters</button></div><p id="found" role="status"></p>
<div id="catalogue">${cards.map(render).join('')}</div>
<section id="sources"><h2>Source catalogue</h2><p>Each record identifies a publication or official document. Multiple records can cover one group of participants. Date of lookup was 18 December 2026.</p>
<ol>${sources.toSorted((a,b)=>a.id.localeCompare(b.id,'en',{numeric:true})).map(r=>'<li><div class="tag">'+e(r.family)+'</div>'+cite([r.id])+'<p>'+e(r.locator)+'</p></li>').join('')}</ol></section>
<footer>Public research only. No clinical or legal recommendations. Original thread links require Workbench access. <a href="leads.csv">Review CSV</a> · <a href="direct.csv">Direct CSV</a> · <a href="sources.csv">Source CSV</a></footer></main>`
const css=`
.jump,.overview{display:flex;justify-content:space-between;gap:1rem;flex-wrap:wrap;margin:1.75rem 0}
.jump{font-weight:600}.overview>div{min-width:0;flex:1 1 460px}.scroll{overflow:auto}
table{width:100%;font-size:.9rem;text-align:right;border-collapse:collapse;margin:.5rem 0}
td,th{padding:.45rem;border-bottom:1px solid var(--edge);font-variant-numeric:tabular-nums}
.split th,.split td{border-top:2px solid var(--muted)}th:first-child{text-align:left}
.note{padding:1.8rem;background:#e6f1ee;border-radius:10px}.note h3{margin:0;font-size:1.25rem}
.note p,details p{margin-top:.75rem}#leads,.overview{scroll-margin:1rem}
.review{margin:1rem 0}.review p{margin-top:.35rem}.added{color:var(--teal)}.held{color:#99551b}
.sources,.thread{font-size:.88rem}.sources{margin-bottom:1.1rem}
details .trial{margin:1.5rem 0 0;padding-left:1rem;border-left:2px solid var(--edge)}
summary{padding:.2rem 0}.thread{margin-top:1rem}.pair h2{font-size:clamp(1.55rem,3vw,2rem)}
#sources{padding-top:2rem}#found{max-width:1000px;margin:auto}#catalogue article{scroll-margin:2rem}
@media(max-width:550px){th,td{padding:.27rem}table{font-size:.79rem}.jump{display:grid}.note{padding:1rem}}
`
const js=`
const controls=[...document.querySelectorAll('#leads select')]
const cards=[...document.querySelectorAll('article')]
function filter(){
 let n=0
 for(const c of cards){
  c.hidden=!controls.every(x=>!x.value||(x.value==='strict'?(c.dataset.correction==='false'&&c.dataset.status==='added'):x.value==='correction'?c.dataset.correction==='true':c.dataset[x.id]===x.value))
  if(!c.hidden)n++
 }
 document.getElementById('found').textContent=n+' of '+cards.length+' proposals'
}
for(const c of controls)c.addEventListener('change',filter)
document.getElementById('clear').addEventListener('click',()=>{for(const c of controls)c.value='';filter()})
filter()`
save('review/index.html',html({title:'Workbench exploration and evidence review',body,css,js}))
table('leads',cards.map(c=>({...c,matched:c.matched.join(' '),refs:c.refs.join(' ')})))
table('direct',direct.map(c=>({...c,refs:c.refs.join(' ')})))
table('sources',sources)
table('summary',g)
const output={overall:o,groups:g,timing:t}
save('trial/results.json',JSON.stringify(output,null,2)+'\n')
console.log(JSON.stringify(output,null,2))
