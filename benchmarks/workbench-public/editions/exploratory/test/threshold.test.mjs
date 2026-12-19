// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {identify,equalMeans} from '../lib/threshold.mjs'
test('compare exact bounds with all ordered individual scores on small scales',()=>{
 for(let n=1;n<=5;n++)for(let top=1;top<=4;top++)for(let cut=1;cut<=top;cut++){
  const table=new Map()
  for(let m=0;m<(top+1)**n;m++){
   let sum=0,k=0
   for(let i=0;i<n;i++){
    const y=Math.floor(m/(top+1)**i)%(top+1)
    sum+=y;k+=+(y<cut)
   }
   const mean=(Math.floor((20*sum+n)/(2*n))/10).toFixed(1)
   for(const spec of [{mean},{responders:k},{mean,responders:k}]){
    const key=JSON.stringify(spec)
    if(!table.has(key))table.set(key,{s:new Set(),k:new Set()})
    table.get(key).s.add(sum);table.get(key).k.add(k)
   }
  }
  for(const [key,t] of table){
   const calc=identify({n,top,cut,...JSON.parse(key)})
   const span=s=>[Math.min(...s),Math.max(...s)]
   assert.deepEqual(calc.responders,span(t.k));assert.deepEqual(calc.sum,span(t.s))
   for(const {histogram:h,total,responders} of calc.witnesses){
    assert.equal(h.reduce((s,b)=>s+b.count,0),n)
    assert.equal(h.reduce((s,b)=>s+b.count*b.value,0),total)
    assert.equal(h.reduce((s,b)=>s+b.count*(b.value<cut),0),responders)
   }
  }
 }
})
test('intersect rational grids without treating overlapping intervals as equality',()=>{
 const p={top:2,cut:1,first:{n:3,responders:1},second:{n:4,responders:3}}
 assert.equal(equalMeans(p),null)
 const y=equalMeans({...p,second:{n:6,responders:2}})
 assert.equal(y.first.total*6,y.second.total*3)
 assert.throws(()=>identify({n:4,responders:4,top:10,cut:4,mean:'3.5'}))
 assert.throws(()=>identify({n:4,top:10,cut:4,mean:'3.51'}))
 assert.throws(()=>identify({n:20,top:10,cut:4,mean:3}))
})
import {attrition} from '../lib/threshold.mjs'
import input from '../examples/score.json' with {type:'json'}
test('VAPOUR published margins allow equal means and a positive response difference',()=>{
 const x=attrition(input)
 assert.deepEqual(x.fullResponseDifference,[24/61-14/59,30/61-12/59])
 assert.equal(x.possibleEquality.numberOfCommonMeans,3)
 assert.deepEqual(x.possibleEquality.commonRange,[4,6])
 assert.throws(()=>attrition({...input,first:{...input.first,assigned:54}}))
})
test('equal score certificates match brute-force intersection on unequal grids',()=>{
 for(let a=1;a<9;a++)for(let b=1;b<9;b++)for(let x=0;x<=a;x++)for(let y=0;y<=b;y++){
  const c=equalMeans({top:3,cut:2,first:{n:a,responders:x},second:{n:b,responders:y}})
  let count=0
  for(let i=2*(a-x);i<=3*a-2*x;i++)for(let j=2*(b-y);j<=3*b-2*y;j++)if(i*b===j*a)count++
  assert.equal(c?.numberOfCommonMeans??0,count)
 }
})
