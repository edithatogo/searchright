// SPDX-License-Identifier: Apache-2.0
import {test} from 'node:test'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {exercise} from '../lib/interactive.mjs'
import {trainingPack} from '../lib/workspace.mjs'
import {prepare} from '../lib/benchmark.mjs'
const {cases,keys,model}=trainingPack()
const html=exercise(model)
test('the exercise includes questions and locators, with no evaluation key or external assets',()=>{
 assert.ok(html.includes(model.packet.fingerprint))
 assert.ok(html.includes('MITRA-FR 2 years, methods and results.'))
 for(const k of keys)assert.ok(!html.includes(k.rationale))
 for(const c of cases){
    assert.ok(!html.includes(c.rival))
    for(const s of c.sources)assert.ok(!html.includes(s.url))
 }
 assert.doesNotMatch(html,/https?:\/\/|<link |<iframe|fetch\(|XMLHttpRequest|localStorage|sessionStorage/)
 assert.match(html,/default-src 'none'/)
})
test('inline program exactly matches declared script digest',()=>{
 const scripts=html.split('<script>').slice(1).map(s=>s.split('</script>')[0])
 assert.equal(scripts.length,1)
 const digest=createHash('sha256').update(scripts[0]).digest('base64')
 assert.ok(html.includes("script-src 'sha256-"+digest+"'"))
 assert.ok(!html.includes('__SCRIPT__'))
})
test('transport preserves literal punctuation and does not emit case content as markup',()=>{
 const foreign=structuredClone(cases)
 foreign[0].sources[0].finding='A comparison of 2 < 3 & 3 > 2 with </script> in a literal string.'
 const x=exercise(prepare(foreign,keys))
 assert.ok(x.includes('2 \\u003c 3 \\u0026 3 \\u003e 2'))
 assert.equal(x.split('</script>').length-1,1)
 assert.equal(x.split('<script>').length-1,1)
})
test('the view cannot silently drift from a frozen question set',()=>{
 const copy=structuredClone(model)
 copy.packet.questions[4].claim='Unrelated question'
 assert.throws(()=>exercise(copy),/packet changed/)
 assert.equal(exercise(),html)
})
