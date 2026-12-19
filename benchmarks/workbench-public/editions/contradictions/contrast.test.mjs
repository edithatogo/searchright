// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {adjudicate} from './contrast.mjs'
import direct from './data/M-direct.json' with {type:'json'}
import review from './data/M-review.json' with {type:'json'}
test('join by question rather than reply order',()=>{
  const r=structuredClone(review)
  r.leads.reverse()
  assert.deepEqual(adjudicate(direct,r),adjudicate(direct,review))
})
test('reject excess, duplicate, ungrounded, unscored and cross-project claims',()=>{
  for(const change of [r=>r.leads.push(r.leads[0]),r=>r.leads[1].id=r.leads[0].id,
    r=>r.leads[1].refs=['M999'],r=>r.leads[1].refs=[],r=>r.project='R',
    r=>delete r.leads[0].correction,r=>r.sources.push(direct.sources[0]),r=>r.leads[0].status='pending']){
    const r=structuredClone(review)
    change(r)
    assert.throws(()=>adjudicate(direct,r))
  }
})
test('independent assessment cannot borrow a reference introduced during review',()=>{
  const d=structuredClone(direct)
  d.leads[0].refs=[review.sources[0].id]
  assert.throws(()=>adjudicate(d,review),/unavailable reference/)
})
