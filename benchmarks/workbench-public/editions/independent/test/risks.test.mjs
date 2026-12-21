// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {compare,tippingPoint,compatible,arm} from '../lib/risks.mjs'
const make=(a,b)=>({design:'parallel-binary',measure:'crude proportion',endpoint:'Event',horizon:'1 year',
  population:'All allocated',definition:'At least one',arms:[a,b]})
test('all small completions reproduce risk bounds and first tipping point',()=>{
 let arms=[]
 for(let n=1;n<=6;n++)for(let r=0;r<=n;r++)for(let e=0;e<=r;e++)arms.push({assigned:n,observed:r,events:e})
 for(const a of arms)for(const b of arms){
  const input=make(a,b)
  const d=compare(input),t=tippingPoint(input)
  const u=a.assigned,v=b.assigned,delta=(i,j)=>(a.events+i)*v-(b.events+j)*u
  let diffs=[],min=Infinity
  for(let i=0;i<=u-a.observed;i++)for(let j=0;j<=v-b.observed;j++){
    diffs.push(delta(i,j)/(u*v))
    if(delta(0,0)*delta(i,j)<=0)min=Math.min(min,i+j)
  }
  assert.deepEqual(d.riskDifference,[Math.min(...diffs),Math.max(...diffs)])
  assert.equal(t.reachable,min!==Infinity)
  if(t.reachable)assert.equal(t.events,min)
  assert.equal(d.completeCase===null,a.observed===0||b.observed===0)
 }
})
test('rounded counts are exact, including half ties and no compatible integer',()=>{
 for(let n=1;n<=75;n++){
  const oracle=Array.from({length:101},()=>[])
  for(let y=0;y<=n;y++)oracle[Math.floor((200*y+n)/(2*n))].push(y)
  oracle.forEach((v,i)=>assert.deepEqual(compatible(n,String(i)),v.length?{first:v[0],last:v.at(-1),count:v.length}:null))
 }
 assert.deepEqual(compatible(50000000,'0.000002'),{first:1,last:1,count:1})
 assert.deepEqual(compatible(10000,'99.9'),{first:9985,last:9994,count:10})
 assert.equal(compatible(8,'12'),null)
 assert.ok(compatible(8,'13'))
 for(const pct of ['-1','12%','1e2','100.000001','01','NaN',0.1])assert.throws(()=>compatible(100,pct))
})
test('reject design mismatches, missing scope and impossible counts',()=>{
 const r={assigned:4,observed:3,events:1},x=make(r,r)
 for(const overwrite of [{assigned:0},{observed:5},{events:4},{events:1.2}])assert.throws(()=>arm({...r,...overwrite}))
 for(const overwrite of [{measure:'hazard ratio'},{design:'cluster'},{endpoint:''},{arms:[r]}])assert.throws(()=>compare({...x,...overwrite}))
})
