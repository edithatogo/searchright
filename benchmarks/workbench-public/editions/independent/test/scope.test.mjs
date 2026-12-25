// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {checkScope} from '../lib/scope.mjs'
import input from '../examples/scope.json' with {type:'json'}
const check=(asOf,over={},history=input.history)=>checkScope({history,asOf,claim:{...input.claim,...over}})
test('half-open decision periods protect against backdating and preserve unknowns',()=>{
 assert.equal(check('2023-05-31').status,'no recorded match')
 assert.equal(check('2023-05-31',{marker:null}).status,'insufficient information')
 assert.equal(check('2023-06-01',{marker:null}).status,'within recorded scope')
 assert.equal(check('2023-06-01',{jurisdiction:'Different state'}).status,'no recorded match')
 assert.throws(()=>check('2023-02-29'))
 assert.throws(()=>check('2023-01-01',{extra:1}))
})
test('fields cannot be assembled across two distinct decisions',()=>{
 const second=input.history[1],withPartner={...second,id:'other',scope:{...second.scope,partner:['None'],setting:['Initial']}}
 const history=[second,withPartner]
 assert.equal(check('2023-07-01',{partner:'None'},history).status,'no recorded match')
 assert.match(check('2023-07-01',{},[second,{...second,id:'copy'}]).status,/multiple/)
 assert.throws(()=>check('2023-07-01',{},[second,second]))
 assert.throws(()=>check('2023-07-01',{},[{...second,scope:{...second.scope,marker:['*','X']}}]))
})
