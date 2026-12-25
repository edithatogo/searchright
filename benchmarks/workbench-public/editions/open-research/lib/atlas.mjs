// SPDX-License-Identifier: Apache-2.0
// Date sensitivity of the earlier public examples, not time to access.
import {baseline} from './provenance.mjs'
import {day,days,requireThat,ordered,indexBy,fields,array,label} from './core.mjs'

function direction(d){return d<0?'EU earlier':d>0?'US earlier':'same date'}
export function dateEnvelope(us,eu){
 const left=ordered(array(us).map(day)),right=ordered(array(eu).map(day))
 if(!left.length||!right.length)return {status:'unpaired',directions:[],range:null,possibilities:[]}
 const possibilities=left.flatMap(a=>right.map(b=>({us:a,eu:b,days:days(a,b)})))
 const gaps=possibilities.map(x=>x.days)
 const directions=ordered(gaps.map(direction))
 return {status:directions.length>1?'direction sensitive':possibilities.length>1?'date sensitive':'single pair',
   directions,range:[Math.min(...gaps),Math.max(...gaps)],possibilities}
}
export function auditDates(rows){
 indexBy(rows)
 for(const r of rows){
   fields(r,['id','name','scope','us','eu','alternatives','links','comment'])
   for(const key of ['name','scope'])label(r[key],key)
   for(const key of ['us','eu'])if(r[key]!==null)day(r[key])
   for(const a of array(r.alternatives)){
     fields(a,['side','date','basis'])
     requireThat(['us','eu'].includes(a.side),'Expected side')
     day(a.date);label(a.basis,'reason')
   }
 }
 const results=rows.map(r=>{
   const alternatives=s=>[r[s],...r.alternatives.filter(x=>x.side===s).map(x=>x.date)].filter(Boolean)
   const envelope=dateEnvelope(alternatives('us'),alternatives('eu'))
   const recordedGap=r.us&&r.eu?days(r.us,r.eu):null
   return {...r,recordedGap,envelope}
 })
 const counts=Object.fromEntries(Object.entries(Object.groupBy(results,x=>x.envelope.status)).map(([k,v])=>[k,v.length]))
 return {counts,rows:results,
  note:'Stress test of historical date choices under listed same-scope alternatives. The sample is selected. Product matching and first indications require manual review. No duration of review, supply or access is estimated.'}
}
export function priorAtlas(){
 const rows=baseline().filter(x=>x.project==='atlas').map(r=>{
   const t=r.raw.typed,legacy=Boolean(t)
   const us=legacy?t.us_day:r.raw.us,eu=legacy?t.eu_day:r.raw.eu
   if(t)requireThat(days(us,eu)===t.eu_minus_us_days,'Check historical difference '+r.id)
   const alternatives=[]
   if(r.id==='legacy/products:4'){
     requireThat(t.date_note.includes('28 March')&&eu==='2006-03-29','Review Myozyme')
     alternatives.push({side:'eu',date:'2006-03-28',basis:t.date_note})
   }
   if(r.id==='prior/A2.2'){
     requireThat(r.raw.review.includes('2012-11-11')&&eu==='2012-11-12','Check Forxiga')
     alternatives.push({side:'eu',date:'2012-11-11',basis:r.raw.review})
   }
   const scope=t?t.population:r.raw.original_US
   return {id:r.id,name:r.name,scope,us,eu,alternatives,links:r.links,comment:t?t.date_note:r.raw.review??null}
 })
 return auditDates(rows)
}
