// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {pairedRange,membership,checkApplications} from '../lib/subsets.mjs'
import {load,readCards} from '../lib/study.mjs'
const examples=load('data/subsets.json')
test('counts alone cannot resolve these matched and extension records',()=>{
 const results=checkApplications(examples,readCards().cases)
 assert.deepEqual(results.map(x=>x.computed.overlap),[[22,23],[10,17],[46,46],[117,119]])
 const y=results[2].computed
 assert.deepEqual(y.base,[45,46])
 assert.equal(y.sameMembership,'excluded')
 assert.equal(results[1].computed.sameMembership,'possible')
 const x=structuredClone(examples[1])
 x.assumption='same'
 assert.throws(()=>membership(x))
 x.evidence='Hypothetical complete roster equality'
 assert.equal(membership(x).sameMembership,'forced')
 x.assumption='disjoint'
 assert.throws(()=>membership(x))
 x.right.n=25
 assert.throws(()=>membership(x))
})
test('all binary margins up to five people agree with brute force on four paired cells',()=>{
 // Recursively enumerate no observations, the four doubly observed
 // cells, and the four singly observed cells for each individual.
 const sample=new Map()
 function visit(i,a,ae,b,be,j,loss,gain,both){
   if(!i){
     const key=[a,ae,b,be,j].join()
     if(!sample.has(key))sample.set(key,[])
     sample.get(key).push([gain-loss,both,gain,loss])
     return
   }
   for(const x of [-1,0,1])for(const y of [-1,0,1]){
     visit(i-1,a+(x>=0),ae+(x===1),b+(y>=0),be+(y===1),j+(x>=0&&y>=0),
       loss+(x===1&&y===0),gain+(x===0&&y===1),both+(x===1&&y===1))
   }
 }
 visit(5,0,0,0,0,0,0,0,0)
 for(const [key,rows] of sample){
   const [a,ae,b,be,j]=key.split(',').map(Number)
   const v=pairedRange({parent:5,left:{n:a,events:ae},right:{n:b,events:be},overlap:j})
   if(!j){assert.equal(v.change,null);continue}
   for(const [i,k] of ['countChange','both','gains','losses'].entries()){
     const values=rows.map(r=>r[i])
     assert.deepEqual(v[k],[Math.min(...values),Math.max(...values)],key+' '+k)
   }
   for(const [i,w] of v.witnesses.entries()){
     assert.equal(w.gain-w.loss,v.countChange[i])
     assert.equal(w.gain+w.loss+w.both+w.neither,j)
     assert.equal(w.both+w.loss+w.leftOnlyEvents,ae)
     assert.equal(w.both+w.gain+w.rightOnlyEvents,be)
   }
 }
 assert.ok(sample.size>300)
})
test('membership witnesses match exhaustive distinct intersection sizes',()=>{
 const pop=6
 for(let a=0;a<=pop;a++)for(let b=0;b<=pop;b++){
   const input={id:'example',parent:pop,left:{label:'first',n:a,source:'a'},right:{label:'second',n:b,source:'b'},assumption:'unknown'}
   const feasible=[]
   for(let j=0;j<=pop;j++)if(j<=a&&j<=b&&a+b-j<=pop)feasible.push(j)
   const r=membership(input)
   assert.deepEqual(r.overlap,[feasible[0],feasible.at(-1)])
   for(const w of Object.values(r.witnesses)){
     assert.equal(w.both+w.leftOnly,a)
     assert.equal(w.both+w.rightOnly,b)
     assert.equal(Object.values(w).reduce((s,n)=>s+n),pop)
   }
 }
})
test('reject impossible overlapping counts and missing references',()=>{
 assert.throws(()=>pairedRange({parent:10,left:{n:9,events:8},right:{n:9,events:7},overlap:4}))
 const data=structuredClone(examples)
 data[0].left.source='MISSING'
 assert.throws(()=>checkApplications(data,readCards().cases))
})
