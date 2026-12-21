// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
const checkText=(s,key)=>assert.ok(typeof s==='string'&&s.trim()===s&&s.length>0,'Missing '+key)
export function auditPair(a,b){
 const dimensions=['population','comparator','outcome','horizon','measure','analysis','background','design']
 for(const x of [a,b]){
   for(const k of [...dimensions,'id'])checkText(x[k],k)
   for(const k of ['trials','sources']){
     assert.ok(Array.isArray(x[k])&&x[k].length&&new Set(x[k]).size===x[k].length,'Expected unique '+k)
     x[k].forEach(t=>checkText(t,k))
   }
 }
 assert.notEqual(a.id,b.id)
 const norm=t=>t.toLowerCase().replace(/\s+/g,' ')
 const common=k=>a[k].filter(t=>b[k].some(s=>norm(s)===norm(t)))
 const sharedTrials=common('trials'),sharedSources=common('sources')
 const unknown=x=>['unknown','unclear','unreported','?'].includes(norm(x))
 const missing=dimensions.filter(k=>unknown(a[k])||unknown(b[k]))
 const mismatched=dimensions.filter(k=>!missing.includes(k)&&norm(a[k])!==norm(b[k]))
 const blockers=[...mismatched,...missing]
 if(sharedTrials.length)blockers.push('trial reuse')
 if(sharedSources.length)blockers.push('document reuse')
 return {left:a.id,right:b.id,missing,mismatched,sharedTrials,sharedSources,
  status:blockers.length?'resolve before comparison':'review exchangeability',blockers,
  limitation:'Agreement of entered fields cannot establish disjoint cohorts, transportability or relative efficacy.'}
}
// Compare time units for recurrent events. Preserve trial-specific baselines.
// The switched baseline is a sensitivity analysis, never an indirect comparison.
export function rates(x){
 assert.equal(x.measure,'mean events per interval')
 for(const k of ['population','event','source','comparator','basis'])checkText(x[k],k)
 assert.ok(['observed','model estimate'].includes(x.basis))
 const {intervalDays,active,control}=x
 for(const value of [intervalDays,active,control])assert.ok(Number.isFinite(value)&&value>=0)
 assert.ok(intervalDays>0&&control>0)
 const ratio=active/control
 const out={ratio,absolutePer28Days:(active-control)*28/intervalDays,
  activePer28Days:active*28/intervalDays,controlPer28Days:control*28/intervalDays}
 assert.ok(Object.values(out).every(Number.isFinite))
 return {...out,basis:x.basis,limit:'Ratio of supplied rates only. Rounding, covariate adjustment and heterogeneous follow-up can change published contrasts. Scaling assumes a constant time basis.'}
}
export function scenarios(x){
 const ratio=rates(x).ratio
 assert.ok(Array.isArray(x.baselinesPer28Days)&&x.baselinesPer28Days.length>0)
 return x.baselinesPer28Days.map(b=>{
   assert.ok(Number.isFinite(b)&&b>=0&&Number.isFinite(b*ratio))
   return {baseline:b,underFixedRatio:b*ratio,absoluteChange:b*(ratio-1),
    assumption:'Same multiplicative effect at a hypothetical 28-day baseline. No causal transport established.'}
 })
}
