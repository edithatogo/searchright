// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {compare,matrix,validateProfile,riskBounds,differenceBounds} from '../lib/estimands.mjs'
import {calibration,calibrationAudit} from '../lib/calibration.mjs'

const a={id:'a',source:'fixture',locator:'first',groups:['A'],population:'eligible after run-in',intervention:'add device',
  control:'usual care',components:['admission','CV death'],counting:'first',measure:'hazard ratio',origin:'assignment',
  horizon:'24 months',death:'component',strategy:'assignment',analysis:'randomised',role:'primary'}
const b={...a,id:'b',locator:'second',components:[...a.components].reverse(),groups:['B']}
test('identical semantics and different component order allow assessment only',()=>{
  assert.equal(compare(a,b).decision,'eligible for assessment')
  const z={...a,groups:undefined,analysis:null}
  assert.equal(compare(z,b).decision,'resolve gaps')
  assert.deepEqual(compare(z,{...b,analysis:null}).missing,['analysis'])
})
test('composite definition, recurrent counts and crossover handling remain separate',()=>{
  const x=compare(a,{...b,components:['admission'],counting:'recurrent',death:'terminal',measure:'rate ratio',strategy:'on treatment'})
  assert.deepEqual(x.differences,['components','counting','measure','death','strategy'])
  assert.equal(x.decision,'reconstruct')
  assert.ok(x.axes.filter(z=>z.status==='different').every(z=>z.action))
})
test('mapped common controls take precedence but differences remain visible',()=>{
  const x=compare(a,{...b,horizon:'12 months',groups:['A','B']})
  assert.equal(x.decision,'dependent')
  assert.deepEqual(x.differences,['horizon'])
  assert.deepEqual(x.shared,['A'])
})
test('schema catches incoherent specifications and ambiguous keys',()=>{
  for(const patch of [{components:['admission']},{counting:'recurrent',measure:'risk'},{analysis:'unknown'},
    {group:'unrecognised'},{components:['death','death']},{control:''},{strategy:undefined}]){
      assert.throws(()=>validateProfile({...a,...patch}))
    }
  assert.throws(()=>matrix([a,a]),/Duplicate/)
})
test('binary bounds retain unknowns and use the full assigned population',()=>{
  assert.deepEqual(riskBounds({assigned:10,known:0,events:0}),{lower:0,upper:1,completeCase:null,missing:10})
  const x=differenceBounds({assigned:100,known:80,events:10},{assigned:100,known:95,events:25})
  assert.ok(Math.abs(x.lower+.20)<1e-9&&Math.abs(x.upper-.05)<1e-9)
  assert.equal(x.direction,'undetermined')
  assert.throws(()=>riskBounds({assigned:12,known:10,events:11}))
  assert.throws(()=>riskBounds({assigned:12,known:13,events:1}))
})
test('exhaustive small-group sensitivity bounds match enumerated completions',()=>{
  for(let n=1;n<=14;n++)for(let k=0;k<=n;k++)for(let e=0;e<=k;e++){
    const t=riskBounds({assigned:n,known:k,events:e})
    const possible=Array.from({length:n-k+1},(_,i)=>(e+i)/n)
    assert.equal(t.lower,Math.min(...possible));assert.equal(t.upper,Math.max(...possible))
  }
})
test('calibration flags unmapped trial semantics across all prior effects',()=>{
  const a=calibrationAudit()
  assert.equal(a.pairs,231)
  assert.deepEqual(a.summary,{'resolve gaps':33,reconstruct:191,dependent:7})
  assert.equal(a.counts.population.unknown,231)
  const {profiles}=calibration()
  const get=k=>profiles.find(p=>p.id===k)
  assert.ok(compare(get('M5.1#1'),get('M5.2#1')).differences.includes('origin'))
  assert.ok(compare(get('M2.2#1'),get('M2.3#1')).shared.includes('prior/M2.1'))
})
test('all previous comparisons are symmetric on decisions and missing axes',async()=>{
 const {calibration}=await import('../lib/calibration.mjs')
 const {compare}=await import('../lib/estimands.mjs')
 const rows=calibration().profiles
 assert.ok(rows.length>2)
 for(const [i,a] of rows.entries())for(const b of rows.slice(i+1)){
   const x=compare(a,b),y=compare(b,a)
   assert.equal(x.decision,y.decision)
   assert.equal(x.dependency,y.dependency)
   assert.deepEqual(x.differences,y.differences)
   assert.deepEqual(x.missing,y.missing)
 }
})
