// SPDX-License-Identifier: Apache-2.0
import test from 'node:test'
import assert from 'node:assert/strict'
import {createHash} from 'node:crypto'
import {assemble,edition} from '../lib/browser.mjs'
import {derive} from '../lib/results.mjs'
import {chooseCases} from '../web/browse.mjs'
const data=derive()
const jobs=['M','R','A'].map((id,i)=>({id,url:'https://workbench.invalid/science/workbench/projects/'+String(i).repeat(36)+'/threads/'+'a'.repeat(36)}))
const reviews=data.study.cases.map(c=>({
  id:c.id,observed:'Synthetic example </script> & <b>',action:'Inspect',limit:'Unknown',
  outcome:c.id==='M8'?'corrected':'retained',checked:[c.records[0].id]}))
const model=assemble(data,reviews,jobs)
test('filters combine every term with project and outcome, including linked facts',()=>{
 const ids=(...args)=>chooseCases(model,...args).map(c=>c.id)
 assert.deepEqual(ids('MINT reality','M','corrected'),['M8'])
 assert.deepEqual(ids('DREAMM‑7','R',''),[])
 assert.deepEqual(ids('rucaparib ARIEL4','A',''),['A6'])
 assert.equal(ids('','R','').length,4)
 assert.equal(ids('','','').length,12)
 assert.equal(model.counts.checked,12)
 assert.equal(model.counts.totals.retained,11)
 assert.ok(model.cases.some(c=>c.details.some(x=>x.title==='Recorded interval')))
})
test('every reviewed source must exist in the same case, with one unique thread per project',()=>{
 const edited=x=>[{...reviews[0],...x},...reviews.slice(1)]
 for(const x of [{checked:[]},{checked:['M8-1']},{checked:['A5-1','A5-1']},{outcome:'ok'}]){
   assert.throws(()=>assemble(data,edited(x),jobs))
 }
 assert.throws(()=>assemble(data,[...reviews.slice(1),reviews[1]],jobs))
 assert.throws(()=>assemble(data,reviews.slice(1),jobs))
 assert.throws(()=>assemble(data,reviews,[...jobs.slice(0,2),{...jobs[2],url:jobs[0].url}]))
 assert.throws(()=>assemble(data,reviews,[...jobs.slice(0,2),{...jobs[2],url:jobs[2].url+'?x'}]))
})
test('static export binds the exact escaped script and preserves text in the structured edition',()=>{
 const files=edition(data,reviews,jobs)
 const html=files['index.html']
 assert.equal(html.split('</script>').length,2)
 assert.equal(html.includes('Synthetic example </script>'),false)
 assert.equal(JSON.parse(files['comparisons.json']).cases[0].native.observed,reviews[0].observed)
 const script=html.split('<script>')[1].split('</script>')[0]
 const digest=createHash('sha256').update(script).digest('base64')
 assert.ok(html.includes("script-src 'sha256-"+digest+"'"))
 assert.doesNotThrow(()=>new Function(script))
})
