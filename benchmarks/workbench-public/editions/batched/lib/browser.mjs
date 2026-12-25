// SPDX-License-Identifier: Apache-2.0
import {readFileSync} from 'node:fs'
import {createHash} from 'node:crypto'
import {chooseCases,browse} from '../web/browse.mjs'
import {array,distinct,fields,requireThat,indexBy,label,one,encode} from './core.mjs'
import {documentID} from './linkage.mjs'
import {projects} from './study.mjs'
import {csv} from './csv.mjs'
const titles={
 M5:'Durability of early valve trial results',M6:'Mechanical support in cardiogenic shock',
 M7:'Which coronary lesions should be treated?',M8:'Transfusion thresholds after infarction',
 R5:'Growth velocity and adult height',R6:'CLN2 and historical controls',
 R7:'Distinct Dravet cohorts under shared protocols',R8:'Porphyria after crossover',
 A5:'Olaratumab and nonconfirmation in sarcoma',A6:'Rucaparib treatment and maintenance',
 A7:'Myeloma monotherapy and later combinations',A8:'Two taxane partners in breast cancer'}
const outcomeNames={retained:'Core retained',qualified:'Qualification required',corrected:'Correction required',unresolved:'Unresolved'}
function details(c,data){
 const out=[]
 for(const r of data.study.links.filter(x=>c.families.includes(x.group))){
   out.push({title:r.group,text:r.reports.join(', ')+'. '+(r.hasOriginal?'Original entry '+r.originals.join(', ')+'.':'No standalone original indexed.')+
     (r.repeated?' Linked reports cannot count as additional independent replications.':'')})
 }
 for(const {input:x,computed:y} of data.applications.filter(x=>x.input.left.source.startsWith(c.id+'-'))){
   out.push({title:x.id,text:x.left.label+' ('+x.left.n+') and '+x.right.label+' ('+x.right.n+') within '+x.parent+
    '. Possible overlap '+y.overlap.join('–')+'. '+x.note})
 }
 for(const r of data.intervals.checks.filter(x=>x.source.startsWith(c.id+'-'))){
   out.push({title:r.source+' · '+r.measure+' · '+r.horizon,
    text:r.outcome+'. '+r.estimate+' ('+r.interval+', '+(r.lower===null?'upper limit ':r.lower+' to ')+r.upper+'). '+r.relation+
     (r.boundary?'. Margin '+r.margin+' ('+r.marginBasis+'), '+r.boundary.permitted+'.':'.')})
 }
 for(const s of data.actions.filter(s=>s.question===c.id)){
   out.push({title:s.jurisdiction+' · '+s.indication,text:s.events.map(e=>e.date+' — '+e.meaning+' ('+e.source+')').join('. ')+'.'})
   for(const r of data.spans.filter(x=>x.id===s.id))out.push({title:'Recorded interval',text:r.first.kind+' to '+r.second.kind+
    ' spans '+r.days+' days. '+r.scope})
 }
 return out
}
export function assemble(data,review,jobs){
 const index=indexBy(review)
 const j=indexBy(jobs)
 requireThat(index.size===data.study.questions&&j.size===3,'Review coverage mismatch')
 distinct(jobs.map(r=>r.url),'project thread')
 const counts={questions:index.size,projects:j.size,documents:data.study.distinctDocumentIds,
   checked:0,anchors:data.study.facts,totals:{retained:0,qualified:0,corrected:0,unresolved:0}}
 const cases=data.study.cases.map(c=>{
   const id=c.id,project=id[0],x=index.get(id)
   requireThat(x&&titles[id],'Missing comparison for '+id)
   fields(x,['id','outcome','observed','action','limit','checked'],['additional'])
   one(x.outcome,Object.keys(outcomeNames),'disposition')
   for(const k of ['action','limit','observed'])label(x[k],k)
   const sources=indexBy(c.records)
   for(const k of distinct(array(x.checked,'references',x.outcome==='unresolved'?0:1)))requireThat(sources.has(k),'Out-of-scope reference '+k)
   for(const v of x.additional??[]){documentID(v.url);label(v.locator);label(v.finding)}
   const thread=j.get(project)?.url
   requireThat(/^https:\/\/workbench\.invalid\/science\/workbench\/projects\/[a-f0-9-]{36}\/threads\/[a-f0-9-]{36}$/.test(thread),'Invalid thread')
   counts.checked+=x.checked.length
   counts.totals[x.outcome]++
   const {decision,rival,test,question}=c
   return {id,title:titles[id],project,question,decision,rival,test,native:{...x,thread},details:details(c,data),
       sources:c.records.map(r=>({...r,kind:r.role,checked:x.checked.includes(r.id)}))}
 })
 return {outcomeNames,projectNames:projects,counts,cases,
   basis:'Review covers selected claims in each Workbench answer. Compared marks a direct source used for this check. A linked report can describe a subset of the original participants. Document counts do not establish independence.'}
}
export function edition(data,review,jobs){
 const model=assemble(data,review,jobs)
 const rows=model.cases.map(c=>({id:c.id,title:c.title,...c.native,checked:c.native.checked.join(' | ')}))
 return {'index.html':researchPage(model),'comparisons.json':encode(model),
   'observations.csv':csv(['id','title','outcome','observed','action','limit','checked','thread'],rows)}
}
function asset(name){
 return readFileSync(new URL('../web/'+name,import.meta.url),'utf8').replace(/\r\n?/g,'\n')
}
export function researchPage(model){
 const data=JSON.stringify(model).replaceAll('<','\\u003c').replaceAll('>','\\u003e')
   .replaceAll('&','\\u0026').replaceAll('\u2028','\\u2028').replaceAll('\u2029','\\u2029')
 const script=("'use strict';\n"+chooseCases.toString()+'\n'+browse.toString()+'\nbrowse('+data+',chooseCases);\n').replace(/\r\n?/g,'\n')
 requireThat(!/<\/script/i.test(script),'Unexpected closing tag')
 const digest=createHash('sha256').update(script).digest('base64')
 return asset('browse.html').replace('__HASH__',()=>digest).replace('__CSS__',()=>asset('browse.css')).replace('__SCRIPT__',()=>script)
}
