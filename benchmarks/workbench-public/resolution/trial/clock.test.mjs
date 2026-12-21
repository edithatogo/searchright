// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {test} from 'node:test'
import {calculate} from './calculate.mjs'
const s=t=>'10:00:'+String(t).padStart(2,'0')+'.000'
const fixture=()=>({
 phases:[[s(0),'W','access',0],[s(1),'W','dispatch',0],[s(3),'I','build',0],
   [s(15),'D','direct',1],[s(20),'V','check',0],[s(24),'E','done',0]],
 jobs:['M','R','A'].map(id=>({id,sent:s(2),resume:s(10),events:[
   [s(3),'running'],[s(6),'running'],[s(7),'extension offer'],[s(11),'running'],
   [s(14),'running'],[s(15),'response']]})),gaps:[]})
test('a pause interrupts the interval but preserves both implementation periods',()=>{
  const x=calculate(fixture(),1)
  assert.deepEqual(x.implementationDuringAllThree,[6,9])
  assert.equal(x.substitutionNet,-3)
  assert.equal(x.netIncludingImplementation,-15)
  assert.equal(x.elapsed,24)
  assert.equal(x.excludingWaits,23)
})
test('unfinished jobs and impossible waits cannot yield a saving',()=>{
  const incomplete=fixture()
  incomplete.jobs[0].events.pop()
  assert.throws(()=>calculate(incomplete,1))
  const impossible=fixture()
  impossible.phases[0][3]=2
  assert.throws(()=>calculate(impossible,1))
})
