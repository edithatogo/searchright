// SPDX-License-Identifier: Apache-2.0
import {readdirSync,readFileSync} from 'node:fs'
import {join} from 'node:path'
import {fileURLToPath} from 'node:url'
import {json,fields,sha,indexBy,requireThat,array,label,ordered} from './core.mjs'
import {evaluateSplit,linkReports,seenIndex} from './linkage.mjs'
import {csv} from './csv.mjs'
export const base=fileURLToPath(new URL('../',import.meta.url))
export const projects={M:'Research Methods Laboratory',R:'RareBurden Commons',A:'Global Medicines Atlas'}
export const load=path=>json(join(base,path))
export const inputs=()=>readdirSync(join(base,'research')).filter(n=>/^[MRA][1-9]\d*\.json$/.test(n)).sort()
export function readCards(){
 const seen=seenIndex(load('data/seen.json').rows)
 const plan=new Map(load('timing/plan.json').questions)
 const cards=inputs().map(name=>{
   const bytes=readFileSync(join(base,'research',name))
   const c=JSON.parse(bytes)
   requireThat(c.id+'.json'===name,'Case ID and filename disagree')
   validateCard(c,plan)
   return {...c,hash:sha(bytes)}
 })
 return describe(cards,seen)
}
export function validateCard(c,plan){
 fields(c,['id','question','decision','rival','test','records'])
 requireThat(plan.get(c.id)===c.question,'Question changed or missing '+c.id)
 for(const k of ['id','question','decision','rival','test'])label(c[k],k)
 array(c.records,'records',1).forEach((x,i)=>requireThat(x.id===c.id+'-'+(i+1),'Fact ID out of sequence'))
 return c
}
export function describe(cards,seen){
 const index=indexBy(cards)
 const rows=cards.flatMap(c=>c.records)
 const linked=linkReports(rows,seen)
 const split=evaluateSplit(rows)
 const facts=indexBy(linked.records)
 const cases=cards.map(c=>{
   const evidence=c.records.map(r=>facts.get(r.id))
   const clinical=evidence.filter(r=>r.role!=='document')
   const families=ordered(clinical.flatMap(r=>r.groups))
   const documents=ordered(evidence.map(r=>r.doc))
   return {...c,records:evidence,families,documentCount:documents.length,
      pooled:clinical.filter(r=>r.role==='pool').length,
      evidenceRows:evidence.length,context:evidence.length-clinical.length}
 })
 const prior=linked.records.filter(r=>r.prior.length)
 const collisions=split.components.filter(x=>new Set(x.members.map(f=>f.split('-')[0])).size>1)
 const memberships=linked.trialLinks
 const repeated=memberships.filter(x=>x.repeated)
 const noParent=memberships.filter(x=>!x.hasOriginal)
 return {questions:index.size,facts:linked.records.length,distinctDocumentIds:linked.documents,
  priorMatches:prior.map(x=>({id:x.id,prior:x.prior})),families:memberships.length,
  repeatedFamilies:repeated.length,missingOriginal:noParent.map(x=>x.group),crossQuestionLinks:collisions,
  repeatedDocuments:linked.repeatedDocuments,links:memberships,cases,
  caution:'Memberships are curated trial or cohort labels. An analysis can reuse people from more than one group. Unmapped original reports and unknown links are retained. Different document identifiers need not represent independent publications.'}
}
export function tables(study){
 const make=rows=>csv(Object.keys(rows[0]),rows)
 const decisions=study.cases.map(({id,question,decision,rival,test,evidenceRows,documentCount,context,families,hash})=>
  ({id,project:projects[id[0]],question,decision,rival,test,evidenceRows,documentCount,context,families:families.join(' | '),sha256:hash}))
 const facts=study.cases.flatMap(c=>c.records.map(({id,url,locator,finding,role,groups,doc,prior})=>
  ({question:c.id,id,role,groups:groups.join(' | '),url,locator,finding,doc,prior:prior.join(' | ')})))
 const links=study.links.map(r=>({group:r.group,reports:r.reports.join(' | '),originals:r.originals.join(' | '),
   reuse:r.repeated?'reported more than once':'single entry',root:r.hasOriginal?'present':'original absent'}))
 return {'decisions.csv':make(decisions),'evidence.csv':make(facts),
   'families.csv':csv(['group','reports','originals','reuse','root'],links)}
}
