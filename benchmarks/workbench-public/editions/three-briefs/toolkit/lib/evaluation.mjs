// SPDX-License-Identifier: Apache-2.0
import {agreement} from './agreement.mjs'
// Paired estimates for exact-match yield. Count a whole group once.
// A pair is eligible only if both reference fields exist.
export function paired(db,before,first,second,prefix='prior'){
  const left=agreement(before,first),right=agreement(before,second)
  const ids=db.prepare('select id,family,previous,fold from overview where id like ?').all(prefix+'/%')
  const info=new Map(ids.map(x=>[x.id.slice(prefix.length+1),x]))
  const grouped=new Map()
  const decisions=[]
  for(const row of before){
    if(!info.has(row.id))throw Error('Unmapped reference '+row.id)
    const {family,previous,fold}=info.get(row.id)
    const get=s=>s.checks.filter(c=>c.id===row.id)
    const match=s=>get(s).every(c=>c.status==='match')
    const usable=get(left).every(c=>c.expected!==null)
    const data={id:row.id,project:row.id[0],family,fold,
      available:usable,seenBefore:prefix==='current'&&Boolean(previous),first:match(left),second:match(right)}
    decisions.push(data)
    if(!grouped.has(family))grouped.set(family,[])
    grouped.get(family).push(data)
  }
  const hold=[]
  const units=[]
  for(const [family,rows] of grouped){
    const ids=rows.map(x=>x.id)
    const incomplete=rows.some(x=>!x.available),known=rows.some(x=>x.seenBefore)
    if(incomplete||known){hold.push({family,ids,incomplete,known});continue}
    units.push({family,ids,first:rows.every(x=>x.first),second:rows.every(x=>x.second),fold:rows[0].fold})
  }
  const tally={both:0,firstOnly:0,secondOnly:0,neither:0}
  for(const x of units)tally[x.first?(x.second?'both':'firstOnly'):(x.second?'secondOnly':'neither')]++
  return {referenceRecords:before.length,groups:grouped.size,retained:units.length,tally,hold,units,
    delta:units.length?(tally.secondOnly-tally.firstOnly)/units.length:null,
    note:'Exploratory paired comparison on complete source groups. Unmapped overlap and shared authorship can remain. No inferential claim.'}
}
export function payload(rows){
  // Keep answer data out of the requested input. Use only an explicit allowlist.
  if(!Array.isArray(rows)||!rows.length)throw Error('Choose records')
  return rows.map(({id,label})=>{
    if(!/^[MRA]\d+\.\d+$/.test(id)||typeof label!=='string'||!label.trim()||/[\r\n\t]/.test(label))
      throw Error('Invalid question')
    return {id,label,fields:id[0]==='A'?['us','eu','indication','decision evidence','caveat']:
      ['pmid','n','basis','primary result','comparator','caveat']}
  })
}
