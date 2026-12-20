// SPDX-License-Identifier: Apache-2.0
import assert from 'node:assert/strict'
import {test} from 'node:test'
import {calculate} from '../trial/calculate.mjs'
const t=n=>'00:00:'+String(n).padStart(2,'0')+'.000'
const fixture={phases:['W','S','W','I','D','E','W','V','E'].map((k,i)=>[t(6*i),k,'stage',k==='D'?3:1]),
 gaps:[[t(24),t(26),'gap']],jobs:['M','R','A'].map((id,i)=>({id,sent:t(14),
 events:[[t(15),'running'],...(i===2?[[t(18),'extension offer'],[t(21),'running']]:[]),[t(25),'running'],[t(41),'response']]}))}
test('do not credit overlapping generation time or double charge measurement work',()=>{
 const x=calculate(fixture,4)
 assert.equal(x.elapsed,48)
 assert.equal(x.direct,3)
 assert.equal(x.workbenchWithChecks,20)
 assert.equal(x.substitutionNet,-17)
 assert.equal(x.secondsPerAddition,5)
 assert.equal(x.ifMonitoringFree,-12)
 assert.equal(x.ifAllSetupFree,-2)
 assert.equal(x.chargingFullDirectVerification,-20)
 assert.deepEqual(x.implementationDuringOneOrMore,[5,5])
 assert.deepEqual(x.implementationDuringAllThree,[2,5])
 assert.equal(x.estimatedInterruption,2)
 assert.equal(x.toolWait,8)
 assert.equal(calculate(fixture,0).secondsPerAddition,null)
})
test('reject missing final readback, negative intervals, excess waits and duplicate lanes',()=>{
 for(const change of [x=>x.jobs[1].events.pop(),x=>x.phases[1][0]=t(0),x=>x.phases[3][3]=7,x=>x.jobs[0].id='R']){
  const x=structuredClone(fixture)
  change(x)
  assert.throws(()=>calculate(x,1))
 }
})
