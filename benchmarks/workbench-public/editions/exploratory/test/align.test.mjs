// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {align} from '../lib/align.mjs'
import x from '../examples/align.json' with {type:'json'}
test('direction, null and question alignment are independent',()=>{
 const [m,s,r,a,u]=align(x)
 assert.equal(m.oppositePointDirections,false)
 assert.deepEqual(m.shared,['VAPOUR'])
 assert.equal(s.oppositePointDirections,false)
 assert.ok(s.differences.includes('direction'))
 assert.equal(r.oppositePointDirections,false)
 assert.equal(r.first.containsNull,false)
 assert.equal(r.second.containsNull,true)
 assert.deepEqual(r.differences,['time'])
 assert.equal(a.oppositePointDirections,true)
 assert.deepEqual(a.shared,['COBALT'])
 assert.ok(a.differences.includes('endpoint'))
 assert.deepEqual(u.unknown,['time'])
})
test('distinguish null, unavailable interval and missing comparator',()=>{
 const row=x.rows[5],other={...row,id:'new',interval:null,value:1,cohorts:['new']}
 const opts={rows:[row,other],pairs:[[row.id,other.id]]}
 const [z]=align(opts)
 assert.deepEqual(z.flags,['review aligned estimates'])
 assert.equal(z.second.containsNull,null)
 assert.equal(z.second.favours,'neither')
 assert.equal(z.oppositePointDirections,false)
 for(const patch of [{interval:[0,2]},{value:0},{comparison:undefined},{interval:[2,4]}]){
   assert.throws(()=>align({...opts,rows:[row,{...other,...patch}]}))
 }
})
