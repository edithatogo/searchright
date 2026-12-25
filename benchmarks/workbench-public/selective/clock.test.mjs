// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {test} from 'node:test'
import {readFileSync} from 'node:fs'
import {measure} from './clock.mjs'
const read=()=>JSON.parse(readFileSync(new URL('trial.json',import.meta.url)))

test('no double counting of overlapping time or repeated independent verification',()=>{
  const trial=read()
  const a=measure({...trial,accepted:true})
  const b=measure({...trial,accepted:false})
  assert.equal(b.incremental.netSaved,-b.incremental.overhead)
  assert.equal(a.incremental.netSaved-b.incremental.netSaved,b.foreground.direct)
  assert.ok(b.confirmedImplementationDuringOutstandingRequest<=b.foreground.implementation)
  assert.ok(b.foreground.monitor && b.foreground.verification)
  const extra=read()
  extra.timeline.find(t=>t.kind==='implementation').blockedMs++
  assert.equal(measure(extra).incremental.netSaved,measure(trial).incremental.netSaved)
})
test('reject gaps, negative waits and observation before dispatch',()=>{
  const a=read()
  a.timeline[1].start=a.timeline[0].start
  assert.throws(()=>measure(a))
  const b=read()
  b.timeline[0].blockedMs=-1
  assert.throws(()=>measure(b))
  const c=read()
  c.observedBy=c.timeline[0].start
  assert.throws(()=>measure(c))
})
