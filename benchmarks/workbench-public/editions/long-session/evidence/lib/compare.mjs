// SPDX-License-Identifier: Apache-2.0
import {members} from './trials.mjs'
export function resolve(db, token){
  const exact=db.prepare('SELECT * FROM trial WHERE id=? OR pmid=? OR label=? COLLATE NOCASE')
    .all(token,token,token)
  if(exact.length!==1) throw Error('Use a unique trial name, record ID or PMID for '+token)
  return exact[0]
}
export function compare(db,tokens){
  if(tokens.length<2)throw Error('Choose at least two reports')
  const reports=tokens.map(k=>resolve(db,k))
  const family=new Map()
  const flags=[]
  const observations=reports.map(t=>{
    const list=members(db,t.id)
    if(!list.length)throw Error('Missing family mapping '+t.id)
    for(const parent of list){
      const item=family.get(parent.id)??{...parent,reports:[]}
      item.reports.push(t.id)
      family.set(parent.id,item)
    }
    return {pmid:t.pmid,report:t.label,id:t.id,n:t.participants,basis:t.basis,
      parents:list.map(r=>r.id),outcome:t.outcome,unit:t.unit,measure:t.measure,
      result:t.estimate==null?null:[t.estimate,t.low,t.high],note:t.note}
  })
  const parents=Array.from(family.values())
  const overlap=parents.filter(x=>x.reports.length>1)
  if(overlap.length)flags.push('shared parent trial')
  if(new Set(reports.map(r=>r.id)).size!==reports.length)flags.push('duplicate report')
  for(const key of ['basis','unit','outcome','measure']){
    const distinct=new Set(reports.map(r=>r[key]))
    if(distinct.has(null))flags.push('missing structured '+key)
    if(distinct.size>1)flags.push('different '+key)
  }
  if(parents.some(x=>x.participants===null))flags.push('missing participant total')
  const known=parents.filter(x=>x.participants!==null)
  const canSum=known.length===parents.length&&!flags.includes('different basis')
  return {observations,overlap,flags,parentTrialCount:parents.length,
    parentN:canSum?known.reduce((a,b)=>a+b.participants,0):null,
    denominatorNote:'Sum of reported parent sizes after excluding known duplicate reports. Participant-level independence between trials is unverified.',
    interpretation:flags.length?'Resolve the listed differences before considering synthesis.'
      :'No structural mismatch detected. Confirm eligibility, follow-up, estimands and independence manually.'}
}
export function reuse(db){
  return db.prepare(`SELECT p.label AS parent, p.participants,
    group_concat(t.label, ' | ' ORDER BY t.id) AS reports, count(*) AS uses
    FROM family f JOIN trial p ON p.id=f.parent JOIN trial t ON t.id=f.report
    GROUP BY p.id HAVING count(*)>1 ORDER BY p.id`).all()
}
