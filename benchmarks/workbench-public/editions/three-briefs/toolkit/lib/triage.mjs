// SPDX-License-Identifier: Apache-2.0
import {agreement,sheet} from './agreement.mjs'
import {hash} from './data.mjs'
// Reproduce pre-review scores. Never promote revised answers to hidden reference.
export function audit(before,observed,reviewed,salt='audit-v1',sample=1){
  if(!Number.isInteger(sample)||sample<0)throw Error('Invalid sample count')
  const frozen=agreement(before,observed)
  const original=sheet(before,true),checked=sheet(reviewed,true),seen=sheet(observed)
  if(original.size!==checked.size)throw Error('Reference inventory changed')
  const after=agreement(reviewed,observed)
  const queue=[]
  for(const [id,row] of original){
    const current=checked.get(id)
    if(!current||row.label!==current.label)throw Error('Identity change '+id)
    const flags=[],fields=frozen.checks.filter(c=>c.id===id)
    const corrections=[]
    for(const c of fields){
      if(c.expected!==current[c.field]){
        if(!current.review?.trim())throw Error('Reason required for correction '+id)
        corrections.push({field:c.field,from:c.expected,to:current[c.field]})
      }
    }
    if(!seen.has(id))flags.push('absent response')
    if(fields.some(c=>c.status==='different'))flags.push('value conflict')
    if(fields.some(c=>c.status==='omitted'||c.status==='no value'))flags.push('answer gap')
    if(fields.some(c=>c.status==='unresolved reference'))flags.push('source gap')
    if(corrections.length)flags.push('revised reference')
    if(current.review)flags.push('review note')
    queue.push({id,project:id[0],label:row.label,flags,corrections,detail:current.review??null,
      hash:hash(salt+'/'+id),spotCheck:false})
  }
  for(const project of new Set(queue.map(x=>x.project))){
    const others=queue.filter(x=>x.project===project&&!x.flags.length)
    others.sort((a,b)=>a.hash.localeCompare(b.hash))
    for(const r of others.slice(0,sample))r.spotCheck=true
  }
  const attention=queue.filter(r=>r.flags.length||r.spotCheck)
  return {frozen,after,attention,distinctRecords:queue.length,
    exceptions:attention.filter(x=>!x.spotCheck).length,spotChecks:attention.filter(x=>x.spotCheck).length,
    note:'Matching two fields cannot establish primary endpoint, effect measure, eligible population, chronology or source quality.'}
}
