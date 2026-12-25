// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {three} from '../lib/three.mjs'
import {load} from '../lib/study.mjs'
const input=(parent,ns)=>({parent,sets:ns.map((n,i)=>({n,label:'Set '+i}))})
const span=({min,max})=>[min,max]
test('bounds reproduce every three-group table with up to five participants',()=>{
 const oracle=new Map()
 // Independent enumeration of eight membership patterns per person.
 for(let n=1;n<=5;n++){
  for(let m=0;m<8**n;m++){
   const cells=Array(8).fill(0)
   for(let i=0;i<n;i++)cells[(m>>(3*i))&7]++
   const [none,aOnly,bOnly,abOnly,cOnly,acOnly,bcOnly,abc]=cells
   const key=[n,aOnly+abOnly+acOnly+abc,bOnly+abOnly+bcOnly+abc,cOnly+acOnly+bcOnly+abc].join(',')
   if(!oracle.has(key))oracle.set(key,new Map())
   oracle.get(key).set(cells.join(','),{none,aOnly,bOnly,abOnly,cOnly,acOnly,bcOnly,abc,
    ab:abOnly+abc,ac:acOnly+abc,bc:bcOnly+abc,any:n-none,atLeastTwo:abOnly+acOnly+bcOnly+abc})
  }
 }
 for(const [key,tables] of oracle){
  const [n,...ns]=key.split(',').map(Number)
  const got=three(input(n,ns))
  assert.equal(got.feasibleTables,tables.size)
  for(const [k,v] of Object.entries(got.bounds)){
   const rows=[...tables.values()]
   const values=rows.map(t=>t[k])
   assert.deepEqual(span(v),[Math.min(...values),Math.max(...values)])
   for(const [w,extreme] of [[v.atMin,v.min],[v.atMax,v.max]]){
     assert.ok(rows.some(r=>r[k]===extreme&&Object.entries(w).every(([s,x])=>r[s]===x)))
   }
  }
 }
})
test('parent margins can be jointly incompatible even if all pairs are feasible',()=>{
 const pair=count=>({count,basis:'synthetic constraint'})
 assert.throws(()=>three({...input(2,[1,1,1]),pairs:{ab:pair(1),ac:pair(1),bc:pair(0)}}),/joint table/)
 assert.throws(()=>three({...input(2,[1,1,1]),pairs:{ab:pair(2)}}),/Impossible pair/)
 assert.throws(()=>three(input(10000,[5000,5000,5000])),/Too many/)
 assert.throws(()=>three(input(3,[1,2,4])))
})
test('reported crossover narrows the identification region',()=>{
 const x=load('examples/envision.json')
 assert.deepEqual(span(three(x).bounds.abc),[41,46])
 delete x.pairs
 assert.deepEqual(span(three(x).bounds.abc),[40,46])
 assert.deepEqual(span(three(load('examples/cln2.json')).bounds.abc),[9,17])
})
