// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'

// Compare pre-scored, source-linked decisions. Scientific judgement stays with the reviewer.
export function adjudicate(direct,review){
  const p=direct.project
  assert.ok(['M','R','A'].includes(p) && review.project===p,'project mismatch')
  const sources=new Map()
  for(const s of [...direct.sources,...review.sources]){
    const url=new URL(s.url)
    assert.ok(s.id.startsWith(p)&&!sources.has(s.id)&&s.locator.trim()&&
      url.protocol==='https:'&&!url.username&&!url.password,'invalid or repeated source')
    sources.set(s.id,s)
  }
  const link=(l,standalone)=>{
    assert.ok(l.refs.length && new Set(l.refs).size===l.refs.length,'missing or duplicate references')
    return l.refs.map(id=>{
      assert.ok(sources.has(id)&&(!standalone||direct.sources.some(s=>s.id===id)),'unavailable reference')
      const s=sources.get(id)
      return s.locator+' ('+s.url+')'
    }).join(' | ')
  }
  const ids=[1,2,3].map(n=>p+n)
  for(const o of [direct,review])assert.deepEqual(o.leads.map(l=>l.id).sort(),ids,'expected one decision per slot')
  return direct.leads.map(d=>{
    const v=review.leads.find(l=>l.id===d.id)
    for(const s of [d.title,d.observation,d.decision,v.proposal,v.decision])assert.ok(s.trim())
    assert.ok(['added','overlap'].includes(v.status)&&typeof v.correction==='boolean')
    return {id:d.id,issue:d.title,baseline:d.observation,priorDecision:d.decision,proposal:v.proposal,
      disposition:v.decision,added:v.status==='added',correction:v.correction,
      directEvidence:link(d,true),reviewEvidence:link(v,false)}
  })
}
