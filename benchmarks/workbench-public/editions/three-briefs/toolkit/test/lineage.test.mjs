// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {lineage,toLinks} from '../lib/lineage.mjs'
const example={trials:[
 {id:'alpha',source:'synthetic 1',basis:'assigned',n:85,arms:[{id:'dose1',n:35},{id:'dose2',n:30},{id:'control',n:20}]},
 {id:'beta',source:'synthetic 2',basis:'enrolled',n:30,arms:[{id:'beta1',n:25},{id:'beta2',n:5}]}],
 comparisons:[{id:'c1',left:'dose1',right:'control',outcome:'one',external:false},
 {id:'c2',left:'dose2',right:'control',outcome:'one',external:false},
 {id:'c3',left:'beta1',right:'control',outcome:'two',external:true}]}
test('one control shared by two comparisons and an external study',()=>{
 const result=lineage(example)
 assert.equal(result.appearances,150)
 assert.equal(result.countedOnce,110)
 assert.equal(result.excess,40)
 assert.equal(result.repeated[0].uses.length,3)
 assert.equal(result.outside[0].id,'beta2')
 assert.deepEqual(toLinks(example),[['beta','alpha','external comparator in c3','group']])
})
test('fail closed on impossible aggregation',()=>{
 for(const fn of [x=>x.trials[1].n++,x=>x.comparisons[2].external=false,x=>x.comparisons[2].left='unknown',
   x=>x.trials[0].arms[2].id='dose2',x=>x.comparisons[1].left='control']){
   const z=structuredClone(example)
   fn(z)
   assert.throws(()=>lineage(z))
 }
})
