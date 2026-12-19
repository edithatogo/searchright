// SPDX-License-Identifier: Apache-2.0
import {array,fields,indexBy,label,integer,requireThat} from './core.mjs'
import {compatibleCounts,tippingPoint} from './robustness.mjs'
import {riskBounds,differenceBounds} from './estimands.mjs'
import {publicURL} from './provenance.mjs'
import {csv} from './csv.mjs'

// Independent worst-case bounds at each gestational threshold may violate
// the nesting of the events. A nondecreasing feasible count sequence exists
// iff every prefix maximum of lower endpoints is <= each suffix minimum
// of upper endpoints. These endpoint sequences also witness sharpness given
// just the marginal constraints. The same participant need not have been
// observed at every week. A joint person-level table could tighten the bounds.
export function nestedCounts(arms){
 array(arms,'ordered cumulative endpoints',1)
 const {assigned}=arms[0]
 const limits=arms.map(arm=>{
   const {missing}=riskBounds(arm)
   requireThat(arm.assigned===assigned,'Different randomised populations')
   return [arm.events,arm.events+missing]
 })
 for(let i=1;i<limits.length;i++)limits[i][0]=Math.max(limits[i][0],limits[i-1][0])
 for(let i=limits.length-2;i>=0;i--)limits[i][1]=Math.min(limits[i][1],limits[i+1][1])
 requireThat(limits.every(([a,b])=>a<=b),'Incompatible cumulative outcomes')
 return limits
}
const clean=({percent,...a})=>a
function checkArm(input){
 const arm=clean(input)
 const {missing}=riskBounds(arm)
 const {percent,assigned,known,events}=input
 const fit=compatibleCounts(known,percent)
 requireThat(fit.count&&fit.range[0]<=events&&fit.range[1]>=events,'Source count does not round to printed value')
 const naive=compatibleCounts(assigned,percent)
 return {...arm,missing,percent,naiveRange:naive.range,naiveUnique:naive.unique,
   status:known===assigned?'complete':
    !naive.count?'impossible on assigned':
    naive.range[0]>events||naive.range[1]<events?'different numerator on assigned':'ambiguous denominator'}
}
export function assessTrial(trial){
 fields(trial,['id','linked','source','locator','rows'])
 const {rows,id,source,locator,linked}=trial
 for(const x of [id,linked,source,locator])label(x)
 publicURL(source)
 array(rows,'outcomes',1)
 let previous=0
 for(const row of rows){
   fields(row,['week','treatment','control'])
   requireThat(integer(row.week,'delivery before week',1)>previous,'Order by strictly increasing week')
   previous=row.week
 }
 const ranges=Object.fromEntries(['treatment','control'].map(k=>[k,nestedCounts(rows.map(row=>clean(row[k]))) ]))
 return {id,linked,source,locator,rows:rows.map(({week,treatment,control},i)=>{
   const a=checkArm(treatment),b=checkArm(control)
   const [al,ah]=ranges.treatment[i], [bl,bh]=ranges.control[i]
   const observed=differenceBounds(clean(treatment),clean(control))
   const thresholds=[...new Set([0,b.missing])]
   const {scenarios}=tippingPoint({treatment:clean(treatment),control:clean(control),thresholds})
   const lower=al/a.assigned-bh/b.assigned,upper=ah/a.assigned-bl/b.assigned
   return {week,treatment:a,control:b,
     printedDifferencePP:Number(a.percent)-Number(b.percent),rawDifferencePP:100*observed.completeCase,
     marginalRangePP:[100*observed.lower,100*observed.upper],marginalScenarios:scenarios,
     nestedRangePP:[100*lower,100*upper],
     nestedDirection:upper<0?'lower':lower>0?'higher':'unresolved'}
 })}
}
export function assessThresholds(trials){
 indexBy(array(trials,'trial tables',1))
 const results=trials.map(assessTrial)
 const counts={}
 for(const r of results)for(const row of r.rows)for(const k of ['treatment','control']){
   const label=row[k].status
   counts[label]=(counts[label]??0)+1
 }
 return {counts,results,
   note:'Raw treatment minus control in percentage points. Independent binary completions are tightened by ordered gestational thresholds only. All assigned are assumed classifiable for this scenario. Repeated thresholds reuse participants. Do not pool, infer adjusted effects or interpret the range as statistical uncertainty.'}
}
export function armTable(assessment){
 const rows=assessment.results.flatMap(({id,source,locator,linked,rows})=>rows.flatMap(r=>
   ['treatment','control'].map(arm=>{
     const {naiveRange,naiveUnique,...other}=r[arm]
     return {id,week:r.week,arm,...other,possibleLowOnAssigned:naiveRange?.[0]??null,
       possibleHighOnAssigned:naiveRange?.[1]??null,linked,source,locator}
   })))
 return csv(Object.keys(rows[0]),rows)
}
export function contrastTable(assessment){
 const pp=x=>Number(x.toFixed(6))
 const rows=assessment.results.flatMap(({id,source,locator,rows})=>rows.map(r=>({
   id,week:r.week,printedDifferencePP:pp(r.printedDifferencePP),rawDifferencePP:pp(r.rawDifferencePP),
   marginalLowPP:pp(r.marginalRangePP[0]),marginalHighPP:pp(r.marginalRangePP[1]),
   nestedLowPP:pp(r.nestedRangePP[0]),nestedHighPP:pp(r.nestedRangePP[1]),
   nestedDirection:r.nestedDirection,source,locator
 })))
 return csv(Object.keys(rows[0]),rows)
}
