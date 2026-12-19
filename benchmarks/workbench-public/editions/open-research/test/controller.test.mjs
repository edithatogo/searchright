// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {trainingPack} from '../lib/workspace.mjs'
import {createReview} from '../web/controller.mjs'
import {evaluate} from '../lib/benchmark.mjs'
const {model}=trainingPack()
const setup=()=>createReview(model.packet)
test('classification, fact selection and reasoning are independently required by the exercise',()=>{
 const r=setup()
 assert.equal(r.progress().remaining,18)
 const f=r.current().choices[0].id
 r.toggle(f,true)
 assert.throws(()=>r.payload())
 r.setAnswer('undetermined')
 assert.equal(r.progress().draft,1)
 r.setReason('   \nScope and denominator\nare absent.  ')
 const a=r.payload()
 assert.equal(a.answers[0].reason,'Scope and denominator are absent.')
 assert.equal(r.progress().answered,1)
 assert.equal(evaluate(model,a).all.answered,1)
 r.setAnswer('abstain')
 assert.equal(r.current().response.evidence.length,0)
 assert.equal(r.progress().answered,0)
 assert.equal(evaluate(model,r.payload()).all.abstain,18)
})
test('go to the next question and restore a saved file safely',()=>{
 const r=setup()
 r.setAnswer('supported')
 r.setReason('This claim cites fact one.')
 r.toggle(r.current().choices[0].id,true)
 assert.ok(r.nextOpen())
 assert.equal(r.current().active,1)
 const saved=r.payload()
 const t=setup()
 t.restore({...saved,answers:[...saved.answers].reverse()})
 assert.equal(t.current().active,1)
 assert.deepEqual(t.payload(),saved)
 t.navigate(0)
 const x=t.current()
 x.response.evidence.length=0
 assert.equal(t.current().response.evidence.length,1)
})
test('unrecognised references, invalid guesses and invalid moves fail without moving',()=>{
 const t=setup()
 assert.throws(()=>t.navigate(18))
 assert.throws(()=>t.navigate(-1))
 assert.throws(()=>t.toggle('invalid',true))
 assert.throws(()=>t.setAnswer('yes'))
 assert.throws(()=>t.setReason('a'.repeat(1601)))
 assert.equal(t.current().active,0)
 assert.equal(t.progress().draft,0)
})
test('a bad import never partially replaces the current exercise',()=>{
 const t=setup()
 t.setAnswer('contradicted')
 t.setReason('original')
 t.toggle(t.current().choices[0].id,true)
 const a=t.payload(),bad=structuredClone(a)
 bad.answers[0].reason='different'
 bad.answers.at(-1).evidence=['unknown']
 assert.throws(()=>t.restore(bad))
 assert.deepEqual(t.payload(),a)
 assert.throws(()=>t.restore({...a,fingerprint:'other'}))
 assert.deepEqual(t.payload(),a)
})
test('an exact reference replay can round-trip through the offline presentation state',()=>{
 const r=setup()
 for(let i=0;i<model.key.length;i++){
   r.navigate(i)
   const k=model.key[i]
   assert.equal(k.publicId,r.current().question.id)
   r.setAnswer(k.answer)
   r.setReason(k.rationale)
   for(const f of k.evidenceOptions[0])r.toggle(f,true)
 }
 assert.equal(r.nextOpen(),false)
 assert.equal(r.progress().answered,model.key.length)
 assert.equal(evaluate(model,r.payload()).all.anchored,model.key.length)
})
