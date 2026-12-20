// SPDX-License-Identifier: Apache-2.0
import {requireThat,integer,array,indexBy,label,fields,distinct} from './core.mjs'
import {differenceBounds,riskBounds} from './estimands.mjs'

// Fixed binary outcomes only. Solve the risk-difference sign by integer arithmetic.
// For x added events among the missing in treatment, y among controls, N and M assigned:
// (e_T + x) M − (e_C + y) N = 0 marks a tie.
export function tippingPoint(input){
 fields(input,['treatment','control','thresholds'])
 const {treatment:a,control:b}=input
 const bounds=differenceBounds(a,b)
 const at=distinct(array(input.thresholds,'control completions',1),'control completion')
 const n=BigInt(a.assigned),m=BigInt(b.assigned),u=BigInt(a.events),v=BigInt(b.events)
 const ta=BigInt(a.assigned-a.known),cb=b.assigned-b.known
 const sign=x=>x<0n?'lower':x>0n?'higher':'tie'
 function firstAtLeast(k){
   if(k<=0n)return 0
   const value=(k+m-1n)/m
   return value>ta?null:Number(value)
 }
 const scenarios=at.map(y=>{
   requireThat(integer(y,'missing control events')<=cb,'Exceeds unknown controls')
   const need=(v+BigInt(y))*n-u*m
   const firstNonnegative=firstAtLeast(need)
   const firstPositive=firstAtLeast(need+1n)
   return {controlEventsAdded:y,firstNonnegative,firstPositive,
     tie:need>=0n&&need%m===0n&&need<=ta*m?Number(need/m):null,
     whenNoneAdded:sign(-need),whenAllAdded:sign(ta*m-need)}
 })
 return {bounds,scenarios,
   note:'Thresholds are counts among missing treated outcomes. Null means unreachable at that control completion. The direction refers to an event rate, not clinical preference.'}
}

// Enumerate event counts compatible with a reported rounded percentage. This is
// inapplicable to adjusted, annualised, repeated-event and survival estimates.
// Use half-up rounding at the displayed precision. Keep endpoints as integers.
export function compatibleCounts(assigned,percent){
 integer(assigned,'denominator',1)
 requireThat(typeof percent==='string'&&/^(?:0|[1-9]\d?|100)(?:\.\d{1,6})?$/.test(percent),'Use a decimal percentage without units')
 const [whole,digits='']=percent.split('.')
 const scale=10n**BigInt(digits.length)
 const q=BigInt(whole+digits),n=BigInt(assigned)
 requireThat(q<=100n*scale,'Percentage above 100')
 const den=200n*scale
 const ceil=v=>(v+den-1n)/den
 const low=q===0n?0n:ceil(n*(2n*q-1n))
 const high=q===100n*scale?n:ceil(n*(2n*q+1n))-1n
 const count=high<low?0:Number(high-low+1n)
 return {assigned,percent,count,range:count?[Number(low),Number(high)]:null,
   unique:count===1?Number(low):null}
}
export function auditRounded(input){
 fields(input,['kind','assigned','percent'],['minEvaluable'])
 requireThat(input.kind==='unadjusted participant proportion','Expected an unadjusted participant proportion')
 const {assigned:n,percent}=input
 const all=compatibleCounts(n,percent)
 const lower=integer(input.minEvaluable===undefined?n:input.minEvaluable,'minimum evaluable count',1)
 requireThat(lower<=n&&n-lower<=10000,'Review at most 10001 candidate denominators')
 const compatible=[]
 for(let k=lower;k<=n;k++){
   const r=compatibleCounts(k,percent)
   if(r.count)compatible.push({n:k,range:r.range,count:r.count})
 }
 const exact=compatible.length===1&&compatible[0].count===1
 return {assigned:all,denominatorRange:[lower,n],possibleDenominators:compatible,
   pair:exact?{events:compatible[0].range[0],denominator:compatible[0].n}:null,
   note:'A feasible count is only a mathematical possibility under decimal half-up rounding. Require a source for any reported numerator or denominator.'}
}

function byStratum(x){
 if(x===null)return {lower:0,upper:1,completeCase:null,missing:null}
 return riskBounds(x)
}
export function standardise(input){
 fields(input,['population','outcome','horizon','strata','basis'])
 for(const k of ['population','outcome','horizon','basis'])label(input[k],k)
 const strata=array(input.strata,'strata',1)
 indexBy(strata)
 const total=integer(strata.reduce((s,r)=>s+integer(r.weight,'target count'),0),'total weight',1)
 const rows=strata.map(r=>{
   fields(r,['id','weight','treatment','control'])
   const t=byStratum(r.treatment),c=byStratum(r.control)
   const supported=r.treatment!==null&&r.control!==null
   return {id:r.id,weight:r.weight,share:r.weight/total,treatment:t,control:c,supported,
     complete:t.completeCase!=null&&c.completeCase!=null?t.completeCase-c.completeCase:null,
     low:t.lower-c.upper,high:t.upper-c.lower}
 })
 const supported=rows.filter(x=>x.supported)
 const mass=supported.reduce((s,r)=>s+r.weight,0)
 function aggregate(rr){
   const n=rr.reduce((s,r)=>s+r.weight,0)
   if(!n)return null
   const mean=k=>rr.reduce((s,r)=>s+r[k]*r.weight,0)/n
   return {targetCount:n,range:[mean('low'),mean('high')],
     knownCaseDifference:rr.some(r=>r.weight>0&&r.complete===null)?null:mean('complete')}
 }
 return {population:input.population,outcome:input.outcome,horizon:input.horizon,basis:input.basis,
   rows,supportedCount:mass,coverage:mass/total,target:aggregate(rows),restricted:aggregate(supported),
   note:'Weighted descriptive risk difference. A missing arm allows the full zero-to-one range for that arm. The restricted view changes target population. No sampling interval, confounding adjustment or transportability claim.'}
}
