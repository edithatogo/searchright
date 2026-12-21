// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {clockInput} from './replay.mjs'
import {calculate} from './calculate.mjs'
const at=n=>'10:20:'+String(n).padStart(2,'0')+'.000'
const fixture=()=>({
 phases:[[at(0),'W','prepare',0],[at(1),'W','dispatch',0],[at(3),'I','build',0],[at(20),'E','end',0]],
 gaps:[],jobs:['M','R','A'].map(id=>({id,sent:at(2),resumes:[at(6),at(13)],
   events:[[at(3),'running'],[at(4),'extension offer'],[at(7),'running'],
   [at(9),'running'],[at(10),'public database request'],[at(14),'running'],[at(17),'running'],[at(20),'response']]}))
})
test('two different interruptions preserve the original evidence and distinct work intervals',()=>{
 const f=fixture(),snapshot=structuredClone(f)
 const t=calculate(clockInput(f),0)
 assert.deepEqual(f,snapshot)
 assert.deepEqual(t.implementationDuringAllThree,[5,10])
 assert.equal(t.secondsPerAddition,null)
})
test('an unobserved restart or a timestamp before the prompt is invalid',()=>{
 const f=fixture()
 f.jobs[0].resumes[1]=at(8)
 assert.throws(()=>clockInput(f))
 const second=fixture()
 second.jobs[1].events.splice(5,2)
 assert.throws(()=>clockInput(second))
})
