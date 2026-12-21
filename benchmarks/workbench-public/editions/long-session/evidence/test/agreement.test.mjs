// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {agreement} from '../lib/agreement.mjs'
const a={id:'M1.1',label:'one',pmid:'12345678',n:100}
const b={id:'R1.3',label:'two',pmid:'87654321',n:null}
const c={id:'A5.4',label:'three',us:'2020-01-01',eu:'2021-02-01'}
test('shuffled submission, absent values and unavailable reference',()=>{
  const x=agreement([a,b,c],[{...c,eu:'2021-02-02'},a])
  assert.equal(x.all.complete,1)
  assert.equal(x.all.comparable,5)
  assert.equal(x.all.match,3)
  assert.equal(x.projects.R.omitted,1)
  assert.equal(x.fields.eu.different,1)
  assert.equal(x.fields.n['unresolved reference'],1)
  assert.equal(agreement([a],[{...a,n:null}]).all['no value'],1)
  assert.throws(()=>agreement([a],[a,a]),/Duplicate/)
  assert.throws(()=>agreement([a],[b]),/Unknown/)
  assert.throws(()=>agreement([a],[{...a,n:0}]),/Invalid/)
  assert.throws(()=>agreement([c],[{...c,us:'2021-02-29'}]),/Invalid/)
})
