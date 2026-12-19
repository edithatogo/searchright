// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {json} from '../lib/core.mjs'
import {prepare,responseTemplate,evaluate} from '../lib/benchmark.mjs'
const ids=['M1','R1','A1']
const cases=ids.map(k=>json(new URL('../research/'+k+'.json',import.meta.url)))
const keys=ids.flatMap(k=>json(new URL('../data/'+k+'-claims.json',import.meta.url)))
const model=prepare(cases,keys)
const blank=responseTemplate(model.packet)
const oracle=()=>({fingerprint:model.packet.fingerprint,answers:model.key.map(k=>({
 id:k.publicId,answer:k.answer,evidence:k.evidenceOptions[0],reason:k.rationale
}))})
test('student packet contains fact text and no source notes or keys',()=>{
 const p=model.packet
 assert.equal(p.questions.length,18)
 for(const q of p.questions)assert.deepEqual(Object.keys(q),['id','case','claim'])
 for(const c of p.cases)for(const f of c.facts){
   assert.deepEqual(Object.keys(f),['id','text'])
   assert.ok(cases.some(k=>k.sources.some(s=>f.text===s.locator+'. '+s.finding)))
 }
 const content=JSON.stringify(p)
 for(const k of keys)assert.ok(!content.includes(k.rationale))
 for(const c of cases)assert.ok(!content.includes(c.decision)&&!content.includes(c.rival))
})
test('same seed stable under permutation, another seed changes IDs',()=>{
 const m=prepare([...cases].reverse(),[...keys].reverse())
 assert.deepEqual(m.packet,model.packet)
 assert.notEqual(prepare(cases,keys,{seed:'other'}).packet.fingerprint,model.packet.fingerprint)
})
test('reference self-check is a software control only',()=>{
 const s=evaluate(model,oracle())
 assert.deepEqual(s.all.perLabel.map(r=>r.total),[6,6,6])
 assert.equal(s.all.anchored,18)
 assert.equal(s.all.accuracy,1)
 assert.equal(s.all.missing,0)
})
test('missing, abstaining, undetermined and incorrect answers differ',()=>{
 const r=structuredClone(blank)
 const u=model.key.find(x=>x.answer==='undetermined')
 const a=r.answers.find(x=>x.id===u.publicId)
 a.answer='supported';a.reason='unjustified';a.evidence=[]
 r.answers.splice(r.answers.findIndex(x=>x.id!==a.id),1)
 const {all}=evaluate(model,r)
 assert.equal(all.abstain,16);assert.equal(all.missing,1)
 assert.equal(all.gapErrors,1);assert.equal(all.supportErrors,1)
 assert.equal(all.coverage,1/18);assert.equal(all.conditionalAccuracy,0)
 assert.equal(evaluate(model,blank).all.conditionalAccuracy,null)
})
test('foreign fact IDs, omissions and incomplete citation sets lose anchor credit',()=>{
 const a=oracle()
 const b=a.answers.find(x=>x.evidence.length>1)
 b.evidence=b.evidence.slice(1)
 let result=evaluate(model,a)
 assert.equal(result.all.correct,18);assert.equal(result.all.anchored,17)
 const other=a.answers.find(x=>x!==b)
 other.evidence=[...other.evidence,'foreign']
 result=evaluate(model,a)
 assert.equal(result.all.anchored,16)
 assert.deepEqual(result.rows.find(x=>x.publicId===other.id).invalid,['foreign'])
})
test('changing the prompt or key invalidates the stored edition',()=>{
 const model2=structuredClone(model)
 model2.packet.questions[0].claim+=' extra words'
 assert.throws(()=>responseTemplate(model2.packet))
 assert.throws(()=>evaluate(model2,blank))
 const model3=structuredClone(model)
 model3.key[0].rationale='changed'
 assert.throws(()=>evaluate(model3,blank))
 assert.throws(()=>evaluate(model,{...blank,fingerprint:'mismatched'}))
})
test('invalid evidence keys, duplicate claims and invented IDs fail closed',()=>{
 assert.throws(()=>prepare(cases,[{...keys[0],requires:[['bad']]}]))
 assert.throws(()=>prepare(cases,[keys[0],{...keys[0],id:'other'}]))
 assert.throws(()=>evaluate(model,{...blank,answers:[blank.answers[0],blank.answers[0]]}))
 assert.throws(()=>evaluate(model,{...blank,answers:[{...blank.answers[0],id:'invented'}]}))
})
test('answer with one of two sufficient evidence sets earns credit',()=>{
 const key={...keys[0],requires:[['M1-3'],['M1-4']]}
 const m=prepare(cases,[key])
 const y=responseTemplate(m.packet)
 y.answers[0]={id:m.key[0].publicId,answer:key.answer,evidence:m.key[0].evidenceOptions[1],reason:'fixture'}
 assert.equal(evaluate(m,y).all.anchored,1)
})
