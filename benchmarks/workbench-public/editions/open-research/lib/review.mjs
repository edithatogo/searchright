// SPDX-License-Identifier: Apache-2.0
import {createHash} from 'node:crypto'
import {readFileSync} from 'node:fs'
import {requireThat,fields,one,array,distinct,label,indexBy,sha,encode,ordered} from './core.mjs'
import {identity,publicURL} from './provenance.mjs'
import {caseIds,fetchCase,publish} from './workspace.mjs'
import {validateCase} from './benchmark.mjs'
import {csv} from './csv.mjs'
import {browse,chooseCases} from '../web/browse.mjs'

export const outcomeNames={
 retained:'Core retained',
 qualified:'Qualification required',
 corrected:'Correction required',
 unresolved:'Unresolved'
}
export const projectNames={M:'Research Methods Laboratory',R:'RareBurden Commons',A:'Global Medicines Atlas'}
function checkThread(s){
 const u=publicURL(s)
 const m=u.pathname.match(/^\/science\/workbench\/projects\/([a-f0-9-]{36})\/threads\/([a-f0-9-]{36})$/)
 requireThat(m&&u.hostname==='workbench.invalid'&&!u.search&&!u.hash,'Expected an exact Workbench thread')
 return m[1]
}
function checkItem(x,c){
 fields(x,['id','thread','outcome','observed','action','checked','limit'],['additional'])
 if(Object.hasOwn(x,'additional')){
   for(const s of array(x.additional,'additional checks')){
     fields(s,['url','locator','finding'])
     publicURL(s.url)
     label(s.locator,'additional source');label(s.finding,'additional finding')
   }
 }
 one(x.outcome,Object.keys(outcomeNames),'disposition')
 for(const k of ['observed','action','limit'])label(x[k],k)
 const idx=indexBy(c.sources)
 for(const id of distinct(array(x.checked,'checked facts',1),'checked fact')){
   requireThat(idx.has(id),'Reference outside '+c.id+': '+id)
 }
 return checkThread(x.thread)
}

// Source checks refer to direct reference facts that were compared with the
// native answer. They do not certify every sentence in that answer.
export function reconcile(cases,rows){
 const cs=indexBy(array(cases,'reference cases',1))
 const rs=indexBy(array(rows,'observations',1))
 requireThat(cs.size===rs.size,'Different case counts')
 const projects=new Map(),output=[],links=new Set(),sources=new Set()
 const totals=Object.fromEntries(Object.keys(outcomeNames).map(k=>[k,0]))
 let checked=0,anchors=0,additional=0
 for(const id of ordered(cs.keys())){
   const c=cs.get(id)
   requireThat(/^[MRA][1-9]\d*$/.test(id),'Unknown project '+id)
   validateCase(c)
   const r=rs.get(id)
   requireThat(r,'Missing observation '+id)
   const project=checkItem(r,c)
   if(!projects.has(id[0])){
     requireThat(![...projects.values()].includes(project),'Distinct projects share a Workbench ID')
     projects.set(id[0],project)
   }
   requireThat(projects.get(id[0])===project,'Mismatched project in '+id)
   requireThat(!links.has(r.thread),'Reused Workbench thread')
   links.add(r.thread)
   totals[r.outcome]++
   checked+=r.checked.length
   additional+=r.additional?.length??0
   anchors+=c.sources.length
   for(const s of c.sources)sources.add(identity(s.url))
   output.push({id,project:id[0],title:c.title,decision:c.decision,rival:c.rival,test:c.test,
     native:r,sources:c.sources.map(s=>({...s,checked:r.checked.includes(s.id)}))})
 }
 return {version:1,outcomeNames,projectNames,cases:output,
   counts:{questions:cs.size,projects:projects.size,anchors,checked,additional,documents:sources.size,totals},
   basis:'Manual review of decision-critical claims against public sources. A checked link identifies the reference used in the comparison. Unchecked facts belong to the direct research route. The counts do not measure accuracy or independent cohorts.'}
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
export function reviewFiles(model){
 const decisions=model.cases.map(({id,project,title,decision,rival,test,native:r})=>({
   id,project:model.projectNames[project],title,decision,rival,test,outcome:r.outcome,
   workbenchObservation:r.observed,disposition:r.action,limit:r.limit,comparisonAnchors:r.checked.join(' '),thread:r.thread}))
 const bibliography=model.cases.flatMap(c=>c.sources.map(s=>({
   question:c.id,reference:s.id,kind:s.kind,usedInComparison:s.checked?'yes':'no',
   url:s.url,locator:s.locator,finding:s.finding
 })))
 const extra=model.cases.flatMap(c=>(c.native.additional??[]).map(x=>({question:c.id,...x})))
 return {'additional.csv':csv(['question','url','locator','finding'],extra),'index.html':researchPage(model),'review.json':encode(model),
   'questions.csv':csv(Object.keys(decisions[0]),decisions),'sources.csv':csv(Object.keys(bibliography[0]),bibliography)}
}
export function reviewEdition(rows,path){
 const model=reconcile(caseIds().map(fetchCase),rows)
 const files=reviewFiles(model)
 const hashes=Object.fromEntries(Object.entries(files).map(([name,body])=>[name,sha(body)]))
 return {counts:model.counts,hashes,output:path?publish(path,files):null}
}
