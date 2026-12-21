// SPDX-License-Identifier: Apache-2.0
import {tally} from './benchmark.mjs'

// Mutations are synthetic. Keep them separate from the source-backed tables.
export function faults(rows) {
  const out=[]
  const get=id=>{
    const found=rows.find(r=>r.id===id)
    if(!found)throw Error('Missing baseline '+id)
    return found.answers
  }
  const change=(id,key,value,error)=>{
    const original=get(id)[key]
    if(original===undefined||value===original)throw Error('Vacuous perturbation '+id)
    out.push({id,key,value,error})
  }
  change('families:3','scope','primary','Pooled report treated as a new trial')
  change('trials:1','pmid',get('trials:2').pmid,'Swapped publications')
  change('renal:3','hr',get('renal:2').hr,'Reused the primary estimand')
  change('sma:1','cases',34,'Treated referrals as confirmed in the abstract')
  change('sma:4','cases',10,'Included one false positive')
  change('cohorts:7','denominator',67836,'Abstract used instead of reconciled results')
  change('cohorts:8','denominator',278330,'Male denominator for a full cohort rate')
  change('cohorts:12','cases',0,'Converted unreported count to zero')
  change('mld:1','denominator',get('mld:2').denominator,'Substituted publisher count for PubMed-only result')
  change('products:4','eu_day','2006-03-28','Used conflicting overview field')
  change('products:9','us_day','2023-06-30','Substituted replacement letter date')
  change('decisions:2','eu_day',get('decisions:2').conversion,'Substituted conversion for initial decision')
  change('decisions:1','reimbursement','covered','Inferred reimbursement from approval')
  return out
}
export function challenge(rows){
  const mutations=faults(rows)
  const altered=rows.map(({id,answers})=>({id,answers:{...answers}}))
  for(const f of mutations)altered.find(r=>r.id===f.id).answers[f.key]=f.value
  const check=tally(rows,altered)
  const detection=mutations.map(f=>{
    const match=check.issues.find(i=>i.id===f.id&&i.key===f.key&&i.received===f.value)
    return {id:f.id,key:f.key,error:f.error,detected:Boolean(match),reason:match?.reason??null}
  })
  return {synthetic:true,mutations:mutations.length,detected:detection.filter(d=>d.detected).length,
    unseededFlags:check.issues.length-detection.filter(d=>d.detected).length,
    affectedComponents:check.components-check.componentsPassed,detection}
}
