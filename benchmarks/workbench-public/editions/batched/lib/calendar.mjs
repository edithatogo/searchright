// SPDX-License-Identifier: Apache-2.0
import {array,day,days,fields,indexBy,label,one,requireThat} from './core.mjs'
import {csv} from './csv.mjs'

// Legal scope is the combination of jurisdiction and indication, including
// line, partner and formulation. A regulatory review or an announcement alone
// does not change the state shown here. Unknown starts remain unknown.
const kinds=['grant','conversion','request','announcement','interim','decision','withdrawal','revocation','nonrenewal']
const starts=new Set(['grant','conversion'])
const exits=new Set(['withdrawal','revocation','nonrenewal'])
export function validateCalendar(items,cases){
 const sources=indexBy(cases.flatMap(c=>c.records))
 indexBy(array(items,'series',1))
 return items.map(s=>{
   fields(s,['id','question','jurisdiction','indication','events'])
   one(s.jurisdiction,['US','EU'])
   label(s.indication)
   const unique=new Set()
   let opened=false,closed=false
   const events=array(s.events,'actions',1).map(e=>{
     fields(e,['date','kind','source','meaning'])
     label(e.meaning)
     day(e.date);one(e.kind,kinds)
     const r=sources.get(e.source)
     requireThat(r?.role==='document'&&e.source.startsWith(s.question+'-'),'Wrong source for '+s.id)
     const key=e.date+'/'+e.kind
     requireThat(!unique.has(key),'Duplicate action '+s.id)
     unique.add(key)
     return {...e,url:r.url,locator:r.locator}
   }).sort((a,b)=>a.date.localeCompare(b.date))
   for(const e of events){
     requireThat(!closed,'Use a new series for a subsequent licence')
     if(e.kind==='grant'){
       requireThat(!opened,'Multiple grants in a single series')
       opened=true
     }
     if(e.kind==='conversion')requireThat(opened,'Conversion without a grant')
     if(exits.has(e.kind))closed=true
   }
   return {...s,events}
 })
}
export function at(series,date){
 day(date)
 return series.map(s=>{
   const events=s.events.filter(e=>e.date<=date)
   const last=events.findLast(e=>starts.has(e.kind)||exits.has(e.kind)||e.kind==='decision')
   const state=!last?'no definitive action recorded':exits.has(last.kind)?last.kind:last.kind==='decision'?'decision recorded':'grant recorded'
   return {id:s.id,at:date,state,meaning:last?.meaning??null,actionDate:last?.date??null,source:last?.source??null,events}
 })
}
// Dates can be compared within scope without assuming that every action is an
// effective date. The caller must specify the intended date fields.
export function elapsed(series,id,first,second){
 const s=series.find(x=>x.id===id)
 requireThat(s,'Unknown action series')
 const select=kind=>{
   const hits=s.events.filter(r=>r.kind===one(kind,kinds))
   requireThat(hits.length===1,'Absent or ambiguous '+kind)
   return hits[0]
 }
 const a=select(first),b=select(second)
 requireThat(first!==second&&b.date>=a.date,'Specify different, chronological actions')
 return {id,first:a,second:b,days:days(a.date,b.date),scope:'Calendar interval only. Supply, reimbursement and clinical use are not measured.'}
}
export function actionTable(series){
 const rows=series.flatMap(({id,question,jurisdiction,indication,events})=>events.map(e=>
  ({id,question,jurisdiction,indication,...e})))
 return csv(Object.keys(rows[0]),rows)
}
